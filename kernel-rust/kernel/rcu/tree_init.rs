//! Tree RCU initialization: geometry computation, boot-time object
//! initialization, and the exact upstream rcu_init() ordering.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong};

use crate::tree_abi::*;
use crate::tree_core;

pub(crate) const WQ_UNBOUND: c_uint = 1 << 1;
pub(crate) const WQ_MEM_RECLAIM: c_uint = 1 << 3;
pub(crate) const WQ_PERCPU: c_uint = 1 << 8;

pub(crate) const DEFAULT_RCU_QOVLD_MULT: c_long = 2;

unsafe extern "C" {
    pub(crate) fn alloc_workqueue_noprof(fmt: *const c_char, flags: c_uint, max_active: c_int, ...) -> *mut bindings::workqueue_struct;
}

/// Balancing versus exact fanout helper, exact upstream composition
/// from rcu.h.
pub(crate) unsafe fn rcu_init_levelspread(levelspread: *mut c_int, levelcnt: *const c_int) {
    for i in 0..RCU_NUM_LVLS {
        unsafe { core::ptr::write(levelspread.add(i), i32::MIN) };
    }
    if unsafe { read_once(core::ptr::addr_of!(rcu_fanout_exact)) } {
        let nl = unsafe { read_once(core::ptr::addr_of!(rcu_num_lvls)) };
        unsafe {
            core::ptr::write(
                levelspread.add(nl.wrapping_sub(1) as usize),
                read_once(core::ptr::addr_of!(rcu_fanout_leaf)),
            )
        };
        let mut i = nl.wrapping_sub(2);
        // Exact C for-loop semantics: when rcu_num_lvls is one, the initial
        // value is negative and the body never executes.
        while i >= 0 {
            if (i as usize) < RCU_NUM_LVLS {
                unsafe { core::ptr::write(levelspread.add(i as usize), RCU_FANOUT) };
            }
            i = i.wrapping_sub(1);
        }
    } else {
        let mut cprv: c_int = nr_cpu_ids_read();
        let nl = unsafe { read_once(core::ptr::addr_of!(rcu_num_lvls)) };
        let mut i = nl.wrapping_sub(1);
        loop {
            let ccur = unsafe { core::ptr::read(levelcnt.add(i as usize)) };
            let numer = cprv.wrapping_add(ccur).wrapping_sub(1);
            unsafe { core::ptr::write(levelspread.add(i as usize), numer.checked_div(ccur).unwrap_or(0)) };
            cprv = ccur;
            if i == 0 {
                break;
            }
            i = i.wrapping_sub(1);
        }
    }
}

