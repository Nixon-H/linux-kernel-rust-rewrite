// SPDX-License-Identifier: GPL-2.0
//!
//! Copyright (C) 2016 Thomas Gleixner.
//! Copyright (C) 2016-2017 Christoph Hellwig.
//!
//! Rust migration of `lib/group_cpus.c`.
//!
//! # Source
//! - Upstream C: `lib/group_cpus.c` (Linux 7.3.7)
//! - Migration: 1:1 semantic migration

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};
use kernel::prelude::*;

#[cfg(CONFIG_SMP = "y")]
#[repr(C)]
#[derive(Copy, Clone)]
struct NodeGroups {
    id: c_uint,
    // union { ngroups; ncpus; }
    value: c_uint,
}

#[cfg(CONFIG_SMP = "y")]
impl NodeGroups {
    #[inline]
    fn ngroups(&self) -> c_uint {
        self.value
    }

    #[inline]
    fn set_ngroups(&mut self, v: c_uint) {
        self.value = v;
    }

    #[inline]
    fn ncpus(&self) -> c_uint {
        self.value
    }

    #[inline]
    fn set_ncpus(&mut self, v: c_uint) {
        self.value = v;
    }
}


// Per-callsite WARN_ON_ONCE replication: upstream's macro carries one static
// "already warned" flag per expansion site. Each site below owns a dedicated static;
// the helper performs only the warning emission.
macro_rules! grp_warn_on_once {
    ($cond:expr, $site:ident) => {{
        if $cond {
            use core::sync::atomic::Ordering;
            if !$site.swap(true, Ordering::Relaxed) {
                bindings::grp_warn_once_emit();
            }
        }
    }};
}
static GRP_WARN_SITE_ALLOC_GROUPS_NUMGRPS: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static GRP_WARN_SITE_ALLOC_GROUPS_NGROUPS: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static GRP_WARN_SITE_CLUSTER_NGROUPS: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static GRP_WARN_SITE_EVENLY_NGROUPS: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

#[cfg(CONFIG_SMP = "y")]
unsafe fn grp_spread_init_one(
    irqmsk: *mut bindings::cpumask,
    nmsk: *mut bindings::cpumask,
    mut cpus_per_grp: c_uint,
) {
    // SAFETY: All pointers are valid cpumasks provided by the caller, as in the C code.
    unsafe {
        while cpus_per_grp > 0 {
            let cpu = bindings::grp_cpumask_first(nmsk);

            /* Should not happen, but I'm too lazy to think about it */
            if (cpu as c_uint) >= bindings::grp_nr_cpu_ids() {
                return;
            }

            bindings::grp_cpumask_clear_cpu(cpu, nmsk);
            bindings::grp_cpumask_set_cpu(cpu, irqmsk);
            cpus_per_grp -= 1;

            /* If the cpu has siblings, use them first */
            let siblmsk = bindings::grp_topology_sibling_cpumask(cpu);
            let mut sibl: c_int = -1;
            while cpus_per_grp > 0 {
                sibl = bindings::grp_cpumask_next(sibl, siblmsk);
                if (sibl as c_uint) >= bindings::grp_nr_cpu_ids() {
                    break;
                }
                if !(bindings::grp_cpumask_test_and_clear_cpu(sibl, nmsk)) {
                    continue;
                }
                bindings::grp_cpumask_set_cpu(sibl, irqmsk);
                cpus_per_grp -= 1;
            }
        }
    }
}

