// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/isolation.c`
//! as textually included by `kernel/sched/build_utility.c`.
//!
//! Housekeeping management — the targets for routine kernel code that can
//! run on any CPU: unbound workqueues, timers, kthreads, offloadable work.
//!
//! Validated active-config composition:
//! - LOCKDEP unset — housekeeping_dereference_check() is the constant-true
//!   composition; rcu_dereference_all_check reduces to the plain volatile
//!   pointer load.
//! - CONFIG_NO_HZ_FULL unset — the nohz housekeeping flag is never
//!   installable (housekeeping_setup warns and returns zero), and
//!   tick_nohz_full_setup() plus sched_tick_offload_init() are empty inlines.
//! - NUMA unset — sched_numa_find_closest() is the constant nr_cpu_ids
//!   inline, so the closest-CPU fast path in housekeeping_any_cpu() can
//!   never succeed and control always falls to cpumask_any_and_distribute().
//! - CPUMASK_OFFSTICK unset with NR_CPUS=2 — cpumask_var_t is embedded
//!   single-word storage; cpumask_size() is the constant 8.
//! - PCI/MEMCG/TMIGR stubs: pci_probe_flush_workqueue(),
//!   mem_cgroup_flush_workqueue() and tmigr_isolated_exclude_cpumask() have
//!   no machine-code footprint in the oracle undefined interface — the first
//!   two compile away entirely, tmigr's exclusion helper likewise; only
//!   workqueue_unbound_housekeeping_update, kthreads_update_housekeeping and
//!   vmstat_flush_workqueue carry real extern calls.
//! - CONFIG_BUG unset — WARN_ON_ONCE() sites have no machine-code footprint
//!   (the oracle undefined interface has no system_state import, proving the
//!   warning-path conditions compile away entirely); the surrounding control
//!   flow is preserved exactly.
//!
//! Memory-ordering preservation:
//! - housekeeping.flags reads are the exact volatile (READ_ONCE) single-copy
//!   loads; the flags update in housekeeping_update() is the WRITE_ONCE
//!   volatile store.
//! - The cpumask pointer publication is the exact rcu_assign_pointer
//!   release-store followed by synchronize_rcu() before any old-copy free.
//! - housekeeping_cpumask_dereference is the volatile read with the
//!   compile-time-true lockdep check folded exactly.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

use super::build_utility_abi as abi;

unsafe extern "C" {
    fn cpumask_any_and_distribute(
        src1p: *const bindings::cpumask,
        src2p: *const bindings::cpumask,
    ) -> c_uint;
    fn set_cpus_allowed_ptr(task: *mut bindings::task_struct, mask: *const bindings::cpumask) -> c_int;
    fn workqueue_unbound_housekeeping_update(cpumask: *const bindings::cpumask) -> c_int;
    fn kthreads_update_housekeeping() -> c_int;
    fn vmstat_flush_workqueue();
    fn synchronize_rcu();
    fn memblock_free(base: *mut c_void, size: usize);
    fn __memblock_alloc_or_panic(size: usize, align: usize) -> *mut c_void;
    fn kfree(ptr: *const c_void);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn bitmap_parselist(buf: *const u8, maskp: *mut c_ulong, nmaskbits: c_int) -> c_int;
    fn strncmp(s1: *const u8, s2: *const u8, n: usize) -> c_int;
    fn _find_first_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong;
    fn _find_next_bit(addr: *const c_ulong, size: c_ulong, offset: c_ulong) -> c_ulong;
    static _ctype: [u8; 256];
    static __cpu_possible_mask: bindings::cpumask;
    static __cpu_present_mask: bindings::cpumask;
    static __cpu_online_mask: bindings::cpumask;
    static setup_max_cpus: c_uint;
    fn _printk(fmt: *const u8, ...) -> c_int;
}

const HK_TYPE_DOMAIN_BOOT: usize = 0;
const HK_TYPE_DOMAIN: usize = 1;
const HK_TYPE_MANAGED_IRQ: usize = 2;
const HK_TYPE_KERNEL_NOISE: usize = 3;
const HK_TYPE_MAX: usize = 4;