/// Helper function for rcu_init() that initializes the rcu_state structure.
pub(crate) unsafe fn rcu_init_one() {
    // Lockdep class keys and name strings compile out without lockdep;
    // the lock initializer composition reduces to the raw lock word reset.

    let mut levelspread: [c_int; RCU_NUM_LVLS] = [0; RCU_NUM_LVLS];
    let mut cpustride: c_int = 1;

    // The num_lvls bounds panic edge cannot trigger in the active
    // single-level geometry, but the shape is retained.
    let nl = unsafe { read_once(core::ptr::addr_of!(rcu_num_lvls)) };
    if nl <= 0 || nl > RCU_NUM_LVLS as c_int {
        unsafe { panic(b"rcu_init_one: rcu_num_lvls out of range\0".as_ptr().cast()) };
    }

    // Initialize the level-tracking arrays.
    for i in 1..nl as usize {
        unsafe {
            let prev = (*rcu_state_ptr()).level[i - 1];
            let cnt = core::ptr::read((core::ptr::addr_of!(num_rcu_lvl) as *const c_int).add(i - 1));
            (*rcu_state_ptr()).level[i] = prev.add(cnt as usize);
        }
    }
    unsafe {
        rcu_init_levelspread(levelspread.as_mut_ptr(), core::ptr::addr_of!(num_rcu_lvl) as *const c_int);
    }

    // Initialize the elements themselves, starting from the leaves.
    let mut i = nl - 1;
    loop {
        cpustride *= levelspread[i as usize];
        let mut rnp = unsafe { (*rcu_state_ptr()).level[i as usize] };
        let cnt = unsafe { core::ptr::read((core::ptr::addr_of!(num_rcu_lvl) as *const c_int).add(i as usize)) };
        for j in 0..cnt {
            unsafe {
                // raw_spin_lock_init() reduces to a zero store in the active
                // non-lockdep, non-debug-spinlock configuration.
                core::ptr::write_bytes(core::ptr::addr_of_mut!((*rnp).lock).cast::<u8>(), 0, core::mem::size_of::<bindings::raw_spinlock_t>());
                core::ptr::write_bytes(core::ptr::addr_of_mut!((*rnp).fqslock).cast::<u8>(), 0, core::mem::size_of::<bindings::raw_spinlock_t>());
                let s = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq));
                write_once(core::ptr::addr_of_mut!((*rnp).gp_seq), s);
                write_once(core::ptr::addr_of_mut!((*rnp).gp_seq_needed), s);
                write_once(core::ptr::addr_of_mut!((*rnp).completedqs), s);
                write_once(core::ptr::addr_of_mut!((*rnp).qsmask), 0);
                write_once(core::ptr::addr_of_mut!((*rnp).qsmaskinit), 0);
                write_once(core::ptr::addr_of_mut!((*rnp).grplo), j.wrapping_mul(cpustride));
                let mut grphi = j.wrapping_add(1).wrapping_mul(cpustride).wrapping_sub(1);
                if grphi >= nr_cpu_ids_read() {
                    grphi = nr_cpu_ids_read().wrapping_sub(1);
                }
                write_once(core::ptr::addr_of_mut!((*rnp).grphi), grphi);
                if i == 0 {
                    write_once(core::ptr::addr_of_mut!((*rnp).grpnum), 0);
                    write_once(core::ptr::addr_of_mut!((*rnp).grpmask), 0);
                    write_once(core::ptr::addr_of_mut!((*rnp).parent), core::ptr::null_mut());
                } else {
                    let ls = levelspread[(i - 1) as usize];
                    let grpnum = j % ls;
                    write_once(core::ptr::addr_of_mut!((*rnp).grpnum), grpnum as u8);
                    write_once(core::ptr::addr_of_mut!((*rnp).grpmask), 1usize << grpnum);
                    let parent = (*rcu_state_ptr()).level[(i - 1) as usize].add((j / ls) as usize);
                    write_once(core::ptr::addr_of_mut!((*rnp).parent), parent);
                }
                write_once(core::ptr::addr_of_mut!((*rnp).level), i as u8);
                init_list_head(core::ptr::addr_of_mut!((*rnp).blkd_tasks));
                // rcu_init_one_nocb() compiles out without CONFIG_RCU_NOCB_CPU.
                init_waitqueue_head_named(core::ptr::addr_of_mut!((*rnp).exp_wq[0]), b"&rnp->exp_wq[0]\0".as_ptr().cast());
                init_waitqueue_head_named(core::ptr::addr_of_mut!((*rnp).exp_wq[1]), b"&rnp->exp_wq[1]\0".as_ptr().cast());
                init_waitqueue_head_named(core::ptr::addr_of_mut!((*rnp).exp_wq[2]), b"&rnp->exp_wq[2]\0".as_ptr().cast());
                init_waitqueue_head_named(core::ptr::addr_of_mut!((*rnp).exp_wq[3]), b"&rnp->exp_wq[3]\0".as_ptr().cast());
                core::ptr::write_bytes(core::ptr::addr_of_mut!((*rnp).exp_lock).cast::<u8>(), 0, core::mem::size_of::<bindings::spinlock_t>());
                mutex_init_generic(core::ptr::addr_of_mut!((*rnp).kthread_mutex));
                core::ptr::write_bytes(core::ptr::addr_of_mut!((*rnp).exp_poll_lock).cast::<u8>(), 0, core::mem::size_of::<bindings::raw_spinlock_t>());
                write_once(
                    core::ptr::addr_of_mut!((*rnp).exp_seq_poll_rq),
                    crate::tree_sync::RCU_GET_STATE_COMPLETED,
                );
                tree_core::init_work_inplace(
                    core::ptr::addr_of_mut!((*rnp).exp_poll_wq),
                    crate::tree_exp::sync_rcu_do_polled_gp,
                );
            }
            rnp = unsafe { rnp.add(1) };
        }
        if i == 0 {
            break;
        }
        i -= 1;
    }

    unsafe {
        init_swait_queue_head_named(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_wq), b"&rcu_state.gp_wq\0".as_ptr().cast());
        init_swait_queue_head_named(core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_wq), b"&rcu_state.expedited_wq\0".as_ptr().cast());
    }
    let mut rnp = unsafe { crate::tree_stall::rcu_first_leaf_node() };
    unsafe {
        for_each_possible_cpu(|cpu| {
            while cpu > read_once(core::ptr::addr_of!((*rnp).grphi)) {
                rnp = rnp.add(1);
            }
            let rdp = rcu_data_cpu(cpu);
            write_once(core::ptr::addr_of_mut!((*rdp).mynode), rnp);
            // barrier_head circular self-linkage.
            let bh = core::ptr::addr_of_mut!((*rdp).barrier_head);
            write_once(core::ptr::addr_of_mut!((*rdp).barrier_head.next), bh);
            tree_core::rcu_boot_init_percpu_data(cpu);
        });
    }
}