#[cfg(CONFIG_SMP = "y")]
unsafe fn alloc_node_to_cpumask() -> *mut bindings::cpumask_var_t {
    // SAFETY: Calls kernel allocator and cpumask helpers with valid arguments.
    unsafe {
        let nr_node_ids = bindings::grp_nr_node_ids();
        let masks = bindings::grp_zalloc_cpumask_var_array(nr_node_ids);
        if masks.is_null() {
            return core::ptr::null_mut();
        }

        let mut node: c_int = 0;
        while node < nr_node_ids {
            let slot = masks.add(node as usize);
            if !(bindings::grp_zalloc_cpumask_var(slot, bindings::GFP_KERNEL as _)) {
                let mut unwind = node - 1;
                while unwind >= 0 {
                    bindings::grp_free_cpumask_var(masks.add(unwind as usize) as *mut bindings::cpumask);
                    unwind -= 1;
                }
                bindings::kfree(masks as *const c_void);
                return core::ptr::null_mut();
            }
            node += 1;
        }

        masks
    }
}

#[cfg(CONFIG_SMP = "y")]
unsafe fn free_node_to_cpumask(masks: *mut bindings::cpumask_var_t) {
    // SAFETY: `masks` points to an array allocated by `alloc_node_to_cpumask`.
    unsafe {
        let nr_node_ids = bindings::grp_nr_node_ids();
        let mut node: c_int = 0;
        while node < nr_node_ids {
            bindings::grp_free_cpumask_var(masks.add(node as usize) as *mut bindings::cpumask);
            node += 1;
        }
        bindings::kfree(masks as *const c_void);
    }
}

#[cfg(CONFIG_SMP = "y")]
unsafe fn build_node_to_cpumask(masks: *mut bindings::cpumask_var_t) {
    // SAFETY: `masks` is a valid array of allocated cpumask vars indexed by node id.
    unsafe {
        let nr_cpu_ids = bindings::grp_nr_cpu_ids();
        let mut cpu: c_int = -1;
        loop {
            cpu = bindings::grp_cpumask_next_possible(cpu);
            if (cpu as c_uint) >= nr_cpu_ids {
                break;
            }
            let node = bindings::grp_cpu_to_node(cpu);
            bindings::grp_cpumask_set_cpu(cpu, masks.add(node as usize) as *mut bindings::cpumask);
        }
    }
}

#[cfg(CONFIG_SMP = "y")]
unsafe fn get_nodes_in_cpumask(
    node_to_cpumask: *mut bindings::cpumask_var_t,
    mask: *const bindings::cpumask,
    nodemsk: *mut bindings::nodemask_t,
) -> c_int {
    // SAFETY: All pointers are valid; helper functions perform primitive cpumask/nodemask ops.
    unsafe {
        let mut nodes: c_int = 0;
        let nr_node_ids = bindings::grp_nr_node_ids();
        let mut n: c_int = 0;
        while n < nr_node_ids {
            let node_mask = node_to_cpumask.add(n as usize) as *const bindings::cpumask;
            if bindings::grp_cpumask_intersects(mask, node_mask) {
                bindings::grp_node_set(n, nodemsk);
                nodes += 1;
            }
            n += 1;
        }
        nodes
    }
}

#[cfg(CONFIG_SMP = "y")]
unsafe extern "C" fn ncpus_cmp_func(l: *const c_void, r: *const c_void) -> c_int {
    // SAFETY: `sort` passes pointers to `NodeGroups` elements.
    unsafe {
        let ln = &*(l as *const NodeGroups);
        let rn = &*(r as *const NodeGroups);
        // Match C: `return ln->ncpus - rn->ncpus;` where fields are unsigned int.
        // Unsigned subtraction then implicit conversion to int in C.
        ln.ncpus().wrapping_sub(rn.ncpus()) as c_int
    }
}