const HK_FLAG_DOMAIN_BOOT: c_ulong = 1 << HK_TYPE_DOMAIN_BOOT;
const HK_FLAG_DOMAIN: c_ulong = 1 << HK_TYPE_DOMAIN;
const HK_FLAG_MANAGED_IRQ: c_ulong = 1 << HK_TYPE_MANAGED_IRQ;
const HK_FLAG_KERNEL_NOISE: c_ulong = 1 << HK_TYPE_KERNEL_NOISE;

const GFP_KERNEL: c_uint = 3264;
const SMP_CACHE_BYTES: usize = 64;
const NR_CPUMASK_BITS: c_uint = 2;

/// kmalloc wrapper — the small-size composition of this configuration.
///
/// # Safety
///
/// Upstream GFP contract.
#[inline(always)]
unsafe fn kmalloc(size: usize, flags: c_uint) -> *mut c_void {
    // SAFETY: upstream contract.
    unsafe { __kmalloc_noprof(size, flags) }
}

/// Upstream `cpumask_size()` — bitmap_size(2) constant, 8 bytes.
#[inline(always)]
const fn cpumask_size() -> usize {
    8
}

/// `struct housekeeping` — file-local mirror: cpumasks[4] + flags.
#[repr(C)]
struct Housekeeping {
    cpumasks: [*mut bindings::cpumask; HK_TYPE_MAX],
    flags: c_ulong,
}

unsafe impl Sync for Housekeeping {}

#[export_name = "housekeeping"]
static mut HOUSEKEEPING: Housekeeping = Housekeeping {
    cpumasks: [core::ptr::null_mut(); HK_TYPE_MAX],
    flags: 0,
};

/// Upstream `DEFINE_STATIC_KEY_FALSE(housekeeping_overridden)` — the
/// exported GPL data object, zero-enabled-count composition.
#[repr(C)]
struct StaticKeyFalseMirror {
    enabled: core::sync::atomic::AtomicI32,
}

unsafe impl Sync for StaticKeyFalseMirror {}

#[export_name = "housekeeping_overridden"]
static HOUSEKEEPING_OVERRIDDEN: StaticKeyFalseMirror = StaticKeyFalseMirror {
    enabled: core::sync::atomic::AtomicI32::new(0),
};

/// Upstream `static_branch_unlikely(&housekeeping_overridden)` — the
/// JUMP_LABEL-unset enabled-count test.
#[inline(always)]
fn housekeeping_overridden_test() -> bool {
    HOUSEKEEPING_OVERRIDDEN
        .enabled
        .load(core::sync::atomic::Ordering::Relaxed)
        > 0
}

/// Upstream `static_branch_enable` — atomic increment of the enabled count.
fn housekeeping_overridden_enable() {
    HOUSEKEEPING_OVERRIDDEN
        .enabled
        .fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

/// Upstream `memblock_freelist` — the boot-time deferred-free llist head.
#[export_name = "memblock_freelist"]
static mut MEMBLOCK_FREELIST: *mut c_void = core::ptr::null_mut();

/// cpu_possible_mask / cpu_present_mask / cpu_online_mask words.
#[inline(always)]
fn cpu_possible_word() -> c_ulong {
    // SAFETY: valid kernel-lifetime mask storage.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(__cpu_possible_mask).cast::<c_ulong>()) }
}

#[inline(always)]
fn cpu_present_word() -> c_ulong {
    // SAFETY: valid kernel-lifetime mask storage.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(__cpu_present_mask).cast::<c_ulong>()) }
}

#[inline(always)]
fn cpu_online_word() -> c_ulong {
    // SAFETY: valid kernel-lifetime mask storage.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(__cpu_online_mask).cast::<c_ulong>()) }
}

/// smp_processor_id() — the abi %gs:cpu_number composition.
#[inline(always)]
fn smp_processor_id() -> c_int {
    abi::smp_processor_id()
}

/// Upstream `housekeeping_enabled`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "housekeeping_enabled"]
pub(crate) unsafe extern "C" fn housekeeping_enabled_impl(r#type: c_int) -> bool {
    // SAFETY: valid kernel-lifetime static storage; READ_ONCE volatile load.
    unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags)) & ((1 as c_ulong) << r#type) != 0
    }
}