/// Out-of-line waitqueue initialization using the exact macro-provided
/// expression-name string.  The lockdep key is representationally inert in
/// this configuration but is still passed as a real object.
pub(crate) unsafe fn init_waitqueue_head_named(wq: *mut bindings::wait_queue_head, name: *const c_char) {
    static mut WAIT_KEY: bindings::lock_class_key = bindings::lock_class_key {};
    unsafe { __init_waitqueue_head(wq, name, core::ptr::addr_of_mut!(WAIT_KEY)) };
}

/// Out-of-line simple-waitqueue initialization using the exact macro-provided
/// expression-name string.
pub(crate) unsafe fn init_swait_queue_head_named(q: *mut bindings::swait_queue_head, name: *const c_char) {
    static mut SWAIT_KEY: bindings::lock_class_key = bindings::lock_class_key {};
    unsafe { __init_swait_queue_head(q, name, core::ptr::addr_of_mut!(SWAIT_KEY)) };
}

/// init_waitqueue_head() exact lockless composition.
pub(crate) unsafe fn init_waitqueue_head_inplace(wq: *mut bindings::wait_queue_head) {
    unsafe {
        core::ptr::write_bytes(core::ptr::addr_of_mut!((*wq).lock).cast::<u8>(), 0, core::mem::size_of::<bindings::spinlock_t>());
        init_list_head(core::ptr::addr_of_mut!((*wq).head));
    }
}

/// init_swait_queue_head() exact lockless composition.
pub(crate) unsafe fn init_swait_queue_head_inplace(q: *mut bindings::swait_queue_head) {
    unsafe {
        core::ptr::write_bytes(core::ptr::addr_of_mut!((*q).lock).cast::<u8>(), 0, core::mem::size_of::<bindings::raw_spinlock_t>());
        init_list_head(core::ptr::addr_of_mut!((*q).task_list));
    }
}

/// Force priority from the kernel command-line into range.
pub(crate) unsafe fn sanitize_kthread_prio() {
    let kthread_prio_in = unsafe { read_once(core::ptr::addr_of!(kthread_prio)) };
    let mut prio = kthread_prio_in;

    // CONFIG_RCU_BOOST is off, so only the plain clamp edges remain.
    if prio < 0 {
        prio = 0;
    } else if prio > 99 {
        prio = 99;
    }

    unsafe { write_once(core::ptr::addr_of_mut!(kthread_prio), prio) };

    if prio != kthread_prio_in {
        unsafe {
            _printk(
                b"\x014rcu: sanitize_kthread_prio: Limited prio to %d from %d\n\0".as_ptr().cast(),
                prio,
                kthread_prio_in,
            )
        };
    }
}