#[cfg(CONFIG_SMP = "y")]
unsafe fn alloc_groups_to_nodes(
    mut numgrps: c_uint,
    numcpus: c_uint,
    node_groups: *mut NodeGroups,
    num_nodes: c_uint,
) {
    // SAFETY: `node_groups` points to `num_nodes` valid elements.
    unsafe {
        let mut remaining_ncpus: c_uint = numcpus;

        bindings::sort(
            node_groups as *mut c_void,
            num_nodes as usize,
            core::mem::size_of::<NodeGroups>(),
            Some(ncpus_cmp_func),
            None,
        );

        /*
         * Allocate groups for each node according to the ratio of this
         * node's nr_cpus to remaining un-assigned ncpus. 'numgrps' is
         * bigger than number of active numa nodes. Always start the
         * allocation from the node with minimized nr_cpus.
         *
         * This way guarantees that each active node gets allocated at
         * least one group, and the theory is simple: over-allocation
         * is only done when this node is assigned by one group, so
         * other nodes will be allocated >= 1 groups, since 'numgrps' is
         * bigger than number of numa nodes.
         *
         * One perfect invariant is that number of allocated groups for
         * each node is <= CPU count of this node.
         */
        let mut n: c_uint = 0;
        while n < num_nodes {
            let ng = &mut *node_groups.add(n as usize);
            if ng.ncpus() == c_uint::MAX {
                n += 1;
                continue;
            }

            grp_warn_on_once!(numgrps == 0, GRP_WARN_SITE_ALLOC_GROUPS_NUMGRPS);

            let ncpus = ng.ncpus();
            let mut ngroups = numgrps.wrapping_mul(ncpus) / remaining_ncpus;
            if ngroups < 1 {
                ngroups = 1;
            }
            grp_warn_on_once!(ngroups > ncpus, GRP_WARN_SITE_ALLOC_GROUPS_NGROUPS);

            ng.set_ngroups(ngroups);

            remaining_ncpus -= ncpus;
            numgrps -= ngroups;
            n += 1;
        }
    }
}

/*
 * Allocate group number for each node, so that for each node:
 *
 * 1) the allocated number is >= 1
 *
 * 2) the allocated number is <= active CPU number of this node
 *
 * The actual allocated total groups may be less than @numgrps when
 * active total CPU number is less than @numgrps.
 *
 * Active CPUs means the CPUs in '@cpu_mask AND @node_to_cpumask[]'
 * for each node.
 */
#[cfg(CONFIG_SMP = "y")]
unsafe fn alloc_nodes_groups(
    mut numgrps: c_uint,
    node_to_cpumask: *mut bindings::cpumask_var_t,
    cpu_mask: *const bindings::cpumask,
    nodemsk: bindings::nodemask_t,
    nmsk: *mut bindings::cpumask,
    node_groups: *mut NodeGroups,
) {
    // SAFETY: Pointers are valid and node_groups has nr_node_ids entries.
    unsafe {
        let nr_node_ids = bindings::grp_nr_node_ids();
        let mut n: c_uint = 0;
        let mut numcpus: c_uint = 0;

        while (n as c_int) < nr_node_ids {
            let ng = &mut *node_groups.add(n as usize);
            ng.id = n;
            ng.set_ncpus(c_uint::MAX);
            n += 1;
        }

        n = 0;
        while (n as c_int) < nr_node_ids {
            if !(bindings::grp_node_isset(n as c_int, &nodemsk as *const bindings::nodemask_t))
            {
                n += 1;
                continue;
            }

            let node_mask = node_to_cpumask.add(n as usize) as *const bindings::cpumask;
            bindings::grp_cpumask_and(nmsk, cpu_mask, node_mask);
            let ncpus = bindings::grp_cpumask_weight(nmsk);

            if ncpus == 0 {
                n += 1;
                continue;
            }
            numcpus += ncpus;
            (*node_groups.add(n as usize)).set_ncpus(ncpus);
            n += 1;
        }

        if numcpus < numgrps {
            numgrps = numcpus;
        }
        alloc_groups_to_nodes(numgrps, numcpus, node_groups, nr_node_ids as c_uint);
    }
}