/// Upstream `housekeeping_cpumask_dereference` — LOCKDEP-unset constant-true
/// check composition: the plain volatile pointer load.
///
/// # Safety
///
/// Upstream RCU read-side contract.
#[inline(always)]
unsafe fn housekeeping_cpumask_dereference(r#type: usize) -> *mut bindings::cpumask {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.cpumasks[r#type])) }
}

/// Upstream `housekeeping_cpumask`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "housekeeping_cpumask"]
pub(crate) unsafe extern "C" fn housekeeping_cpumask_impl(
    r#type: c_int,
) -> *const bindings::cpumask {
    // SAFETY: upstream contract.
    unsafe {
        let mut mask: *const bindings::cpumask = core::ptr::null();

        if housekeeping_overridden_test() {
            if core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags))
                & ((1 as c_ulong) << r#type)
                != 0
            {
                mask = housekeeping_cpumask_dereference(r#type as usize);
            }
        }
        if mask.is_null() {
            mask = core::ptr::addr_of!(__cpu_possible_mask);
        }
        mask
    }
}

/// cpumask word read helper.
///
/// # Safety
///
/// Valid mask storage.
#[inline(always)]
unsafe fn mask_word(mask: *const bindings::cpumask) -> c_ulong {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile(mask.cast::<c_ulong>()) }
}

/// cpumask_test_cpu — single-word bit test.
///
/// # Safety
///
/// Valid mask storage.
#[inline(always)]
unsafe fn cpumask_test_cpu(cpu: c_int, mask: *const bindings::cpumask) -> bool {
    // SAFETY: caller contract.
    unsafe { (mask_word(mask) >> cpu) & 1 != 0 }
}

/// Upstream `housekeeping_any_cpu` — see module header for the NUMA-unset
/// folding.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "housekeeping_any_cpu"]
pub(crate) unsafe extern "C" fn housekeeping_any_cpu_impl(r#type: c_int) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        if housekeeping_overridden_test() {
            if core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags))
                & ((1 as c_ulong) << r#type)
                != 0
            {
                // sched_numa_find_closest() is the constant nr_cpu_ids inline
                // with NUMA unset — the closest-CPU test can never succeed,
                // exactly upstream's dead composition.
                let nr_cpu_ids = abi::nr_cpu_ids_read() as c_uint;
                let cpu = cpumask_any_and_distribute(
                    housekeeping_cpumask_impl(r#type),
                    core::ptr::addr_of!(__cpu_online_mask),
                );
                if cpu < nr_cpu_ids {
                    return cpu as c_int;
                }
                // WARN_ON_ONCE — CONFIG_BUG-unset no-footprint composition.
            }
        }
        smp_processor_id()
    }
}