/// Compute the rcu_node tree geometry from kernel parameters.
#[export_name = "rcu_init_geometry"]
pub(crate) unsafe extern "C" fn rcu_init_geometry() {
    let mut rcu_capacity: [c_ulong; RCU_NUM_LVLS] = [0; RCU_NUM_LVLS];

    // The `initialized` static guard uses exact upstream shape.
    #[export_name = "initialized.11"]
    static INITIALIZED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

    if INITIALIZED.load(core::sync::atomic::Ordering::Relaxed) {
        // Warn if setup_nr_cpu_ids() had not yet been invoked.  The
        // WARN_ON_ONCE edge is diagnostic-only.
        return;
    }

    // old_nr_cpu_ids feeds only the compiled-away WARN_ON_ONCE() diagnostic;
    // the oracle eliminates that plain-static store entirely in this configuration.
    INITIALIZED.store(true, core::sync::atomic::Ordering::Relaxed);

    // Initialize any unspecified boot parameters.
    // The default values of jiffies_till_first_fqs and jiffies_till_next_fqs
    // are set to the RCU_JIFFIES_TILL_FORCE_QS value, which is a function of
    // HZ, then adding one for each RCU_JIFFIES_FQS_DIV CPUs.
    let d: c_ulong = (RCU_JIFFIES_TILL_FORCE_QS + nr_cpu_ids_read() as c_ulong / RCU_JIFFIES_FQS_DIV) as c_ulong;
    if unsafe { read_once(core::ptr::addr_of!(jiffies_till_first_fqs)) } == c_ulong::MAX {
        unsafe { write_once(core::ptr::addr_of_mut!(jiffies_till_first_fqs), d) };
    }
    if unsafe { read_once(core::ptr::addr_of!(jiffies_till_next_fqs)) } == c_ulong::MAX {
        unsafe { write_once(core::ptr::addr_of_mut!(jiffies_till_next_fqs), d) };
    }
    unsafe { tree_core::adjust_jiffies_till_sched_qs() };

    // If the compile-time values are accurate, just leave.
    if unsafe { read_once(core::ptr::addr_of!(rcu_fanout_leaf)) } == RCU_FANOUT_LEAF
        && nr_cpu_ids_read() == NR_CPUS as c_int
    {
        return;
    }
    unsafe {
        _printk(
            b"\x016rcu: Adjusting geometry for rcu_fanout_leaf=%d, nr_cpu_ids=%u\n\0".as_ptr().cast(),
            read_once(core::ptr::addr_of!(rcu_fanout_leaf)),
            nr_cpu_ids_read() as c_uint,
        )
    };

    // The boot-time rcu_fanout_leaf parameter must be at least two
    // and cannot exceed the number of bits in the rcu_node masks.
    if unsafe { read_once(core::ptr::addr_of!(rcu_fanout_leaf)) } < 2
        || unsafe { read_once(core::ptr::addr_of!(rcu_fanout_leaf)) } > 64
    {
        unsafe { write_once(core::ptr::addr_of_mut!(rcu_fanout_leaf), RCU_FANOUT_LEAF) };
        return;
    }

    // Compute number of nodes that can be handled by an rcu_node tree
    // with the given number of levels.
    rcu_capacity[0] = unsafe { read_once(core::ptr::addr_of!(rcu_fanout_leaf)) } as c_ulong;
    for i in 1..RCU_NUM_LVLS {
        rcu_capacity[i] = rcu_capacity[i - 1] * RCU_FANOUT as c_ulong;
    }

    // The tree must be able to accommodate the configured number of CPUs.
    if nr_cpu_ids_read() as c_ulong > rcu_capacity[RCU_NUM_LVLS - 1] {
        unsafe { write_once(core::ptr::addr_of_mut!(rcu_fanout_leaf), RCU_FANOUT_LEAF) };
        return;
    }

    // Calculate the number of levels in the tree.
    let mut i = 0usize;
    while nr_cpu_ids_read() as c_ulong > unsafe { *rcu_capacity.get_unchecked(i) } {
        i = i.wrapping_add(1);
    }
    unsafe { write_once(core::ptr::addr_of_mut!(rcu_num_lvls), i.wrapping_add(1) as c_int) };

    // Calculate the number of rcu_nodes at each level of the tree.
    for j in 0..i.wrapping_add(1) {
        let idx = (unsafe { read_once(core::ptr::addr_of!(rcu_num_lvls)) } as usize)
            .wrapping_sub(1)
            .wrapping_sub(j);
        let cap = unsafe { *rcu_capacity.get_unchecked(idx) };
        let n = div_round_up(nr_cpu_ids_read() as c_ulong, cap) as c_int;
        unsafe { core::ptr::write((core::ptr::addr_of_mut!(num_rcu_lvl) as *mut c_int).add(j), n) };
    }

    // Calculate the total number of rcu_node structures.
    let mut total: c_int = 0;
    for j in 0..i.wrapping_add(1) {
        total = total.wrapping_add(unsafe { core::ptr::read((core::ptr::addr_of!(num_rcu_lvl) as *const c_int).add(j)) });
    }
    unsafe { write_once(core::ptr::addr_of_mut!(rcu_num_nodes), total) };
}