#[cfg(CONFIG_SMP = "y")]
unsafe fn assign_cpus_to_groups(
    ncpus: c_uint,
    nmsk: *mut bindings::cpumask,
    nv: *const NodeGroups,
    masks: *mut bindings::cpumask,
    curgrp: *mut c_uint,
    last_grp: c_uint,
) {
    // SAFETY: All pointers are valid; masks has last_grp entries.
    unsafe {
        let nv_ref = &*nv;
        /* Account for rounding errors */
        let mut extra_grps = ncpus.wrapping_sub(nv_ref.ngroups().wrapping_mul(ncpus / nv_ref.ngroups()));

        /* Spread allocated groups on CPUs of the current node */
        let mut v: c_uint = 0;
        while v < nv_ref.ngroups() {
            let mut cpus_per_grp = ncpus / nv_ref.ngroups();

            /* Account for extra groups to compensate rounding errors */
            if extra_grps != 0 {
                cpus_per_grp += 1;
                extra_grps -= 1;
            }

            /*
             * wrapping has to be considered given 'startgrp'
             * may start anywhere
             */
            if *curgrp >= last_grp {
                *curgrp = 0;
            }
            grp_spread_init_one(masks.add(*curgrp as usize), nmsk, cpus_per_grp);

            *curgrp += 1;
            v += 1;
        }
    }
}

#[cfg(CONFIG_SMP = "y")]
unsafe fn alloc_cluster_groups(
    ncpus: c_uint,
    ngroups: c_uint,
    node_cpumask: *mut bindings::cpumask,
    msk: *mut bindings::cpumask,
    clusters_ptr: *mut *mut *const bindings::cpumask,
    cluster_groups_ptr: *mut *mut NodeGroups,
) -> c_uint {
    // SAFETY: All pointers are valid. `msk` is an allocated cpumask var.
    unsafe {
        let mut ncluster: c_uint = 0;
        let nr_cpu_ids = bindings::grp_nr_cpu_ids();

        bindings::grp_cpumask_copy(msk, node_cpumask as *const bindings::cpumask);

        /* Probe how many clusters in this node. */
        loop {
            let cpu = bindings::grp_cpumask_first(msk as *const bindings::cpumask);
            if (cpu as c_uint) >= nr_cpu_ids {
                break;
            }

            let cluster_mask = bindings::grp_topology_cluster_cpumask(cpu);
            if bindings::grp_cpumask_weight(cluster_mask) == 0 {
                return 0;
            }
            /* Clean out CPUs on the same cluster. */
            bindings::grp_cpumask_andnot(
                msk,
                msk as *const bindings::cpumask,
                cluster_mask,
            );
            ncluster += 1;
        }

        /* If ngroups < ncluster, cross cluster is inevitable, skip. */
        if ncluster == 0 || ncluster > ngroups {
            return 0;
        }

        /* Allocate memory based on cluster number. */
        let clusters = bindings::grp_zalloc_bytes_array(
            core::mem::size_of::<*const bindings::cpumask>(),
            ncluster,
        ) as *mut *const bindings::cpumask;
        if clusters.is_null() {
            return 0;
        }
        let cluster_groups = bindings::grp_zalloc_bytes_array(
            core::mem::size_of::<NodeGroups>(),
            ncluster,
        ) as *mut NodeGroups;
        if cluster_groups.is_null() {
            bindings::kfree(clusters as *const c_void);
            return 0;
        }

        /* Filling cluster info for later process. */
        bindings::grp_cpumask_copy(msk, node_cpumask as *const bindings::cpumask);
        let mut n: c_uint = 0;
        while n < ncluster {
            let cpu = bindings::grp_cpumask_first(msk as *const bindings::cpumask);
            let cluster_mask = bindings::grp_topology_cluster_cpumask(cpu);
            let nc = bindings::grp_cpumask_weight_and(
                cluster_mask,
                node_cpumask as *const bindings::cpumask,
            );
            *clusters.add(n as usize) = cluster_mask;
            let cg = &mut *cluster_groups.add(n as usize);
            cg.id = n;
            cg.set_ncpus(nc);
            bindings::grp_cpumask_andnot(
                msk,
                msk as *const bindings::cpumask,
                cluster_mask,
            );
            n += 1;
        }

        alloc_groups_to_nodes(ngroups, ncpus, cluster_groups, ncluster);

        *clusters_ptr = clusters;
        *cluster_groups_ptr = cluster_groups;
        ncluster
    }
}