/// Upstream `housekeeping_affine`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "housekeeping_affine"]
pub(crate) unsafe extern "C" fn housekeeping_affine_impl(
    t: *mut bindings::task_struct,
    r#type: c_int,
) {
    // SAFETY: upstream contract.
    unsafe {
        if housekeeping_overridden_test()
            && core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags))
                & ((1 as c_ulong) << r#type)
                != 0
        {
            set_cpus_allowed_ptr(t, housekeeping_cpumask_impl(r#type));
        }
    }
}

/// Upstream `housekeeping_test_cpu`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "housekeeping_test_cpu"]
pub(crate) unsafe extern "C" fn housekeeping_test_cpu_impl(cpu: c_int, r#type: c_int) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        if housekeeping_overridden_test()
            && core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags))
                & ((1 as c_ulong) << r#type)
                != 0
        {
            return cpumask_test_cpu(cpu, housekeeping_cpumask_impl(r#type));
        }
        true
    }
}

/// cpumask_andnot — single-word composition.
///
/// # Safety
///
/// Valid mask storage.
#[inline(always)]
unsafe fn cpumask_andnot(
    dst: *mut bindings::cpumask,
    src1: *const bindings::cpumask,
    src2: *const bindings::cpumask,
) {
    // SAFETY: caller contract.
    unsafe {
        core::ptr::write_volatile(
            dst.cast::<c_ulong>(),
            mask_word(src1) & !mask_word(src2),
        );
    }
}

/// Upstream `housekeeping_update` — the cpuset hotplug rework entry.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "housekeeping_update"]
pub(crate) unsafe extern "C" fn housekeeping_update_impl(
    isol_mask: *mut bindings::cpumask,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let mut old: *mut bindings::cpumask = core::ptr::null_mut();

        let trial = kmalloc(cpumask_size(), GFP_KERNEL) as *mut bindings::cpumask;
        if trial.is_null() {
            return -(abi::ENOMEM as c_int);
        }

        cpumask_andnot(
            trial,
            housekeeping_cpumask_impl(HK_TYPE_DOMAIN_BOOT as c_int),
            isol_mask,
        );
        // cpumask_intersects(trial, cpu_online_mask)
        if mask_word(trial) & cpu_online_word() == 0 {
            kfree(trial as *const c_void);
            return -(abi::EINVAL as c_int);
        }

        if core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags)) == 0 {
            housekeeping_overridden_enable();
        }

        if core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags)) & HK_FLAG_DOMAIN != 0 {
            old = housekeeping_cpumask_dereference(HK_TYPE_DOMAIN);
        } else {
            // WRITE_ONCE(housekeeping.flags, flags | HK_FLAG_DOMAIN)
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(HOUSEKEEPING.flags),
                core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags)) | HK_FLAG_DOMAIN,
            );
        }
        // rcu_assign_pointer — smp_store_release publication.
        abi::smp_store_release_word(
            core::ptr::addr_of_mut!(HOUSEKEEPING.cpumasks[HK_TYPE_DOMAIN]).cast::<c_ulong>(),
            trial as c_ulong,
        );

        synchronize_rcu();

        // pci_probe_flush_workqueue / mem_cgroup_flush_workqueue compile
        // away entirely in this configuration (no machine-code footprint in
        // the oracle undefined interface).
        vmstat_flush_workqueue();

        let _err = workqueue_unbound_housekeeping_update(housekeeping_cpumask_impl(
            HK_TYPE_DOMAIN as c_int,
        ) as *mut bindings::cpumask);
        // WARN_ON_ONCE(err < 0) — CONFIG_BUG-unset no-footprint composition.

        // tmigr_isolated_exclude_cpumask — no footprint in this config.

        let _err = kthreads_update_housekeeping();

        kfree(old as *const c_void);

        0
    }
}

/// for_each_set_bit over HK_TYPE_MAX — single-word bit iteration.
#[inline(always)]
fn for_each_hk_type(flags: c_ulong) -> impl Iterator<Item = usize> {
    (0..HK_TYPE_MAX).filter(move |&i| (flags >> i) & 1 != 0)
}

/// Upstream `housekeeping_init` — the __init boot-time reallocation.
///
/// # Safety
///
/// Initcall context.
#[link_section = ".init.text"]
#[export_name = "housekeeping_init"]
pub(crate) unsafe extern "C" fn housekeeping_init_impl() {
    // SAFETY: upstream init contract.
    unsafe {
        let flags = core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags));
        if flags == 0 {
            return;
        }

        housekeeping_overridden_enable();

        // HK_FLAG_KERNEL_NOISE implies sched_tick_offload_init() — the empty
        // inline in this !NO_HZ_FULL configuration.

        // Realloc with a proper allocator so that any cpumask update can
        // indifferently free the old version with kfree().
        for r#type in for_each_hk_type(flags) {
            let nmask = kmalloc(cpumask_size(), GFP_KERNEL) as *mut bindings::cpumask;

            // WARN_ON_ONCE(!nmask) — CONFIG_BUG-unset no-footprint; the
            // upstream early return is preserved for the null case.
            if nmask.is_null() {
                return;
            }

            let omask = housekeeping_cpumask_dereference(r#type);

            // WARN_ON_ONCE(cpumask_empty(omask)) — no footprint.
            core::ptr::write_volatile(nmask.cast::<c_ulong>(), mask_word(omask));
            // RCU_INIT_POINTER — plain store.
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(HOUSEKEEPING.cpumasks[r#type]),
                nmask,
            );
            // __llist_add(omask, &memblock_freelist) — single-CPU boot-time
            // composition: link the old mask onto the deferred-free list.
            let node = omask as *mut c_void;
            core::ptr::write_volatile(
                node.cast::<*mut c_void>(),
                core::ptr::read_volatile(core::ptr::addr_of!(MEMBLOCK_FREELIST)),
            );
            core::ptr::write_volatile(core::ptr::addr_of_mut!(MEMBLOCK_FREELIST), node);
        }
    }
}