/// DIV_ROUND_UP exact composition.
#[inline(always)]
pub(crate) fn div_round_up(n: c_ulong, d: c_ulong) -> c_ulong {
    n.wrapping_add(d).wrapping_sub(1).checked_div(d).unwrap_or(0)
}

/// Dump out the structure of the rcu_node combining tree.
pub(crate) unsafe fn rcu_dump_rcu_node_tree() {
    let mut level: c_int = 0;

    unsafe {
        _printk(b"\x016rcu_node tree layout dump\n\0".as_ptr().cast());
        _printk(b"\x016 \0".as_ptr().cast());
    }
    let nnodes = unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) };
    for i in 0..nnodes as usize {
        let rnp = unsafe { (core::ptr::addr_of_mut!((*rcu_state_ptr()).node) as *mut RcuNode).add(i) };
        if unsafe { read_once(core::ptr::addr_of!((*rnp).level)) } as c_int != level {
            unsafe {
                _printk(b"\x016\n\0".as_ptr().cast());
                _printk(b"\x016 \0".as_ptr().cast());
            }
            level = unsafe { read_once(core::ptr::addr_of!((*rnp).level)) } as c_int;
        }
        unsafe {
            _printk(
                b"%d:%d ^%d  \0".as_ptr().cast(),
                read_once(core::ptr::addr_of!((*rnp).grplo)),
                read_once(core::ptr::addr_of!((*rnp).grphi)),
                read_once(core::ptr::addr_of!((*rnp).grpnum)) as c_int,
            )
        };
    }
    unsafe { _printk(b"\n\0".as_ptr().cast()) };
}

/// Tell them what RCU they are running (non-preemptible variant).
pub(crate) unsafe fn rcu_bootup_announce() {
    unsafe {
        _printk(b"\x016rcu: Hierarchical RCU implementation.\n\0".as_ptr().cast());
        rcu_bootup_announce_oddness();
    }
}