/*
 * Try group CPUs evenly for cluster locality within a NUMA node.
 *
 * Return: true if success, false otherwise.
 */
#[cfg(CONFIG_SMP = "y")]
unsafe fn __try_group_cluster_cpus(
    ncpus: c_uint,
    ngroups: c_uint,
    node_cpumask: *mut bindings::cpumask,
    masks: *mut bindings::cpumask,
    curgrp: *mut c_uint,
    last_grp: c_uint,
) -> bool {
    // SAFETY: All pointers are valid for the duration of the call.
    unsafe {
        let mut nmsk: bindings::cpumask_var_t = core::mem::zeroed();
        if !(bindings::grp_zalloc_cpumask_var(&mut nmsk as *mut bindings::cpumask_var_t, bindings::GFP_KERNEL as _))
        {
            return false;
        }

        let mut clusters: *mut *const bindings::cpumask = core::ptr::null_mut();
        let mut cluster_groups: *mut NodeGroups = core::ptr::null_mut();
        let ncluster = alloc_cluster_groups(
            ncpus,
            ngroups,
            node_cpumask,
            nmsk.as_mut_ptr(),
            &mut clusters as *mut *mut *const bindings::cpumask,
            &mut cluster_groups as *mut *mut NodeGroups,
        );

        if ncluster == 0 {
            bindings::grp_free_cpumask_var(nmsk.as_mut_ptr());
            return false;
        }

        let mut i: c_uint = 0;
        while i < ncluster {
            let nv = cluster_groups.add(i as usize);

            /* Get the cpus on this cluster. */
            let cluster_mask = *clusters.add((*nv).id as usize);
            bindings::grp_cpumask_and(
                nmsk.as_mut_ptr(),
                node_cpumask as *const bindings::cpumask,
                cluster_mask,
            );
            let nc = bindings::grp_cpumask_weight(nmsk.as_ptr());
            if nc == 0 {
                i += 1;
                continue;
            }
            grp_warn_on_once!((*nv).ngroups() > nc, GRP_WARN_SITE_CLUSTER_NGROUPS);

            assign_cpus_to_groups(nc, nmsk.as_mut_ptr(), nv, masks, curgrp, last_grp);
            i += 1;
        }

        bindings::kfree(cluster_groups as *const c_void);
        bindings::kfree(clusters as *const c_void);
        bindings::grp_free_cpumask_var(nmsk.as_mut_ptr());
        true
    }
}