/// Upstream `housekeeping_late_init` — pure_initcall.
///
/// # Safety
///
/// Initcall context.
#[link_section = ".init.text"]
#[export_name = "housekeeping_late_init"]
unsafe extern "C" fn housekeeping_late_init_impl() -> c_int {
    // SAFETY: upstream init contract.
    unsafe {
        // Free allocated memblock memory, if any — __llist_del_all then the
        // safe-walk free loop.
        let mut node = core::ptr::read_volatile(core::ptr::addr_of!(MEMBLOCK_FREELIST));
        core::ptr::write_volatile(core::ptr::addr_of_mut!(MEMBLOCK_FREELIST), core::ptr::null_mut());
        while !node.is_null() {
            let next = core::ptr::read_volatile(node.cast::<*mut c_void>());
            memblock_free(node, cpumask_size());
            node = next;
        }
        0
    }
}

/// Upstream `housekeeping_setup_type`.
///
/// # Safety
///
/// Upstream __setup context.
#[link_section = ".init.text"]
unsafe fn housekeeping_setup_type(r#type: usize, staging: c_ulong) {
    // SAFETY: upstream bootmem contract.
    unsafe {
        let mask = __memblock_alloc_or_panic(cpumask_size(), SMP_CACHE_BYTES)
            as *mut bindings::cpumask;
        core::ptr::write_volatile(mask.cast::<c_ulong>(), staging);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(HOUSEKEEPING.cpumasks[r#type]),
            mask,
        );
    }
}

/// cpulist_parse composition — bitmap_parselist over the single word.
///
/// # Safety
///
/// Valid NUL-terminated string.
unsafe fn cpulist_parse(str_: *const u8, mask: *mut c_ulong) -> c_int {
    // SAFETY: upstream contract; non-empty-list variant of cpulist_parse.
    unsafe { bitmap_parselist(str_, mask, NR_CPUMASK_BITS as c_int) }
}

/// isalpha via the exported ctype table.
///
/// # Safety
///
/// None — pure lookup.
unsafe fn isalpha(c: u8) -> bool {
    // SAFETY: valid kernel-lifetime ctype storage.
    unsafe { *_ctype.as_ptr().add(c as usize) & 0x03 != 0 } // _U|_L
}

/// Upstream `housekeeping_setup` — the shared __setup body.
///
/// cpumask_var_t embedded composition: non_housekeeping_mask and
/// housekeeping_staging are single-word stack storage; the bootmem
/// alloc/free var macros are no-ops in the CPUMASK_OFFSTICK-unset
/// configuration.
///
/// # Safety
///
/// Upstream __setup ABI.
#[link_section = ".init.text"]
unsafe fn housekeeping_setup(str_: *mut u8, flags: c_ulong) -> c_int {
    // SAFETY: upstream setup context.
    unsafe {
        if (flags & HK_FLAG_KERNEL_NOISE) != 0
            && (core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags))
                & HK_FLAG_KERNEL_NOISE)
                == 0
        {
            // !IS_ENABLED(CONFIG_NO_HZ_FULL) — constant true: warn, reject.
            _printk(
                b"Housekeeping: nohz unsupported. Build with CONFIG_NO_HZ_FULL\n\0".as_ptr(),
            );
            return 0;
        }

        let mut non_housekeeping_mask: c_ulong = 0;
        if cpulist_parse(str_, core::ptr::addr_of_mut!(non_housekeeping_mask)) < 0 {
            _printk(
                b"Housekeeping: nohz_full= or isolcpus= incorrect CPU range\n\0".as_ptr(),
            );
            return 0;
        }

        // housekeeping_staging = possible & !non_housekeeping
        let mut staging = cpu_possible_word() & !non_housekeeping_mask;

        // first_cpu = cpumask_first_and(cpu_present_mask, staging)
        let present_and = cpu_present_word() & staging;
        let mut first_cpu = if present_and != 0 {
            present_and.trailing_zeros() as c_uint
        } else {
            NR_CPUMASK_BITS
        };

        let setup_max = core::ptr::read_volatile(core::ptr::addr_of!(setup_max_cpus));
        if first_cpu >= abi::nr_cpu_ids_read() as c_uint || first_cpu >= setup_max {
            let boot = smp_processor_id();
            staging |= (1 as c_ulong) << boot;
            non_housekeeping_mask &= !((1 as c_ulong) << boot);
            if core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags)) == 0 {
                _printk(
                    b"Housekeeping: must include one present CPU, using boot CPU:%d\n\0".as_ptr(),
                    boot,
                );
            }
        }

        if non_housekeeping_mask == 0 {
            return 0;
        }

        let cur_flags = core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags));
        if cur_flags == 0 {
            // First setup call ("nohz_full=" or "isolcpus=").
            for r#type in for_each_hk_type(flags) {
                housekeeping_setup_type(r#type, staging);
            }
        } else {
            // Second setup call — cross-validation.
            let iter_flags = flags & cur_flags;
            let mut mismatch = false;
            for r#type in for_each_hk_type(iter_flags) {
                let hk = housekeeping_cpumask_impl(r#type as c_int);
                if mask_word(hk) != staging {
                    mismatch = true;
                    break;
                }
            }
            if mismatch {
                _printk(b"Housekeeping: nohz_full= must match isolcpus=\n\0".as_ptr());
                return 0;
            }

            // nohz_full / isolcpus=domain combination check.
            let mut iter = cur_flags & (HK_FLAG_KERNEL_NOISE | HK_FLAG_DOMAIN);
            let first_type = if iter != 0 {
                iter.trailing_zeros() as usize
            } else {
                HK_TYPE_MAX
            };
            iter = flags & (HK_FLAG_KERNEL_NOISE | HK_FLAG_DOMAIN);
            first_cpu = if first_type == HK_TYPE_MAX || iter == 0 {
                0
            } else {
                // cpumask_first_and_and(present, staging, hk)
                let combined = cpu_present_word()
                    & staging
                    & mask_word(housekeeping_cpumask_impl(first_type as c_int));
                if combined != 0 {
                    combined.trailing_zeros() as c_uint
                } else {
                    NR_CPUMASK_BITS
                }
            };
            let limit = if (abi::nr_cpu_ids_read() as c_uint) < setup_max {
                abi::nr_cpu_ids_read() as c_uint
            } else {
                setup_max
            };
            if first_cpu >= limit {
                _printk(
                    b"Housekeeping: must include one present CPU neither in nohz_full= nor in isolcpus=domain, ignoring setting %s\n\0"
                        .as_ptr(),
                    str_,
                );
                return 0;
            }

            let iter_flags2 = flags & !cur_flags;
            for r#type in for_each_hk_type(iter_flags2) {
                housekeeping_setup_type(r#type, staging);
            }
        }

        // tick_nohz_full_setup — empty inline in this configuration.

        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(HOUSEKEEPING.flags),
            core::ptr::read_volatile(core::ptr::addr_of!(HOUSEKEEPING.flags)) | flags,
        );
        1
    }
}