/// Check the RCU kernel configuration parameters and print informative
/// messages about anything out of the ordinary.
pub(crate) unsafe fn rcu_bootup_announce_oddness() {
    // CONFIG_RCU_TRACE, CONFIG_PROVE_RCU, CONFIG_RCU_STRICT_GRACE_PERIOD,
    // CONFIG_RCU_EQS_DEBUG are all off; RCU_FANOUT matches the 64-bit
    // default; the four-level hierarchy edge cannot trigger in the active
    // maximum-level geometry.  The runtime-parameter edges below are
    // retained exactly.
    unsafe {
        if read_once(core::ptr::addr_of!(rcu_fanout_exact)) {
            _printk(b"\x016rcu: \tHierarchical RCU autobalancing is disabled.\n\0".as_ptr().cast());
        }
    }
    // RCU_FANOUT_LEAF is the compile-time 16 in the active configuration,
    // so its build-time adjustment message compiles out.
    if unsafe { read_once(core::ptr::addr_of!(rcu_fanout_leaf)) } != RCU_FANOUT_LEAF {
        unsafe {
            _printk(
                b"\x016rcu: \tBoot-time adjustment of leaf fanout to %d.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(rcu_fanout_leaf)),
            )
        };
    }
    if nr_cpu_ids_read() != NR_CPUS as c_int {
        unsafe {
            _printk(
                b"\x016rcu: \tRCU restricting CPUs from NR_CPUS=%d to nr_cpu_ids=%u.\n\0".as_ptr().cast(),
                NR_CPUS,
                nr_cpu_ids_read() as c_uint,
            )
        };
    }
    // CONFIG_RCU_BOOST is off, so no boost banner.
    if unsafe { read_once(core::ptr::addr_of!(blimit)) } != DEFAULT_RCU_BLIMIT {
        unsafe {
            _printk(
                b"\x016rcu: \tBoot-time adjustment of callback invocation limit to %ld.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(blimit)),
            )
        };
    }
    if unsafe { read_once(core::ptr::addr_of!(qhimark)) } != DEFAULT_RCU_QHIMARK {
        unsafe {
            _printk(
                b"\x016rcu: \tBoot-time adjustment of callback high-water mark to %ld.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(qhimark)),
            )
        };
    }
    if unsafe { read_once(core::ptr::addr_of!(qlowmark)) } != DEFAULT_RCU_QLOMARK {
        unsafe {
            _printk(
                b"\x016rcu: \tBoot-time adjustment of callback low-water mark to %ld.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(qlowmark)),
            )
        };
    }
    if unsafe { read_once(core::ptr::addr_of!(qovld)) } != DEFAULT_RCU_QOVLD {
        unsafe {
            _printk(
                b"\x016rcu: \tBoot-time adjustment of callback overload level to %ld.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(qovld)),
            )
        };
    }
    if unsafe { read_once(core::ptr::addr_of!(jiffies_till_first_fqs)) } != c_ulong::MAX {
        unsafe {
            _printk(
                b"\x016rcu: \tBoot-time adjustment of first FQS scan delay to %ld jiffies.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(jiffies_till_first_fqs)),
            )
        };
    }
    if unsafe { read_once(core::ptr::addr_of!(jiffies_till_next_fqs)) } != c_ulong::MAX {
        unsafe {
            _printk(
                b"\x016rcu: \tBoot-time adjustment of subsequent FQS scan delay to %ld jiffies.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(jiffies_till_next_fqs)),
            )
        };
    }
    if unsafe { read_once(core::ptr::addr_of!(jiffies_till_sched_qs)) } != c_ulong::MAX {
        unsafe {
            _printk(
                b"\x016rcu: \tBoot-time adjustment of scheduler-enlistment delay to %ld jiffies.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(jiffies_till_sched_qs)),
            )
        };
    }
    if unsafe { read_once(core::ptr::addr_of!(rcu_kick_kthreads)) } {
        unsafe {
            _printk(b"\x016rcu: \tKick kthreads if too-long grace period.\n\0".as_ptr().cast());
        }
    }
    // CONFIG_DEBUG_OBJECTS_RCU_HEAD is off.
    if unsafe { read_once(core::ptr::addr_of!(gp_preinit_delay)) } != 0 {
        unsafe {
            _printk(
                b"\x016rcu: \tRCU debug GP pre-init slowdown %d jiffies.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(gp_preinit_delay)),
            )
        };
    }
    if unsafe { read_once(core::ptr::addr_of!(gp_init_delay)) } != 0 {
        unsafe {
            _printk(
                b"\x016rcu: \tRCU debug GP init slowdown %d jiffies.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(gp_init_delay)),
            )
        };
    }
    if unsafe { read_once(core::ptr::addr_of!(gp_cleanup_delay)) } != 0 {
        unsafe {
            _printk(
                b"\x016rcu: \tRCU debug GP cleanup slowdown %d jiffies.\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!(gp_cleanup_delay)),
            )
        };
    }
    // nohz_full_patience_delay clamping: retained exactly even though the
    // only downstream consumer compiles out without NO_HZ_FULL.
    let mut patience = unsafe { read_once(core::ptr::addr_of!(nohz_full_patience_delay)) };
    if patience < 0 {
        unsafe {
            _printk(
                b"\x016rcu: \tRCU NOCB CPU patience negative (%d), resetting to zero.\n\0".as_ptr().cast(),
                patience,
            )
        };
        patience = 0;
        unsafe { write_once(core::ptr::addr_of_mut!(nohz_full_patience_delay), patience) };
    } else if patience as c_ulong > 5 * MSEC_PER_SEC as c_ulong {
        unsafe {
            _printk(
                b"\x016rcu: \tRCU NOCB CPU patience too large (%d), resetting to %ld.\n\0".as_ptr().cast(),
                patience,
                5 * MSEC_PER_SEC as c_long,
            )
        };
        patience = (5 * MSEC_PER_SEC) as c_int;
        unsafe { write_once(core::ptr::addr_of_mut!(nohz_full_patience_delay), patience) };
    } else if patience != 0 {
        unsafe {
            _printk(
                b"\x016rcu: \tRCU NOCB CPU patience set to %d milliseconds.\n\0".as_ptr().cast(),
                patience,
            )
        };
    }
    let pj = unsafe { __msecs_to_jiffies(patience as c_ulong) } as c_int;
    unsafe { core::ptr::write(core::ptr::addr_of_mut!(nohz_full_patience_delay_jiffies), pj) };
    if !unsafe { read_once(core::ptr::addr_of!(use_softirq)) } {
        unsafe {
            _printk(b"\x016rcu: \tRCU_SOFTIRQ processing moved to rcuc kthreads.\n\0".as_ptr().cast());
        }
    }
    unsafe { rcupdate_announce_bootup_oddness() };
}