#[cfg(CONFIG_SMP = "y")]
unsafe fn __group_cpus_evenly(
    startgrp: c_uint,
    numgrps: c_uint,
    node_to_cpumask: *mut bindings::cpumask_var_t,
    cpu_mask: *const bindings::cpumask,
    nmsk: *mut bindings::cpumask,
    masks: *mut bindings::cpumask,
) -> c_int {
    // SAFETY: All pointers are valid; masks has numgrps entries.
    unsafe {
        let mut i: c_uint;
        let mut n: c_int;
        let nodes: c_int;
        let mut done: c_uint = 0;
        let last_grp = numgrps;
        let mut curgrp = startgrp;
        let mut nodemsk: bindings::nodemask_t = core::mem::zeroed();
        bindings::grp_nodes_clear(&mut nodemsk as *mut bindings::nodemask_t);

        if bindings::grp_cpumask_empty(cpu_mask) {
            return 0;
        }

        nodes = get_nodes_in_cpumask(node_to_cpumask, cpu_mask, &mut nodemsk as *mut bindings::nodemask_t);

        /*
         * If the number of nodes in the mask is greater than or equal the
         * number of groups we just spread the groups across the nodes.
         */
        if numgrps <= nodes as c_uint {
            n = 0;
            let nr_node_ids = bindings::grp_nr_node_ids();
            while n < nr_node_ids {
                if !(bindings::grp_node_isset(n, &nodemsk as *const bindings::nodemask_t)) {
                    n += 1;
                    continue;
                }
                /* Ensure that only CPUs which are in both masks are set */
                let node_mask = node_to_cpumask.add(n as usize) as *const bindings::cpumask;
                bindings::grp_cpumask_and(nmsk, cpu_mask, node_mask);
                bindings::grp_cpumask_or(
                    masks.add(curgrp as usize),
                    masks.add(curgrp as usize) as *const bindings::cpumask,
                    nmsk,
                );
                curgrp += 1;
                if curgrp == last_grp {
                    curgrp = 0;
                }
                n += 1;
            }
            return numgrps as c_int;
        }

        let nr_node_ids = bindings::grp_nr_node_ids();
        // Upstream kzalloc_objs(struct node_groups, nr_node_ids): size_mul-checked,
        // zeroed, GFP_KERNEL. Rust-side layout equivalence: repr(C) two u32 fields = 8 bytes.
        const _: () = assert!(core::mem::size_of::<NodeGroups>() == 8);
        let node_groups = bindings::grp_zalloc_bytes_array(
            core::mem::size_of::<NodeGroups>(),
            nr_node_ids as c_uint,
        ) as *mut NodeGroups;
        if node_groups.is_null() {
            return -(bindings::ENOMEM as c_int);
        }

        /* allocate group number for each node */
        alloc_nodes_groups(
            numgrps,
            node_to_cpumask,
            cpu_mask,
            nodemsk,
            nmsk,
            node_groups,
        );

        i = 0;
        while (i as c_int) < nr_node_ids {
            let nv = node_groups.add(i as usize);
            if (*nv).ngroups() == c_uint::MAX {
                i += 1;
                continue;
            }

            /* Get the cpus on this node which are in the mask */
            let node_mask = node_to_cpumask.add((*nv).id as usize) as *const bindings::cpumask;
            bindings::grp_cpumask_and(nmsk, cpu_mask, node_mask);
            let ncpus = bindings::grp_cpumask_weight(nmsk);
            if ncpus == 0 {
                i += 1;
                continue;
            }

            grp_warn_on_once!((*nv).ngroups() > ncpus, GRP_WARN_SITE_EVENLY_NGROUPS);

            if __try_group_cluster_cpus(ncpus, (*nv).ngroups(), nmsk, masks, &mut curgrp, last_grp) {
                done += (*nv).ngroups();
                i += 1;
                continue;
            }

            assign_cpus_to_groups(ncpus, nmsk, nv, masks, &mut curgrp, last_grp);
            done += (*nv).ngroups();
            i += 1;
        }
        bindings::kfree(node_groups as *const c_void);
        done as c_int
    }
}