/// Upstream `housekeeping_nohz_full_setup` — __setup("nohz_full=").
///
/// # Safety
///
/// Upstream __setup ABI.
#[link_section = ".init.text"]
#[export_name = "housekeeping_nohz_full_setup"]
unsafe extern "C" fn housekeeping_nohz_full_setup_impl(str_: *mut core::ffi::c_char) -> c_int {
    // SAFETY: upstream setup context.
    unsafe { housekeeping_setup(str_ as *mut u8, HK_FLAG_KERNEL_NOISE) }
}

/// Upstream `housekeeping_isolcpus_setup` — __setup("isolcpus=").
///
/// # Safety
///
/// Upstream __setup ABI.
#[link_section = ".init.text"]
#[export_name = "housekeeping_isolcpus_setup"]
unsafe extern "C" fn housekeeping_isolcpus_setup_impl(str_: *mut core::ffi::c_char) -> c_int {
    // SAFETY: upstream setup context.
    unsafe {
        let mut str_ = str_ as *mut u8;
        let mut flags: c_ulong = 0;
        let mut illegal = false;

        while isalpha(core::ptr::read_volatile(str_)) {
            if strncmp(str_, b"nohz,\0".as_ptr(), 5) == 0 {
                str_ = str_.add(5);
                flags |= HK_FLAG_KERNEL_NOISE;
                continue;
            }

            if strncmp(str_, b"domain,\0".as_ptr(), 7) == 0 {
                str_ = str_.add(7);
                flags |= HK_FLAG_DOMAIN | HK_FLAG_DOMAIN_BOOT;
                continue;
            }

            if strncmp(str_, b"managed_irq,\0".as_ptr(), 12) == 0 {
                str_ = str_.add(12);
                flags |= HK_FLAG_MANAGED_IRQ;
                continue;
            }

            // Skip unknown sub-parameter, validating characters.
            let par = str_;
            let mut len: c_int = 0;
            loop {
                let c = core::ptr::read_volatile(str_);
                if c == 0 || c == b',' {
                    break;
                }
                if !isalpha(c) && c != b'_' {
                    illegal = true;
                }
                str_ = str_.add(1);
                len += 1;
            }

            if illegal {
                _printk(b"isolcpus: Invalid flag %.*s\n\0".as_ptr(), len, par);
                return 0;
            }

            _printk(b"isolcpus: Skipped unknown flag %.*s\n\0".as_ptr(), len, par);
            str_ = str_.add(1);
        }

        // Default behaviour for isolcpus without flags.
        if flags == 0 {
            flags |= HK_FLAG_DOMAIN | HK_FLAG_DOMAIN_BOOT;
        }

        housekeeping_setup(str_, flags)
    }
}

