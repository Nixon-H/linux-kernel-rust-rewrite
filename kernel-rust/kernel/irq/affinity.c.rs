//! Exact transcription of `kernel/irq/affinity.c` — irq affinity mask
//! construction for multiqueue spreading — for x86-64 Linux 7.3.7.
//!
//! Composition notes (config-verified):
//! - kzalloc_objs(*masks, nvecs) expands through __alloc_objs(kzalloc, ...)
//!   to a zeroed array allocation of nvecs * sizeof(struct irq_affinity_desc)
//!   — composition uses the __kmalloc_noprof primitive with __GFP_ZERO exactly
//!   as upstream kzalloc resolves (argv_split precedent), with the upstream
//!   default GFP (GFP_KERNEL) since no variadic gfp is supplied.
//! - WARN_ON_ONCE composition through the dedicated single-site shim
//!   (documented in rust/helpers/bug.c — the shim-local static IS the exact
//!   per-expansion-site state since upstream has exactly this one site).
//! - group_cpus_evenly and irq_default_affinity link against still-C objects
//!   (lib/group_cpus.c, kernel/irq/irqdesc.c respectively).
//! - cpumask_copy/weight compose through helper shims exactly as the upstream
//!   header inlines do.
//! - irq_affinity_desc.is_managed is a 1-bit bitfield — writes use the
//!   bindgen set_is_managed accessor, byte-layout exact.

use kernel::bindings;

use core::ffi::{c_uint, c_void};

unsafe extern "C" {
    fn group_cpus_evenly(
        numgrps: c_uint,
        nummasks: *mut c_uint,
    ) -> *mut bindings::cpumask;
    static irq_default_affinity: [bindings::cpumask; 1];
    fn __sw_hweight64(w: u64) -> u64;
}

/// default_calc_sets — exact transcription.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn default_calc_sets(affd: *mut bindings::irq_affinity, affvecs: c_uint) {
    unsafe {
        (*affd).nr_sets = 1;
        (*affd).set_size[0] = affvecs;
    }
}

/// irq_create_affinity_masks — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_create_affinity_masks(
    nvecs: c_uint,
    affd: *mut bindings::irq_affinity,
) -> *mut bindings::irq_affinity_desc {
    unsafe {
        let affvecs: c_uint;
        let mut curvec: c_uint;
        let mut usedvecs: c_uint;
        let mut i: c_uint;
        // Determine the number of vectors which need interrupt affinities
        // assigned. If the pre/post request exhausts the available vectors
        // then nothing to do here except for invoking the calc_sets()
        // callback so the device driver can adjust to the situation.
        if nvecs > (*affd).pre_vectors + (*affd).post_vectors {
            affvecs = nvecs - (*affd).pre_vectors - (*affd).post_vectors;
        } else {
            affvecs = 0;
        }

        // Simple invocations do not provide a calc_sets() callback. Install
        // the generic one.
        if (*affd).calc_sets.is_none() {
            (*affd).calc_sets = Some(default_calc_sets);
        }
        // Recalculate the sets
        if let Some(calc) = (*affd).calc_sets {
            calc(affd, affvecs);
        }
        if bindings::warn_on_once_affinity_nr_sets(
            (*affd).nr_sets > bindings::IRQ_AFFINITY_MAX_SETS,
        ) {
            return core::ptr::null_mut();
        }
        // Nothing to assign?
        if affvecs == 0 {
            return core::ptr::null_mut();
        }

        // kzalloc_objs(*masks, nvecs) — exact expansion chain (stage-3 review
        // correction): __alloc_objs uses size_mul SATURATING multiplication
        // (overflow yields SIZE_MAX, which kmalloc then fails), kzalloc adds
        // __GFP_ZERO through _kzalloc_noprof, default_gfp() with no variadic
        // args is GFP_KERNEL, alloc_hooks is pass-through with
        // CONFIG_MEM_ALLOC_PROFILING unset (config-verified).
        let size = match core::mem::size_of::<bindings::irq_affinity_desc>()
            .checked_mul(nvecs as usize)
        {
            Some(b) => b,
            None => usize::MAX, // size_mul saturation semantics exact
        };
        let masks = bindings::__kmalloc_noprof(
            size,
            bindings::GFP_KERNEL | bindings::__GFP_ZERO,
        ) as *mut bindings::irq_affinity_desc;
        if masks.is_null() {
            return core::ptr::null_mut();
        }

        // Fill out vectors at the beginning that don't need affinity
        curvec = 0;
        while curvec < (*affd).pre_vectors {
            bindings::cpumask_copy(
                core::ptr::addr_of_mut!((*masks.add(curvec as usize)).mask),
                irq_default_affinity.as_ptr() as *mut bindings::cpumask,
            );
            curvec += 1;
        }

        // Spread on present CPUs starting from affd->pre_vectors. If we
        // have multiple sets, build each sets affinity mask separately.
        i = 0;
        usedvecs = 0;
        while i < (*affd).nr_sets {
            let mut nr_masks: c_uint = 0;
            let this_vecs = (*affd).set_size[i as usize];
            let result = group_cpus_evenly(this_vecs, core::ptr::addr_of_mut!(nr_masks));
            if result.is_null() {
                bindings::kfree(masks as *const c_void);
                return core::ptr::null_mut();
            }
            let mut j: c_uint = 0;
            while j < nr_masks {
                bindings::cpumask_copy(
                    core::ptr::addr_of_mut!((*masks.add((curvec + j) as usize)).mask),
                    result.add(j as usize) as *mut bindings::cpumask,
                );
                j += 1;
            }
            bindings::kfree(result as *const c_void);
            curvec += nr_masks;
            usedvecs += nr_masks;
            i += 1;
        }

        // Fill out vectors at the end that don't need affinity
        if usedvecs >= affvecs {
            curvec = (*affd).pre_vectors + affvecs;
        } else {
            curvec = (*affd).pre_vectors + usedvecs;
        }
        while curvec < nvecs {
            bindings::cpumask_copy(
                core::ptr::addr_of_mut!((*masks.add(curvec as usize)).mask),
                irq_default_affinity.as_ptr() as *mut bindings::cpumask,
            );
            curvec += 1;
        }

        // Mark the managed interrupts
        i = (*affd).pre_vectors;
        while i < nvecs - (*affd).post_vectors {
            (*masks.add(i as usize)).set_is_managed(1);
            i += 1;
        }
        masks
    }
}

/// irq_calc_affinity_vectors — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_calc_affinity_vectors(
    minvec: c_uint,
    maxvec: c_uint,
    affd: *const bindings::irq_affinity,
) -> c_uint {
    unsafe {
        let resv = (*affd).pre_vectors + (*affd).post_vectors;
        let set_vecs: c_uint;
        if resv > minvec {
            return 0;
        }
        if (*affd).calc_sets.is_some() {
            set_vecs = maxvec - resv;
        } else {
            // exact inline composition: cpu_possible_mask is a single u64 in
            // this config (small NR_CPUS); cpumask_weight→bitmap_weight inlines
            // to __sw_hweight64 of the mask word — oracle-verified call.
            let mask_word = core::ptr::read(
                core::ptr::addr_of!(bindings::__cpu_possible_mask) as *const u64
            );
            set_vecs = unsafe { __sw_hweight64(mask_word) } as c_uint;
        }
        resv + core::cmp::min(set_vecs, maxvec - resv)
    }
}