/// group_cpus_evenly - Group all CPUs evenly per NUMA/CPU locality
/// @numgrps: number of groups
/// @nummasks: number of initialized cpumasks
///
/// Return: cpumask array if successful, NULL otherwise. And each element
/// includes CPUs assigned to this group. nummasks contains the number
/// of initialized masks which can be less than numgrps.
///
/// Try to put close CPUs from viewpoint of CPU and NUMA locality into
/// same group, and run two-stage grouping:
///	1) allocate present CPUs on these groups evenly first
///	2) allocate other possible CPUs on these groups evenly
///
/// We guarantee in the resulted grouping that all CPUs are covered, and
/// no same CPU is assigned to multiple groups
///
/// # Safety
///
/// - `nummasks` must be a valid, writable pointer to an initialized `c_uint` when
///   the function returns a non-null result.
/// - The caller must be in a context where `GFP_KERNEL` allocation is allowed.
/// - Returned cpumask array, if non-null, is allocated with `kcalloc` and must be
///   freed by the caller with `kfree` (matching upstream contract).
#[no_mangle]
pub unsafe extern "C" fn group_cpus_evenly(
    numgrps: c_uint,
    nummasks: *mut c_uint,
) -> *mut bindings::cpumask {
    // SAFETY: This function follows the upstream C implementation and relies on
    // kernel cpumask/nodemask/topology helpers and allocator primitives.
    unsafe {
        if numgrps == 0 {
            return core::ptr::null_mut();
        }

        #[cfg(CONFIG_SMP = "y")]
        {
            let mut curgrp: c_uint = 0;
            let nr_present: c_uint;
            let mut nr_others: c_uint = 0;
            let mut nmsk: bindings::cpumask_var_t = core::mem::zeroed();
            let mut npresmsk: bindings::cpumask_var_t = core::mem::zeroed();
            let mut ret: c_int;
            let masks: *mut bindings::cpumask;

            if !(bindings::grp_zalloc_cpumask_var(&mut nmsk as *mut bindings::cpumask_var_t, bindings::GFP_KERNEL as _))
            {
                return core::ptr::null_mut();
            }

            if !(bindings::grp_zalloc_cpumask_var(&mut npresmsk as *mut bindings::cpumask_var_t, bindings::GFP_KERNEL as _))
            {
                bindings::grp_free_cpumask_var(nmsk.as_mut_ptr());
                return core::ptr::null_mut();
            }

            let node_to_cpumask = alloc_node_to_cpumask();
            if node_to_cpumask.is_null() {
                bindings::grp_free_cpumask_var(npresmsk.as_mut_ptr());
                bindings::grp_free_cpumask_var(nmsk.as_mut_ptr());
                return core::ptr::null_mut();
            }

            masks = bindings::grp_zalloc_cpumask_array(numgrps);
            if masks.is_null() {
                free_node_to_cpumask(node_to_cpumask);
                bindings::grp_free_cpumask_var(npresmsk.as_mut_ptr());
                bindings::grp_free_cpumask_var(nmsk.as_mut_ptr());
                return core::ptr::null_mut();
            }

            build_node_to_cpumask(node_to_cpumask);

            /*
             * Make a local cache of 'cpu_present_mask', so the two stages
             * spread can observe consistent 'cpu_present_mask' without holding
             * cpu hotplug lock, then we can reduce deadlock risk with cpu
             * hotplug code.
             *
             * Here CPU hotplug may happen when reading `cpu_present_mask`, and
             * we can live with the case because it only affects that hotplug
             * CPU is handled in the 1st or 2nd stage, and either way is correct
             * from API user viewpoint since 2-stage spread is sort of
             * optimization.
             */
            bindings::grp_cpumask_copy(
                npresmsk.as_mut_ptr(),
                bindings::grp_cpu_present_mask(),
            );

            /* grouping present CPUs first */
            ret = __group_cpus_evenly(
                curgrp,
                numgrps,
                node_to_cpumask,
                npresmsk.as_ptr(),
                nmsk.as_mut_ptr(),
                masks,
            );
            if ret < 0 {
                free_node_to_cpumask(node_to_cpumask);
                bindings::grp_free_cpumask_var(npresmsk.as_mut_ptr());
                bindings::grp_free_cpumask_var(nmsk.as_mut_ptr());
                bindings::kfree(masks as *const c_void);
                return core::ptr::null_mut();
            }
            nr_present = ret as c_uint;

            /*
             * Allocate non present CPUs starting from the next group to be
             * handled. If the grouping of present CPUs already exhausted the
             * group space, assign the non present CPUs to the already
             * allocated out groups.
             */
            if nr_present >= numgrps {
                curgrp = 0;
            } else {
                curgrp = nr_present;
            }
            bindings::grp_cpumask_andnot_present(
                npresmsk.as_mut_ptr(),
                npresmsk.as_ptr(),
            );
            ret = __group_cpus_evenly(
                curgrp,
                numgrps,
                node_to_cpumask,
                npresmsk.as_ptr(),
                nmsk.as_mut_ptr(),
                masks,
            );
            if ret >= 0 {
                nr_others = ret as c_uint;
            }

            free_node_to_cpumask(node_to_cpumask);
            bindings::grp_free_cpumask_var(npresmsk.as_mut_ptr());
            bindings::grp_free_cpumask_var(nmsk.as_mut_ptr());

            if ret < 0 {
                bindings::kfree(masks as *const c_void);
                return core::ptr::null_mut();
            }
            let total = nr_present.wrapping_add(nr_others);
            *nummasks = if total < numgrps { total } else { numgrps };
            return masks;
        }

        #[cfg(not(CONFIG_SMP = "y"))]
        {
            let masks = bindings::grp_zalloc_cpumask_array(numgrps);
            if masks.is_null() {
                return core::ptr::null_mut();
            }

            /* assign all CPUs(cpu 0) to the 1st group only */
            bindings::grp_cpumask_copy(
                masks,
                bindings::grp_cpu_possible_mask(),
            );
            *nummasks = 1;
            return masks;
        }
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(group_cpus_rust)]
mod tests {
    use super::*;

    /// Upstream-documented guarantee: all CPUs are covered, and no CPU is
    /// assigned to multiple groups. Verifiable with any NUMA topology because
    /// coverage/disjointness do not depend on node count.
    unsafe fn check_coverage_disjoint(numgrps: c_uint) {
        let mut nummasks: c_uint = 0;
        let masks = unsafe { group_cpus_evenly(numgrps, &mut nummasks as *mut c_uint) };
        assert!(!masks.is_null(), "numgrps={} must succeed", numgrps);
        assert!(nummasks >= 1 && nummasks <= numgrps);

        let nr_cpu_ids = unsafe { bindings::grp_nr_cpu_ids() };
        let mut total: c_uint = 0;
        let mut i: c_uint = 0;
        while i < nummasks {
            let w = unsafe {
                bindings::grp_cpumask_weight(masks.add(i as usize) as *const bindings::cpumask)
            };
            total = total.wrapping_add(w);
            // pairwise disjointness against all later masks
            let mut j = i + 1;
            while j < nummasks {
                let shared = unsafe {
                    bindings::grp_cpumask_weight_and(
                        masks.add(i as usize) as *const bindings::cpumask,
                        masks.add(j as usize) as *const bindings::cpumask,
                    )
                };
                assert_eq!(shared, 0, "masks {} and {} overlap", i, j);
                j += 1;
            }
            i += 1;
        }

        // every possible cpu is covered exactly once: total assignments == possible cpu count
        let possible = unsafe {
            bindings::grp_cpumask_weight(bindings::grp_cpu_possible_mask())
        };
        assert_eq!(total, possible, "coverage mismatch numgrps={}", numgrps);
        let _ = nr_cpu_ids;

        unsafe { bindings::kfree(masks as *const c_void) };
    }

    #[test]
    fn zero_groups_returns_null() {
        let mut nummasks: c_uint = 0xdeadbeef;
        let masks = unsafe { group_cpus_evenly(0, &mut nummasks as *mut c_uint) };
        assert!(masks.is_null());
    }

    #[test]
    fn single_group_covers_all() {
        unsafe { check_coverage_disjoint(1) };
    }

    #[test]
    fn two_groups_cover_disjoint() {
        unsafe { check_coverage_disjoint(2) };
    }

    #[test]
    fn many_groups_cover_disjoint() {
        // numgrps beyond cpu count exercises the nr_present >= numgrps and
        // over-allocation paths.
        unsafe { check_coverage_disjoint(16) };
    }
}

kernel::export_c_symbol_gpl!(group_cpus_evenly);