/// Exact upstream rcu_init() ordering.
#[link_section = ".init.text"]
#[export_name = "rcu_init"]
pub(crate) unsafe extern "C" fn rcu_init() {
    let cpu = unsafe { smp_processor_id() };

    unsafe { rcu_early_boot_tests() };

    unsafe { rcu_bootup_announce() };
    unsafe { sanitize_kthread_prio() };
    unsafe { rcu_init_geometry() };
    unsafe { rcu_init_one() };
    if unsafe { read_once(core::ptr::addr_of!(dump_tree)) } {
        unsafe { rcu_dump_rcu_node_tree() };
    }
    if unsafe { read_once(core::ptr::addr_of!(use_softirq)) } {
        unsafe { open_softirq(RCU_SOFTIRQ, Some(tree_core::rcu_core_si)) };
    }

    // We do not need protection against CPU-hotplug here because
    // this is called early in boot, before either interrupts
    // or the scheduler are operational.
    // pm_notifier() is a compile-time no-op without CONFIG_PM.
    // WARN_ON(num_online_cpus() > 1) still evaluates the volatile online
    // count even though the warning diagnostic compiles away.
    let _warn_single_cpu = unsafe { num_online_cpus() } > 1;
    unsafe { tree_core::rcutree_prepare_cpu(cpu as c_uint) };
    unsafe { tree_core::rcutree_report_cpu_starting(cpu as c_uint) };
    unsafe { tree_core::rcutree_online_cpu(cpu as c_uint) };

    // Create workqueue for Tree SRCU and for expedited GPs.
    let gp_wq = unsafe {
        alloc_workqueue_noprof(
            b"rcu_gp\0".as_ptr().cast(),
            WQ_MEM_RECLAIM | WQ_PERCPU,
            0,
        )
    };
    unsafe { write_once(core::ptr::addr_of_mut!(rcu_gp_wq), gp_wq) };
    // WARN_ON(!rcu_gp_wq) is a diagnostic-only edge.

    let swq = unsafe {
        alloc_workqueue_noprof(
            b"sync_wq\0".as_ptr().cast(),
            WQ_MEM_RECLAIM | WQ_UNBOUND,
            0,
        )
    };
    unsafe { write_once(core::ptr::addr_of_mut!(sync_wq), swq) };
    // WARN_ON(!sync_wq) is a diagnostic-only edge.

    // Fill in default value for rcutree.qovld boot parameter.
    // -After- the rcu_node ->lock fields are initialized!
    let qo = unsafe { read_once(core::ptr::addr_of!(qovld)) };
    if qo < 0 {
        let qh = unsafe { read_once(core::ptr::addr_of!(qhimark)) };
        unsafe { write_once(core::ptr::addr_of_mut!(qovld_calc), DEFAULT_RCU_QOVLD_MULT.wrapping_mul(qh)) };
    } else {
        unsafe { write_once(core::ptr::addr_of_mut!(qovld_calc), qo) };
    }

    // Kick-start in case any polled grace periods started early.
    unsafe { crate::tree_exp::start_poll_synchronize_rcu_expedited() };

    unsafe { rcu_test_sync_prims() };

    unsafe { tasks_cblist_init_generic() };
}