/* ------------------------------------------------------------------------ *
 * Export records, setup records, and the pure_initcall record.
 * ------------------------------------------------------------------------ */

// EXPORT_SYMBOL_GPL records for the housekeeping surface are centralized in
// the crate root's ordered export-section composition (oracle ordering).

// pure_initcall(housekeeping_late_init) — level-0 initcall record.
core::arch::global_asm!(
    ".pushsection .initcall0.init,\"a\",@progbits",
    "__initcall__kmod_build_utility__720_208_housekeeping_late_init0:",
    ".long housekeeping_late_init - .",
    ".popsection",
);

// All four oracle .init.setup records in exact oracle order:
// isolcpus=, nohz_full=, relax_domain_level=, sched_verbose=.  Each entry is
// the 24-byte struct obs_kernel_param { str, setup_func, early }; strings in
// .init.rodata with the oracle's exact layout and offsets.  The sched_verbose
// record carries early=1 (upstream early_param semantics).  The unified
// single-block emission guarantees one merged .init.setup section — mixing
// rust #[link_section] statics with global_asm pushsections creates
// incompatible section variants that corrupt the table stride (the wave-21b
// pre-console boot regression: parameqn GP-faulted on misaligned entries).
core::arch::global_asm!(
    // string records in .init.rodata — exact oracle order/offsets.
    ".pushsection .init.rodata,\"a\",@progbits",
    "__setup_str_housekeeping_isolcpus_setup:",
    ".asciz \"isolcpus=\"",
    "__setup_str_housekeeping_nohz_full_setup:",
    ".asciz \"nohz_full=\"",
    "__setup_str_setup_relax_domain_level:",
    ".asciz \"relax_domain_level=\"",
    "__setup_str_sched_debug_setup:",
    ".asciz \"sched_verbose=\"",
    ".popsection",
    // obs_kernel_param entries in .init.setup — oracle order.
    ".pushsection .init.setup,\"aw\",@progbits",
    ".p2align 3",
    "__setup_housekeeping_isolcpus_setup:",
    ".quad __setup_str_housekeeping_isolcpus_setup",
    ".quad housekeeping_isolcpus_setup",
    ".long 0",
    ".long 0",
    "__setup_housekeeping_nohz_full_setup:",
    ".quad __setup_str_housekeeping_nohz_full_setup",
    ".quad housekeeping_nohz_full_setup",
    ".long 0",
    ".long 0",
    "__setup_setup_relax_domain_level:",
    ".quad __setup_str_setup_relax_domain_level",
    ".quad setup_relax_domain_level",
    ".long 0",
    ".long 0",
    "__setup_sched_debug_setup:",
    ".quad __setup_str_sched_debug_setup",
    ".quad sched_debug_setup",
    ".long 1",
    ".long 0",
    ".popsection",
);
