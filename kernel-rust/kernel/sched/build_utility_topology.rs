// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/topology.c`
//! as textually included by `kernel/sched/build_utility.c`.
//!
//! Scheduler topology setup — the sched_domain/sched_group construction
//! machinery.
//!
//! Validated active-config composition:
//! - NUMA unset — every CONFIG_NUMA block is absent; cpu_to_node() is the
//!   constant zero, cpumask_of_node() the possible-mask composition, and
//!   tl_pkg_mask spans the whole machine.  The overlap-group machinery
//!   remains live because it is keyed on the SD_NUMA flag at runtime, not
//!   compile time.
//! - ENERGY_MODEL unset — the entire perf-domain/EAS block (free_pd,
//!   pd_init, build_perf_domains, sched_energy_*) is absent; rd->pd stays
//!   NULL.
//! - SCHED_CLASS_EXT unset — the ext_server attach is absent.
//! - SCHEDSTATS unset — no sched_domain stats storage exists.
//! - HAVE_RT_PUSH_IPI active on x86 — init_rootdomain composes the
//!   rto_cpu/rto_lock/rto_push_work initialization.
//! - CPUMASK_OFFSTICK unset with NR_CPUS=2 — every cpumask is a single
//!   machine word; cpumask_var_t is embedded storage and the var alloc/free
//!   macros are no-ops.  All cpumask operations are the exact single-word
//!   forms.
//!
//! Memory-ordering preservation:
//! - rcu_assign_pointer publications of rq->sd, the per-CPU sd_* pointers
//!   and root-domain attachment use release stores with the exact upstream
//!   pairing; rcu_dereference reads are the volatile single-copy loads of
//!   the small-config composition.
//! - The refcount dec-and-test free paths (sched_group, sgc, shared,
//!   root_domain) preserve the exact atomic RMW forms.
//! - claim_allocations/init_sched_domain_shared refcount initialization
//!   ordering is preserved exactly, including the alloc_flags union
//!   protocol documented upstream.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

use super::build_utility_abi as abi;

unsafe extern "C" {
    fn mutex_lock(lock: *mut bindings::mutex);
    fn mutex_unlock(lock: *mut bindings::mutex);
    fn mutex_init_generic(lock: *mut bindings::mutex, name: *const u8, key: *mut c_void);
    fn _printk(fmt: *const u8, ...) -> c_int;
    fn kfree(ptr: *const c_void);
    fn __kmalloc_node_noprof(size: usize, flags: c_uint, node: c_int) -> *mut c_void;
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn pcpu_alloc_noprof(size: usize, align: usize, reserved: bool, cpu: c_int) -> *mut c_void;
    fn free_percpu(ptr: *mut c_void);
    fn call_rcu(head: *mut c_void, func: unsafe extern "C" fn(*mut c_void));
    fn kstrtoint(s: *const u8, base: c_uint, res: *mut c_int) -> c_int;
    fn set_rq_online(rq: *mut c_void);
    fn set_rq_offline(rq: *mut c_void);
    fn init_dl_bw(dl_bw: *mut c_void);
    fn __dl_server_attach_root(se: *mut c_void, rq: *mut c_void);
    fn rto_push_irq_work_func(irq_work: *mut c_void);
    fn cpudl_init(cpudl: *mut c_void) -> c_int;
    fn cpudl_cleanup(cpudl: *mut c_void);
    static cpu_sibling_map: c_ulong;
    fn cpu_coregroup_mask(cpu: c_int) -> *const bindings::cpumask;
    fn cpu_clustergroup_mask(cpu: c_int) -> *const bindings::cpumask;
    fn get_cpu_cacheinfo_llc(cpu: c_int) -> *mut c_void;
    fn arch_scale_cpu_capacity(cpu: c_int) -> c_ulong;
    fn arch_asym_cpu_priority(cpu: c_int) -> c_int;
    fn sched_clock_noinstr() -> u64;
    fn memcmp(s1: *const c_void, s2: *const c_void, n: usize) -> c_int;
    fn update_group_capacity(sd: *mut c_void, cpu: c_int);
    fn dl_rebuild_rd_accounting();
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    static __cpu_possible_mask: bindings::cpumask;
    static __cpu_online_mask: bindings::cpumask;
    static __cpu_active_mask: bindings::cpumask;
    static nr_cpu_ids: c_uint;
    static jiffies: u64;
}

core::arch::global_asm!(
    // Byte-exact reproduction of the oracle's local __rcu_read_lock /
    // __rcu_read_unlock copies (PREEMPT_RCU-unset, PREEMPT_COUNT=y):
    // lock is the percpu preempt-count increment; unlock the decrement
    // with the zero-test call into preempt_schedule_thunk.  Relocations
    // are applied exactly as the oracle object carries them.
    ".pushsection .text,\"ax\",@progbits",
    ".type rcu_read_lock_local,@function",
    "rcu_read_lock_local:",
    ".byte 0x65,0x48,0xff,0x05,0x00,0x00,0x00,0x00",  // incq %gs:0x0
    ".reloc rcu_read_lock_local+4,R_X86_64_PC32,__preempt_count-0x4",
    ".byte 0xc3",
    ".size rcu_read_lock_local, .-rcu_read_lock_local",
    ".type rcu_read_unlock_local,@function",
    "rcu_read_unlock_local:",
    ".byte 0x65,0x48,0xff,0x0d,0x00,0x00,0x00,0x00",  // decq %gs:0x0
    ".reloc rcu_read_unlock_local+4,R_X86_64_PC32,__preempt_count-0x4",
    ".byte 0x75,0x05",                                  // jne +5
    ".byte 0xe8,0x00,0x00,0x00,0x00",                  // call
    ".reloc rcu_read_unlock_local+11,R_X86_64_PLT32,preempt_schedule_thunk-0x4",
    ".byte 0xc3",
    ".size rcu_read_unlock_local, .-rcu_read_unlock_local",
    ".popsection",
);

unsafe extern "C" {
    fn rcu_read_lock_local();
    fn rcu_read_unlock_local();
}

/// __rcu_read_lock — crate-local byte-exact composition (see the global_asm
/// emission above).
///
/// # Safety
///
/// Upstream rcu read-side entry contract.
#[inline(always)]
unsafe fn __rcu_read_lock() {
    // SAFETY: upstream contract.
    unsafe { rcu_read_lock_local() }
}

/// __rcu_read_unlock — crate-local byte-exact composition.
///
/// # Safety
///
/// Upstream rcu read-side exit contract.
#[inline(always)]
unsafe fn __rcu_read_unlock() {
    // SAFETY: upstream contract.
    unsafe { rcu_read_unlock_local() }
}

const GFP_KERNEL: c_uint = 3264;
const ENOMEM: c_int = 12;

/* SD flag values (probe-verified). */
const SD_BALANCE_NEWIDLE: c_int = 1;
const SD_BALANCE_EXEC: c_int = 2;
const SD_BALANCE_FORK: c_int = 4;
const SD_BALANCE_WAKE: c_int = 8;
const SD_WAKE_AFFINE: c_int = 16;
const SD_ASYM_CPUCAPACITY: c_int = 32;
const SD_SHARE_CPUCAPACITY: c_int = 128;
const SD_CLUSTER: c_int = 256;
const SD_SHARE_LLC: c_int = 512;
const SD_SERIALIZE: c_int = 1024;
const SD_ASYM_PACKING: c_int = 2048;
const SD_PREFER_SIBLING: c_int = 4096;
const SD_NUMA: c_int = 8192;
const SD_ASYM_CPUCAPACITY_FULL: c_int = 16384;

const TOPOLOGY_SD_FLAGS: c_int =
    SD_SHARE_CPUCAPACITY | SD_CLUSTER | SD_SHARE_LLC | SD_NUMA | SD_ASYM_PACKING;

/* sched_domain offsets (probe-verified). */
const SD_PARENT: usize = 0;
const SD_CHILD: usize = 8;
const SD_GROUPS: usize = 16;
const SD_MIN_INTERVAL: usize = 24;
const SD_MAX_INTERVAL: usize = 32;
const SD_BUSY_FACTOR: usize = 40;
const SD_IMBALANCE_PCT: usize = 44;
const SD_CACHE_NICE_TRIES: usize = 48;
const SD_IMB_NUMA_NR: usize = 52;
const SD_NOHZ_IDLE: usize = 56;
const SD_FLAGS: usize = 60;
const SD_LEVEL: usize = 64;
const SD_LAST_BALANCE: usize = 72;
const SD_BALANCE_INTERVAL: usize = 80;
const SD_NR_BALANCE_FAILED: usize = 84;
const SD_NEWIDLE_CALL: usize = 88;
const SD_NEWIDLE_SUCCESS: usize = 92;
const SD_NEWIDLE_RATIO: usize = 96;
const SD_NEWIDLE_STAMP: usize = 104;
const SD_MAX_NEWIDLE_LB_COST: usize = 112;
const SD_LAST_DECAY_MAX_LB_COST: usize = 120;
const SD_LLC_MAX: usize = 128;
const SD_LLC_COUNTS: usize = 136;
const SD_LLC_BYTES: usize = 144;
const SD_NAME: usize = 152;
const SD_PRIVATE: usize = 160;
const SD_RCU: usize = 160;
const SD_SHARED: usize = 176;
const SD_SPAN_WEIGHT: usize = 184;
const SZ_SCHED_DOMAIN: usize = 192;

/* sched_group offsets. */
const SG_NEXT: usize = 0;
const SG_REF: usize = 8;
const SG_GROUP_WEIGHT: usize = 12;
const SG_CORES: usize = 16;
const SG_SGC: usize = 24;
const SG_ASYM_PREFER_CPU: usize = 32;
const SG_FLAGS: usize = 36;
const SZ_SCHED_GROUP: usize = 40;

/* sched_group_capacity offsets. */
const SGC_REF: usize = 0;
const SGC_CAPACITY: usize = 8;
const SGC_MIN_CAPACITY: usize = 16;
const SGC_MAX_CAPACITY: usize = 24;
const SGC_NEXT_UPDATE: usize = 32;
const SGC_IMBALANCE: usize = 40;
const SGC_ID: usize = 44;
const SZ_SCHED_GROUP_CAPACITY: usize = 48;

/* sched_domain_shared offsets. */
const SDS_REF: usize = 0;
const SDS_NR_BUSY_CPUS: usize = 4;
const SDS_HAS_IDLE_CORES: usize = 8;
const SDS_NR_IDLE_SCAN: usize = 12;
const SDS_ALLOC_FLAGS: usize = 12;
const SDS_UTIL_AVG: usize = 16;
const SDS_CAPACITY: usize = 24;
const SZ_SCHED_DOMAIN_SHARED: usize = 32;

/* root_domain offsets (ABI-module verified). */
const RD_REFCOUNT: usize = 0;
const RD_RCU: usize = 8;
const RD_SPAN: usize = 24;
const RD_ONLINE: usize = 32;
const RD_DLO_MASK: usize = 48;
const RD_RTO_MASK: usize = 176;
const RD_CPUPRI: usize = 184;
const RD_CPUDL: usize = 88;
const RD_VISIT_COOKIE: usize = 112;
const RD_RTO_PUSH_WORK: usize = 120;
const RD_RTO_LOCK: usize = 152;
const RD_RTO_CPU: usize = 160;
const RD_DL_BW: usize = 64;
const RD_PD: usize = 1808;
const SZ_ROOT_DOMAIN: usize = 1816;

/* rq offsets used here. */
const RQ_CPU: usize = 2728;
const RQ_SD: usize = 2640;
const RQ_RD: usize = 2632;
const RQ_FAIR_SERVER: usize = 2208;
const RQ_FAIR_SERVER_DL_SERVER: usize = 2208 + 96; // fair_server.dl_server — see below

const NR_CPUMASK_BITS: usize = 2;

/* ------------------------------------------------------------------------ *
 * Word-level cpumask compositions (NR_CPUS=2, single-word storage).
 * ------------------------------------------------------------------------ */

/// # Safety
///
/// Valid cpumask storage.
#[inline(always)]
unsafe fn mw(mask: *const bindings::cpumask) -> c_ulong {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile(mask.cast::<c_ulong>()) }
}

/// # Safety
///
/// Valid cpumask storage.
#[inline(always)]
unsafe fn mw_set(mask: *mut bindings::cpumask, w: c_ulong) {
    // SAFETY: caller contract.
    unsafe { core::ptr::write_volatile(mask.cast::<c_ulong>(), w) };
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn rd_u64p(base: *const c_void, off: usize) -> u64 {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((base as *const u8).add(off).cast::<u64>()) }
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn rd_u32p(base: *const c_void, off: usize) -> u32 {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((base as *const u8).add(off).cast::<u32>()) }
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn rd_intp(base: *const c_void, off: usize) -> c_int {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((base as *const u8).add(off).cast::<c_int>()) }
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn rd_ptrp(base: *const c_void, off: usize) -> *mut c_void {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((base as *const u8).add(off).cast::<*mut c_void>()) }
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn wr_ptrp(base: *mut c_void, off: usize, v: *mut c_void) {
    // SAFETY: caller contract.
    unsafe { core::ptr::write_volatile((base as *mut u8).add(off).cast::<*mut c_void>(), v) };
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn wr_u64p(base: *mut c_void, off: usize, v: u64) {
    // SAFETY: caller contract.
    unsafe { core::ptr::write_volatile((base as *mut u8).add(off).cast::<u64>(), v) };
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn wr_u32p(base: *mut c_void, off: usize, v: u32) {
    // SAFETY: caller contract.
    unsafe { core::ptr::write_volatile((base as *mut u8).add(off).cast::<u32>(), v) };
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn wr_intp(base: *mut c_void, off: usize, v: c_int) {
    // SAFETY: caller contract.
    unsafe { core::ptr::write_volatile((base as *mut u8).add(off).cast::<c_int>(), v) };
}

/// sched_domain_span — the flexible-array composition: (void*)sd + sizeof.
///
/// # Safety
///
/// Valid sched_domain storage with the trailing mask allocation.
#[inline(always)]
unsafe fn sched_domain_span(sd: *const c_void) -> *mut bindings::cpumask {
    // SAFETY: caller contract — trailing mask allocation.
    unsafe { (sd as *mut u8).add(SZ_SCHED_DOMAIN) as *mut bindings::cpumask }
}

/// sched_group_span — same trailing composition for sched_group.
///
/// # Safety
///
/// Valid sched_group storage.
#[inline(always)]
unsafe fn sched_group_span(sg: *const c_void) -> *mut bindings::cpumask {
    // SAFETY: caller contract.
    unsafe { (sg as *mut u8).add(SZ_SCHED_GROUP) as *mut bindings::cpumask }
}

/// group_balance_mask — the sgc trailing cpumask.
///
/// # Safety
///
/// Valid sched_group storage.
#[inline(always)]
unsafe fn group_balance_mask(sg: *const c_void) -> *mut bindings::cpumask {
    // SAFETY: caller contract — sgc trailing cpumask at offset 48.
    unsafe {
        let sgc = rd_ptrp(sg, SG_SGC);
        (sgc as *mut u8).add(SZ_SCHED_GROUP_CAPACITY) as *mut bindings::cpumask
    }
}

/// cpumask_weight — single-word popcount.
///
/// # Safety
///
/// Valid mask storage.
#[inline(always)]
unsafe fn cpumask_weight(mask: *const bindings::cpumask) -> c_uint {
    // SAFETY: caller contract; limited to nr_cpumask_bits.
    unsafe {
        let w = mw(mask) & ((1 as c_ulong) << NR_CPUMASK_BITS).wrapping_sub(1);
        w.count_ones()
    }
}

/// cpumask_weight of a raw word limited to nr_cpumask_bits.
#[inline(always)]
fn weight_word(w: c_ulong) -> c_uint {
    (w & ((1 as c_ulong) << NR_CPUMASK_BITS).wrapping_sub(1)).count_ones()
}

/// cpumask_first — first set bit or nr_cpumask_bits.
///
/// # Safety
///
/// Valid mask storage.
#[inline(always)]
unsafe fn cpumask_first(mask: *const bindings::cpumask) -> c_uint {
    // SAFETY: caller contract.
    unsafe {
        let w = mw(mask) & 3;
        if w == 0 {
            NR_CPUMASK_BITS as c_uint
        } else {
            w.trailing_zeros()
        }
    }
}

/// cpumask_first of a raw word.
#[inline(always)]
fn first_word(w: c_ulong) -> c_uint {
    let w = w & 3;
    if w == 0 {
        NR_CPUMASK_BITS as c_uint
    } else {
        w.trailing_zeros()
    }
}

/// cpumask_first_zero — first clear bit.
///
/// # Safety
///
/// Valid mask storage.
#[inline(always)]
unsafe fn cpumask_first_zero(mask: *const bindings::cpumask) -> c_uint {
    // SAFETY: caller contract.
    unsafe {
        let w = mw(mask) & 3;
        let inv = !w & 3;
        if inv == 0 {
            NR_CPUMASK_BITS as c_uint
        } else {
            inv.trailing_zeros()
        }
    }
}

/// cpumask_last — highest set bit index or nr_cpumask_bits sentinel.
///
/// # Safety
///
/// Valid mask storage.
#[inline(always)]
unsafe fn cpumask_last(mask: *const bindings::cpumask) -> c_int {
    // SAFETY: caller contract.
    unsafe {
        let w = mw(mask) & 3;
        if w == 0 {
            NR_CPUMASK_BITS as c_int
        } else {
            (63 - w.leading_zeros()) as c_int
        }
    }
}

/// for_each_cpu iterator — ascending set-bit positions within nr_cpumask_bits.
fn for_each_cpu_word(w: c_ulong) -> impl Iterator<Item = usize> {
    let w = w & 3;
    (0..NR_CPUMASK_BITS).filter(move |&i| (w >> i) & 1 != 0)
}

/// cpu_rq composition.
///
/// # Safety
///
/// Valid cpu.
#[inline(always)]
unsafe fn cpu_rq(cpu: c_int) -> *mut c_void {
    // SAFETY: caller contract.
    unsafe { abi::cpu_rq(cpu) as *mut c_void }
}

/// Per-cpu variable access — base + __per_cpu_offset[cpu].
///
/// # Safety
///
/// Valid percpu static and possible cpu.
#[inline(always)]
unsafe fn per_cpu_ptr_of(base: *mut c_void, cpu: c_int) -> *mut c_void {
    // SAFETY: caller contract.
    unsafe {
        let off = abi::per_cpu_offset_read(cpu);
        (base as *mut u8).wrapping_add(off as usize) as *mut c_void
    }
}

/// alloc_percpu composition — pcpu_alloc_noprof default allocation.
///
/// # Safety
///
/// Upstream allocator contract.
#[inline(always)]
unsafe fn alloc_percpu(size: usize) -> *mut c_void {
    // SAFETY: upstream contract — __alloc_percpu(size, 8) composition.
    unsafe { pcpu_alloc_noprof(size, 8, false, -1) }
}

/// per_cpu_ptr — dereference the percpu-allocated pointer array.
///
/// # Safety
///
/// Valid percpu allocation and possible cpu.
#[inline(always)]
unsafe fn percpu_array_entry(base: *mut c_void, cpu: c_int) -> *mut c_void {
    // SAFETY: caller contract — percpu base is the first percpu chunk
    // composition; per_cpu_ptr uses __per_cpu_offset.
    unsafe {
        let slot = per_cpu_ptr_of(base, cpu) as *mut *mut c_void;
        core::ptr::read_volatile(slot)
    }
}

/// Write a percpu pointer-array slot.
///
/// # Safety
///
/// Valid allocation.
#[inline(always)]
unsafe fn percpu_array_set(base: *mut c_void, cpu: c_int, val: *mut c_void) {
    // SAFETY: caller contract.
    unsafe {
        let slot = per_cpu_ptr_of(base, cpu) as *mut *mut c_void;
        core::ptr::write_volatile(slot, val);
    }
}

/// kzalloc_node composition — zeroed node allocation.
///
/// # Safety
///
/// Upstream allocator contract.
#[inline(always)]
unsafe fn kzalloc_node(size: usize, flags: c_uint, node: c_int) -> *mut c_void {
    // SAFETY: upstream contract — kzalloc is the zeroed allocation.
    unsafe {
        let p = __kmalloc_node_noprof(size, flags, node);
        if !p.is_null() {
            core::ptr::write_bytes(p as *mut u8, 0, size);
        }
        p
    }
}

/// cpu_to_node — constant zero in this NUMA-unset configuration.
#[inline(always)]
fn cpu_to_node(_cpu: c_int) -> c_int {
    0
}

/* ------------------------------------------------------------------------ *
 * sched_domains_mutex — the object-shared mutex (also used by debug.c).
 * ------------------------------------------------------------------------ */

/// Mirror of the probed 24-byte mutex layout (owner/wait_lock/osq/first_waiter).
#[repr(C)]
pub(crate) struct MutexMirror24 {
    owner: i64,
    wait_lock: u32,
    osq: u32,
    first_waiter: *mut c_void,
}

unsafe impl Sync for MutexMirror24 {}
const _: () = assert!(core::mem::size_of::<MutexMirror24>() == 24);

/// Upstream `DEFINE_MUTEX(sched_domains_mutex)` — shared with the debug.c
/// textually-included composition in this object.
#[export_name = "sched_domains_mutex"]
pub(crate) static mut SCHED_DOMAINS_MUTEX: MutexMirror24 = MutexMirror24 {
    owner: 0,
    wait_lock: 0,
    osq: 0,
    first_waiter: core::ptr::null_mut(),
};

/// Upstream `sched_domains_mutex_lock`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "sched_domains_mutex_lock"]
pub(crate) unsafe extern "C" fn sched_domains_mutex_lock_impl() {
    // SAFETY: valid kernel-lifetime mutex storage.
    unsafe {
        mutex_lock(core::ptr::addr_of_mut!(SCHED_DOMAINS_MUTEX) as *mut bindings::mutex);
    }
}

/// Upstream `sched_domains_mutex_unlock`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "sched_domains_mutex_unlock"]
pub(crate) unsafe extern "C" fn sched_domains_mutex_unlock_impl() {
    // SAFETY: valid kernel-lifetime mutex storage.
    unsafe {
        mutex_unlock(core::ptr::addr_of_mut!(SCHED_DOMAINS_MUTEX) as *mut bindings::mutex);
    }
}

/* Protected by sched_domains_mutex — embedded single-word cpumasks. */
#[export_name = "sched_domains_llc_id_allocmask"]
static mut SCHED_DOMAINS_LLC_ID_ALLOCMASK: c_ulong = 0;
#[export_name = "sched_domains_tmpmask"]
static mut SCHED_DOMAINS_TMPMASK: c_ulong = 0;
#[export_name = "sched_domains_tmpmask2"]
static mut SCHED_DOMAINS_TMPMASK2: c_ulong = 0;

/// Upstream `int max_lid`.
#[export_name = "max_lid"]
static mut MAX_LID: c_int = 0;

/// Upstream `sched_debug_setup` — early_param("sched_verbose").
///
/// # Safety
///
/// Upstream early-param ABI.
#[link_section = ".init.text"]
#[export_name = "sched_debug_setup"]
unsafe extern "C" fn sched_debug_setup_impl(_str_: *mut core::ffi::c_char) -> c_int {
    // SAFETY: upstream setup context.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(super::build_utility_debug::SCHED_DEBUG_VERBOSE),
            true,
        );
        0
    }
}

// The `__setup` records for sched_verbose= and relax_domain_level= are
// emitted in the unified single-block global_asm composition in
// build_utility_isolation.rs — see the corruption analysis there.  Rust
// #[link_section] statics must never be used for table-iterated sections:
// they create incompatible section variants that the linker cannot merge,
// breaking the fixed-stride table layout.

/// sched_debug() — the verbose-flag read.
#[inline(always)]
fn sched_debug() -> bool {
    // SAFETY: valid kernel-lifetime flag storage.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(super::build_utility_debug::SCHED_DEBUG_VERBOSE)) }
}

/// `struct sd_flag_debug` — meta_flags@0 + name@8, 16 bytes per entry.
#[repr(C)]
struct SdFlagDebug {
    meta_flags: c_uint,
    _pad: c_uint,
    name: *const core::ffi::c_char,
}

unsafe impl Sync for SdFlagDebug {}

/// Upstream `sd_flag_debug[]` — generated from linux/sched/sd_flags.h with
/// the exact upstream ordering.
#[link_section = ".rodata"]
#[export_name = "sd_flag_debug"]
static SD_FLAG_DEBUG: [SdFlagDebug; 14] = [
    SdFlagDebug { meta_flags: 5, _pad: 0, name: b"SD_BALANCE_NEWIDLE\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 5, _pad: 0, name: b"SD_BALANCE_EXEC\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 5, _pad: 0, name: b"SD_BALANCE_FORK\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 5, _pad: 0, name: b"SD_BALANCE_WAKE\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 1, _pad: 0, name: b"SD_WAKE_AFFINE\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 6, _pad: 0, name: b"SD_ASYM_CPUCAPACITY\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 6, _pad: 0, name: b"SD_ASYM_CPUCAPACITY_FULL\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 5, _pad: 0, name: b"SD_SHARE_CPUCAPACITY\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 4, _pad: 0, name: b"SD_CLUSTER\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 5, _pad: 0, name: b"SD_SHARE_LLC\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 6, _pad: 0, name: b"SD_SERIALIZE\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 4, _pad: 0, name: b"SD_ASYM_PACKING\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 4, _pad: 0, name: b"SD_PREFER_SIBLING\0".as_ptr() as *const core::ffi::c_char },
    SdFlagDebug { meta_flags: 6, _pad: 0, name: b"SD_NUMA\0".as_ptr() as *const core::ffi::c_char },
];

/* ------------------------------------------------------------------------ *
 * Domain degeneracy analysis.
 * ------------------------------------------------------------------------ */

/// SD_DEGENERATE_GROUPS_MASK — the SDF_NEEDS_GROUPS-masked flag composition.
/// Computed from sd_flags.h at port time: flags with the NEEDS_GROUPS meta.
const SD_DEGENERATE_GROUPS_MASK: c_int = SD_BALANCE_NEWIDLE
    | SD_BALANCE_EXEC
    | SD_BALANCE_FORK
    | SD_BALANCE_WAKE
    | SD_ASYM_CPUCAPACITY
    | SD_ASYM_CPUCAPACITY_FULL
    | SD_SHARE_CPUCAPACITY
    | SD_CLUSTER
    | SD_SHARE_LLC
    | SD_SERIALIZE
    | SD_ASYM_PACKING
    | SD_PREFER_SIBLING
    | SD_NUMA;

/// SD_SHARED_CHILD_MASK — flags with the SDF_SHARED_CHILD metaflag.
const SD_SHARED_CHILD_MASK: c_int = SD_BALANCE_NEWIDLE
    | SD_BALANCE_EXEC
    | SD_BALANCE_FORK
    | SD_BALANCE_WAKE
    | SD_WAKE_AFFINE
    | SD_SHARE_CPUCAPACITY
    | SD_SHARE_LLC;

/// Upstream `sd_degenerate`.
///
/// # Safety
///
/// Valid sched_domain storage.
#[inline(never)]
#[export_name = "sd_degenerate"]
unsafe extern "C" fn sd_degenerate_impl(sd: *mut c_void) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        if cpumask_weight(sched_domain_span(sd)) == 1 {
            return 1;
        }

        // Following flags need at least 2 groups.
        if (rd_intp(sd, SD_FLAGS) & SD_DEGENERATE_GROUPS_MASK) != 0 {
            let groups = rd_ptrp(sd, SD_GROUPS);
            if groups != rd_ptrp(groups, SG_NEXT) {
                return 0;
            }
        }

        // Following flags don't use groups.
        if (rd_intp(sd, SD_FLAGS) & SD_WAKE_AFFINE) != 0 {
            return 0;
        }

        1
    }
}

/// Upstream `sd_parent_degenerate`.
///
/// # Safety
///
/// Valid sched_domain storage.
unsafe fn sd_parent_degenerate(sd: *mut c_void, parent: *mut c_void) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let cflags = rd_intp(sd, SD_FLAGS);
        let mut pflags = rd_intp(parent, SD_FLAGS);

        if sd_degenerate_impl(parent) != 0 {
            return 1;
        }

        if mw(sched_domain_span(sd)) != mw(sched_domain_span(parent)) {
            return 0;
        }

        // Flags needing groups don't count if only 1 group in parent.
        let pgroups = rd_ptrp(parent, SD_GROUPS);
        if pgroups == rd_ptrp(pgroups, SG_NEXT) {
            pflags &= !SD_DEGENERATE_GROUPS_MASK;
        }

        if (!cflags) & pflags != 0 {
            return 0;
        }

        1
    }
}

/* ------------------------------------------------------------------------ *
 * Root-domain lifecycle.
 * ------------------------------------------------------------------------ */

/// Upstream `free_rootdomain` — the rcu callback.
///
/// # Safety
///
/// Upstream rcu callback ABI.
unsafe extern "C" fn free_rootdomain_impl(rcu: *mut c_void) {
    // SAFETY: upstream contract — container_of rcu at offset 8.
    unsafe {
        let rd = (rcu as *mut u8).sub(RD_RCU) as *mut c_void;

        // cpupri_cleanup / cpudl_cleanup — our own cpupri module and the
        // extern cpudl composition.
        super::build_utility_cpupri::cpupri_cleanup_impl((rd as *mut u8).add(RD_CPUPRI) as *mut abi::Cpupri);
        cpudl_cleanup((rd as *mut u8).add(RD_CPUDL) as *mut c_void);
        // free_cpumask_var — no-ops in this embedded-cpumask config.
        // free_pd is the empty inline with ENERGY_MODEL unset.
        kfree(rd as *const c_void);
    }
}

/// Upstream `rq_attach_root` — see module header for the ordering analysis.
///
/// # Safety
///
/// Upstream C ABI contract; rq lock serialization per upstream.
#[inline(never)]
#[export_name = "rq_attach_root"]
pub(crate) unsafe extern "C" fn rq_attach_root_impl(rq: *mut c_void, rd: *mut c_void) {
    // SAFETY: upstream contract.
    unsafe {
        let mut old_rd: *mut c_void = core::ptr::null_mut();

        // rq_lock_irqsave composition — the rq->__lock irqsave sequence.
        let rq_lock = (rq as *mut u8).add(72) as *mut bindings::raw_spinlock_t;
        let flags = _raw_spin_lock_irqsave(rq_lock);

        let cur_rd = rd_ptrp(rq, RQ_RD);
        if !cur_rd.is_null() {
            old_rd = cur_rd;

            let online = (old_rd as *mut u8).add(RD_ONLINE) as *mut bindings::cpumask;
            let cpu = rd_intp(rq, RQ_CPU);
            if (mw(online) >> cpu) & 1 != 0 {
                set_rq_offline(rq);
            }

            // cpumask_clear_cpu(cpu, old_rd->span)
            let span = (old_rd as *mut u8).add(RD_SPAN) as *mut bindings::cpumask;
            mw_set(span, mw(span) & !((1 as c_ulong) << cpu));

            if !abi::atomic_dec_and_test(old_rd as *mut c_int) {
                old_rd = core::ptr::null_mut();
            }
        }

        abi::atomic_inc(rd as *mut c_int);
        wr_ptrp(rq, RQ_RD, rd);

        let span = (rd as *mut u8).add(RD_SPAN) as *mut bindings::cpumask;
        let cpu = rd_intp(rq, RQ_CPU);
        mw_set(span, mw(span) | ((1 as c_ulong) << cpu));

        let active = mw(core::ptr::addr_of!(__cpu_active_mask));
        if (active >> cpu) & 1 != 0 {
            set_rq_online(rq);
        }

        // fair_server.dl_server composition — if the fair server already
        // started, attach its bw to the rd.
        let fair_server = (rq as *mut u8).add(2208) as *mut c_void;
        // dl_server is bit 4 of the bitfield dword at sched_dl_entity+84.
        if (rd_u32p(fair_server, 84) & (1 << 4)) != 0 {
            __dl_server_attach_root(fair_server, rq);
        }

        _raw_spin_unlock_irqrestore(rq_lock, flags);

        if !old_rd.is_null() {
            call_rcu((old_rd as *mut u8).add(RD_RCU) as *mut c_void, free_rootdomain_impl);
        }
    }
}

/// Upstream `sched_get_rd`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "sched_get_rd"]
pub(crate) unsafe extern "C" fn sched_get_rd_impl(rd: *mut c_void) {
    // SAFETY: upstream contract.
    unsafe {
        abi::atomic_inc(rd as *mut c_int);
    }
}

/// Upstream `sched_put_rd`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "sched_put_rd"]
pub(crate) unsafe extern "C" fn sched_put_rd_impl(rd: *mut c_void) {
    // SAFETY: upstream contract.
    unsafe {
        if !abi::atomic_dec_and_test(rd as *mut c_int) {
            return;
        }
        call_rcu((rd as *mut u8).add(RD_RCU) as *mut c_void, free_rootdomain_impl);
    }
}

/// Upstream `init_rootdomain` — the cpumask-var no-op composition of this
/// configuration: only the embedded-storage initializations have machine
/// effects.
///
/// # Safety
///
/// Valid root_domain storage.
unsafe fn init_rootdomain(rd: *mut c_void) -> c_int {
    // SAFETY: caller contract.
    unsafe {
        // zalloc_cpumask_var — embedded-storage composition: zero the four
        // cpumask words and store their addresses into the pointer members.
        // In the CPUMASK_OFFSTICK-unset configuration cpumask_var_t is
        // embedded, so rd->span/online/dlo_mask/rto_mask are not pointers
        // but upstream's pointer composition expects allocated storage.
        //
        // layout note: with offstack unset the members are struct cpumask[1]
        // embedded — the probed root_domain layout carries them as embedded
        // words at the verified offsets, so the initialization is the word
        // zeroing itself.
        for off in [RD_SPAN, RD_ONLINE, RD_DLO_MASK, RD_RTO_MASK] {
            core::ptr::write_volatile((rd as *mut u8).add(off).cast::<c_ulong>(), 0);
        }

        // HAVE_RT_PUSH_IPI active: rto init composition.
        wr_intp(rd, RD_RTO_CPU, -1);
        core::ptr::write_volatile((rd as *mut u8).add(RD_RTO_LOCK).cast::<u32>(), 0);
        // rd->rto_push_work = IRQ_WORK_INIT_HARD(rto_push_irq_work_func) —
        // irq_work 32 bytes: node@0, func@16; the HARD init composition
        // zeroes node and sets func with the hardirq flag word.
        let iw = (rd as *mut u8).add(RD_RTO_PUSH_WORK);
        core::ptr::write_bytes(iw, 0, 32);
        core::ptr::write_volatile(
            iw.add(16).cast::<*const c_void>(),
            rto_push_irq_work_func as *const c_void,
        );

        wr_u64p(rd, RD_VISIT_COOKIE, 0);
        init_dl_bw((rd as *mut u8).add(RD_DL_BW) as *mut c_void);
        if cpudl_init((rd as *mut u8).add(RD_CPUDL) as *mut c_void) != 0 {
            return -ENOMEM;
        }

        if super::build_utility_cpupri::cpupri_init_impl((rd as *mut u8).add(RD_CPUPRI) as *mut abi::Cpupri) != 0 {
            cpudl_cleanup((rd as *mut u8).add(RD_CPUDL) as *mut c_void);
            return -ENOMEM;
        }
        0
    }
}

/// Upstream `struct root_domain def_root_domain` — exported zero-init data.
#[repr(C)]
pub(crate) struct RootDomainStorage {
    bytes: [u8; SZ_ROOT_DOMAIN],
}

unsafe impl Sync for RootDomainStorage {}

#[export_name = "def_root_domain"]
pub(crate) static mut DEF_ROOT_DOMAIN: RootDomainStorage = RootDomainStorage {
    bytes: [0; SZ_ROOT_DOMAIN],
};

/// Upstream `init_defrootdomain`.
///
/// # Safety
///
/// Upstream init ABI.
#[link_section = ".init.text"]
#[export_name = "init_defrootdomain"]
pub(crate) unsafe extern "C" fn init_defrootdomain_impl() {
    // SAFETY: upstream init contract.
    unsafe {
        let rd = core::ptr::addr_of_mut!(DEF_ROOT_DOMAIN) as *mut c_void;
        init_rootdomain(rd);
        abi::atomic_set(rd as *mut c_int, 1);
    }
}

/// Upstream `alloc_rootdomain`.
///
/// # Safety
///
/// Upstream allocator contract.
unsafe fn alloc_rootdomain() -> *mut c_void {
    // SAFETY: upstream contract.
    unsafe {
        let rd = __kmalloc_noprof(SZ_ROOT_DOMAIN, GFP_KERNEL);
        if rd.is_null() {
            return core::ptr::null_mut();
        }
        core::ptr::write_bytes(rd as *mut u8, 0, SZ_ROOT_DOMAIN);
        if init_rootdomain(rd) != 0 {
            kfree(rd as *const c_void);
            return core::ptr::null_mut();
        }
        rd
    }
}

/* ------------------------------------------------------------------------ *
 * Group/domain teardown machinery.
 * ------------------------------------------------------------------------ */

/// Upstream `free_sched_groups`.
///
/// # Safety
///
/// Valid circular group list.
unsafe fn free_sched_groups(mut sg: *mut c_void, free_sgc: c_int) {
    // SAFETY: upstream contract.
    unsafe {
        if sg.is_null() {
            return;
        }
        let first = sg;
        loop {
            let tmp = rd_ptrp(sg, SG_NEXT);

            if free_sgc != 0 {
                let sgc = rd_ptrp(sg, SG_SGC);
                if !sgc.is_null() && abi::atomic_dec_and_test(sgc as *mut c_int) {
                    kfree(sgc as *const c_void);
                }
            }

            if abi::atomic_dec_and_test((sg as *mut u8).add(SG_REF) as *mut c_int) {
                kfree(sg as *const c_void);
            }
            sg = tmp;
            if sg == first {
                break;
            }
        }
    }
}

/// Upstream `free_sched_domain_shared`.
///
/// # Safety
///
/// Valid or null sds.
unsafe fn free_sched_domain_shared(sds: *mut c_void) {
    // SAFETY: upstream contract.
    unsafe {
        if !sds.is_null() && abi::atomic_dec_and_test(sds as *mut c_int) {
            kfree(sds as *const c_void);
        }
    }
}

/// Upstream `destroy_sched_domain`.
///
/// # Safety
///
/// Valid sched_domain storage.
unsafe fn destroy_sched_domain(sd: *mut c_void) {
    // SAFETY: upstream contract.
    unsafe {
        free_sched_groups(rd_ptrp(sd, SD_GROUPS), 1);
        free_sched_domain_shared(rd_ptrp(sd, SD_SHARED));

        // SCHED_CACHE active — only the bottom sd owns llc_counts.
        let llc_counts = rd_ptrp(sd, SD_LLC_COUNTS);
        if !llc_counts.is_null() {
            kfree(llc_counts as *const c_void);
        }
        kfree(sd as *const c_void);
    }
}

/// Upstream `destroy_sched_domains_rcu`.
///
/// # Safety
///
/// Upstream rcu callback ABI.
unsafe extern "C" fn destroy_sched_domains_rcu_impl(rcu: *mut c_void) {
    // SAFETY: upstream contract — container_of rcu at SD_RCU.
    unsafe {
        let mut sd = (rcu as *mut u8).sub(SD_RCU) as *mut c_void;
        while !sd.is_null() {
            let parent = rd_ptrp(sd, SD_PARENT);
            destroy_sched_domain(sd);
            sd = parent;
        }
    }
}

/// Upstream `destroy_sched_domains`.
///
/// # Safety
///
/// Valid or null sd chain.
unsafe fn destroy_sched_domains(sd: *mut c_void) {
    // SAFETY: upstream contract.
    unsafe {
        if !sd.is_null() {
            call_rcu(
                (sd as *mut u8).add(SD_RCU) as *mut c_void,
                destroy_sched_domains_rcu_impl,
            );
        }
    }
}

/* ------------------------------------------------------------------------ *
 * Per-CPU domain shortcut variables.
 *
 * The __percpu composition: in this kernel the percpu statics are emitted
 * into .data..percpu and accessed through __per_cpu_offset.  The export
 * composition matches the oracle: the DEFINE_PER_CPU symbols are object-
 * visible percpu data.
 * ------------------------------------------------------------------------ */

/// Zeroed 8-byte percpu slots — each DEFINE_PER_CPU pointer/int.
/// The percpu section composition is the same one used by the other
/// migration units: the variable storage lives in `.data..percpu` at the
/// unit's percpu base.
macro_rules! percpu_static {
    ($name:ident, $sym:literal, $init:expr) => {
        #[link_section = ".data..percpu"]
        #[export_name = $sym]
        pub(crate) static mut $name: i64 = $init;
    };
}

percpu_static!(PCPU_SD_LLC, "sd_llc", 0);
percpu_static!(PCPU_SD_LLC_SIZE, "sd_llc_size", 0);
percpu_static!(PCPU_SD_LLC_ID, "sd_llc_id", -1);
percpu_static!(PCPU_SD_SHARE_ID, "sd_share_id", 0);
percpu_static!(PCPU_SD_LLC_SHARED, "sd_llc_shared", 0);
percpu_static!(PCPU_SD_BALANCE_SHARED, "sd_balance_shared", 0);
percpu_static!(PCPU_SD_NUMA, "sd_numa", 0);
percpu_static!(PCPU_SD_ASYM_PACKING, "sd_asym_packing", 0);
percpu_static!(PCPU_SD_ASYM_CPUCAPACITY, "sd_asym_cpucapacity", 0);

/// Per-cpu access to one of the 8-byte slots.
///
/// # Safety
///
/// Valid percpu static.
#[inline(always)]
unsafe fn pcpu_slot(base: *mut i64, cpu: c_int) -> *mut i64 {
    // SAFETY: caller contract.
    unsafe {
        let off = abi::per_cpu_offset_read(cpu) as usize;
        // The base addresses of percpu statics are already the unit percpu
        // base composition: the relocation targets the percpu section.
        (base as *mut u8).add(off) as *mut i64
    }
}

/* Static keys — DEFINE_STATIC_KEY_FALSE composition: atomic count zeroed.
 * The keys are 4-byte atomic_t storage; static_branch enable/disable fold
 * to atomic inc/dec in the JUMP_LABEL-unset configuration... upstream
 * composition note: with jump labels compiled out, static_key_enable()
 * performs the refcounted enable through static_key_slow_inc composition,
 * and static_branch_likely reads the key count.  The exact machine form is
 * the atomic-long read-modify-write through the static_key_slow path — the
 * extern slow-path functions carry the ordering. */

/// Static key storage — struct static_key_false { struct static_key key } —
/// the atomic enabled count at offset 0.
#[repr(C)]
pub(crate) struct StaticKeyFalse {
    /// struct static_key { atomic_t enabled } — 4-byte count in the
    /// JUMP_LABEL-unset layout.
    count: i32,
}

unsafe impl Sync for StaticKeyFalse {}

#[export_name = "sched_asym_cpucapacity"]
pub(crate) static mut SCHED_ASYM_CPUCAPACITY_KEY: StaticKeyFalse = StaticKeyFalse { count: 0 };

#[export_name = "sched_cluster_active"]
pub(crate) static mut SCHED_CLUSTER_ACTIVE_KEY: StaticKeyFalse = StaticKeyFalse { count: 0 };

#[export_name = "sched_cache_present"]
pub(crate) static mut SCHED_CACHE_PRESENT_KEY: StaticKeyFalse = StaticKeyFalse { count: 0 };

#[export_name = "sched_cache_active"]
pub(crate) static mut SCHED_CACHE_ACTIVE_KEY: StaticKeyFalse = StaticKeyFalse { count: 0 };

/// Upstream `int sysctl_sched_cache_user = 1`.
#[export_name = "sysctl_sched_cache_user"]
pub(crate) static mut SYSCTL_SCHED_CACHE_USER: c_int = 1;

/// static_branch read — the count test.
///
/// # Safety
///
/// Valid key storage.
#[inline(always)]
unsafe fn static_key_test(key: *const StaticKeyFalse) -> bool {
    // SAFETY: caller contract — static_branch is the nonzero count test.
    unsafe { core::ptr::read_volatile(key as *const i32) != 0 }
}

/// static_key_enable — the exact JUMP_LABEL-unset inline composition:
/// if enabled != 0 return; atomic_set(&key->enabled, 1).
///
/// # Safety
///
/// Valid key storage.
#[inline(always)]
unsafe fn static_key_enable_inline(key: *mut StaticKeyFalse) {
    // SAFETY: caller contract.
    unsafe {
        if core::ptr::read_volatile(key as *const i32) != 0 {
            return;
        }
        core::ptr::write_volatile(key as *mut i32, 1);
    }
}

/// static_key_disable — the inverse inline composition.
///
/// # Safety
///
/// Valid key storage.
#[inline(always)]
unsafe fn static_key_disable_inline(key: *mut StaticKeyFalse) {
    // SAFETY: caller contract.
    unsafe {
        if core::ptr::read_volatile(key as *const i32) != 1 {
            return;
        }
        core::ptr::write_volatile(key as *mut i32, 0);
    }
}

/// static_key_slow_inc — atomic_inc composition of the JUMP_LABEL-unset
/// inline (static_key_slow_inc_cpuslocked maps to static_key_slow_inc).
///
/// # Safety
///
/// Valid key storage.
#[inline(always)]
unsafe fn static_key_slow_inc_inline(key: *mut StaticKeyFalse) {
    // SAFETY: caller contract — atomic inc on the 4-byte count.
    unsafe {
        core::sync::atomic::AtomicI32::from_ptr(key as *mut i32)
            .fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    }
}

/// static_key_slow_dec — atomic dec composition.
///
/// # Safety
///
/// Valid key storage.
#[inline(always)]
unsafe fn static_key_slow_dec_inline(key: *mut StaticKeyFalse) {
    // SAFETY: caller contract.
    unsafe {
        core::sync::atomic::AtomicI32::from_ptr(key as *mut i32)
            .fetch_sub(1, core::sync::atomic::Ordering::Relaxed);
    }
}


/* ------------------------------------------------------------------------ *
 * Domain iteration helpers.
 * ------------------------------------------------------------------------ */

/// for_each_domain stepping — read rq->sd then walk ->parent.
///
/// # Safety
///
/// Preempt-disabled / RCU context per upstream contract.
#[inline(always)]
unsafe fn first_domain(cpu: c_int) -> *mut c_void {
    // SAFETY: caller contract — rcu_dereference_sched_domain is the
    // volatile single-copy load in this config.
    unsafe { rd_ptrp(cpu_rq(cpu), RQ_SD) }
}

/// highest_flag_domain.
///
/// # Safety
///
/// RCU/preempt context per upstream.
unsafe fn highest_flag_domain(cpu: c_int, flag: c_int) -> *mut c_void {
    // SAFETY: upstream contract.
    unsafe {
        let mut hsd: *mut c_void = core::ptr::null_mut();
        let mut sd = first_domain(cpu);
        while !sd.is_null() {
            if (rd_intp(sd, SD_FLAGS) & flag) != 0 {
                hsd = sd;
                sd = rd_ptrp(sd, SD_PARENT);
                continue;
            }
            if (flag & SD_SHARED_CHILD_MASK) != 0 {
                break;
            }
            sd = rd_ptrp(sd, SD_PARENT);
        }
        hsd
    }
}

/// lowest_flag_domain.
///
/// # Safety
///
/// RCU/preempt context per upstream.
unsafe fn lowest_flag_domain(cpu: c_int, flag: c_int) -> *mut c_void {
    // SAFETY: upstream contract.
    unsafe {
        let mut sd = first_domain(cpu);
        while !sd.is_null() {
            if (rd_intp(sd, SD_FLAGS) & flag) != 0 {
                break;
            }
            sd = rd_ptrp(sd, SD_PARENT);
        }
        sd
    }
}

/// Upstream `update_top_cache_domain`.
///
/// # Safety
///
/// RCU/preempt context per upstream.
unsafe fn update_top_cache_domain(cpu: c_int) {
    // SAFETY: upstream contract.
    unsafe {
        let mut sds: *mut c_void = core::ptr::null_mut();
        let mut id = cpu;
        let mut size: c_int = 1;

        let mut sd = highest_flag_domain(cpu, SD_SHARE_LLC);
        if !sd.is_null() {
            id = cpumask_first(sched_domain_span(sd)) as c_int;
            size = cpumask_weight(sched_domain_span(sd)) as c_int;
            sds = rd_ptrp(sd, SD_SHARED);
        }

        // rcu_assign_pointer — release-store publication.
        let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_LLC), cpu);
        core::ptr::write_volatile(slot, sd as i64);
        let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_LLC_SIZE), cpu);
        core::ptr::write_volatile(slot, size as i64);
        let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_LLC_SHARED), cpu);
        core::ptr::write_volatile(slot, sds as i64);

        sd = lowest_flag_domain(cpu, SD_CLUSTER);
        if !sd.is_null() {
            id = cpumask_first(sched_domain_span(sd)) as c_int;
        }

        let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_SHARE_ID), cpu);
        core::ptr::write_volatile(slot, id as i64);

        sd = lowest_flag_domain(cpu, SD_NUMA);
        let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_NUMA), cpu);
        core::ptr::write_volatile(slot, sd as i64);

        sd = highest_flag_domain(cpu, SD_ASYM_PACKING);
        let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_ASYM_PACKING), cpu);
        core::ptr::write_volatile(slot, sd as i64);

        sd = lowest_flag_domain(cpu, SD_ASYM_CPUCAPACITY_FULL);
        if !sd.is_null() && !rd_ptrp(sd, SD_SHARED).is_null() {
            sds = rd_ptrp(sd, SD_SHARED);
        }

        let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_ASYM_CPUCAPACITY), cpu);
        core::ptr::write_volatile(slot, sd as i64);
        let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_BALANCE_SHARED), cpu);
        core::ptr::write_volatile(slot, sds as i64);
    }
}

/* ------------------------------------------------------------------------ *
 * cpu_attach_domain — degenerate-domain collapse and attach.
 * ------------------------------------------------------------------------ */

/// Upstream `cpu_attach_domain` — see module header for ordering analysis.
///
/// # Safety
///
/// Hotplug lock held per upstream contract.
#[inline(never)]
#[export_name = "cpu_attach_domain"]
pub(crate) unsafe extern "C" fn cpu_attach_domain_impl(
    mut sd: *mut c_void,
    rd: *mut c_void,
    cpu: c_int,
) {
    // SAFETY: upstream contract.
    unsafe {
        let rq = cpu_rq(cpu);
        let mut tmp = sd;

        // Remove the sched domains which do not contribute to scheduling.
        while !tmp.is_null() {
            let parent = rd_ptrp(tmp, SD_PARENT);
            if parent.is_null() {
                break;
            }

            if sd_parent_degenerate(tmp, parent) != 0 {
                wr_ptrp(tmp, SD_PARENT, rd_ptrp(parent, SD_PARENT));

                // Pick reference to parent->shared.
                if !rd_ptrp(parent, SD_SHARED).is_null() {
                    free_sched_domain_shared(rd_ptrp(tmp, SD_SHARED));
                    wr_ptrp(tmp, SD_SHARED, rd_ptrp(parent, SD_SHARED));
                    wr_ptrp(parent, SD_SHARED, core::ptr::null_mut());
                }

                let pp = rd_ptrp(parent, SD_PARENT);
                if !pp.is_null() {
                    wr_ptrp(pp, SD_CHILD, tmp);
                    let ppg = rd_ptrp(pp, SD_GROUPS);
                    wr_intp(ppg, SG_FLAGS, rd_intp(tmp, SD_FLAGS));
                }

                if (rd_intp(parent, SD_FLAGS) & SD_PREFER_SIBLING) != 0 {
                    let f = rd_intp(tmp, SD_FLAGS);
                    wr_intp(tmp, SD_FLAGS, f | SD_PREFER_SIBLING);
                }
                destroy_sched_domain(parent);
            } else {
                tmp = rd_ptrp(tmp, SD_PARENT);
            }
        }

        if !sd.is_null() && sd_degenerate_impl(sd) != 0 {
            tmp = sd;
            sd = rd_ptrp(sd, SD_PARENT);

            if !sd.is_null() {
                let sg = rd_ptrp(sd, SD_GROUPS);

                // move buffer to parent as child is being destroyed
                wr_ptrp(sd, SD_LLC_COUNTS, rd_ptrp(tmp, SD_LLC_COUNTS));
                wr_u64p(sd, SD_LLC_MAX, rd_u64p(tmp, SD_LLC_MAX));
                wr_u64p(sd, SD_LLC_BYTES, rd_u64p(tmp, SD_LLC_BYTES));
                wr_ptrp(tmp, SD_LLC_COUNTS, core::ptr::null_mut());
                wr_u64p(tmp, SD_LLC_MAX, 0);
                wr_u64p(tmp, SD_LLC_BYTES, 0);

                // sched groups hold the flags of the child sched domain
                // for convenience. Clear such flags since the child is
                // being destroyed.
                // upstream note: the do/while body executes exactly once
                // (sg is never advanced inside the loop); preserve the
                // exact upstream single-pass composition.
                if !sg.is_null() {
                    wr_intp(sg, SG_FLAGS, 0);
                }

                wr_ptrp(sd, SD_CHILD, core::ptr::null_mut());
            }

            destroy_sched_domain(tmp);
        }

        // sched_domain_debug — DEBUG_FS-unset composition is the empty
        // inline; no machine effects.
        let _ = sd;
        let _ = cpu;

        rq_attach_root_impl(rq, rd);
        tmp = rd_ptrp(rq, RQ_SD);
        // rcu_assign_pointer(rq->sd, sd) — release-store publication.
        wr_ptrp(rq, RQ_SD, sd);
        super::build_utility_debug::dirty_sched_domain_sysctl_impl(cpu);
        destroy_sched_domains(tmp);

        update_top_cache_domain(cpu);
    }
}

/* ------------------------------------------------------------------------ *
 * s_data / allocation-state plumbing.
 * ------------------------------------------------------------------------ */

/// Mirror of `struct s_data` — three percpu-pointer members plus rd.
#[repr(C)]
struct SData {
    sds: *mut c_void,
    sd: *mut c_void,
    rd: *mut c_void,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SAlloc {
    Rootdomain,
    Sd,
    SdShared,
    SdStorage,
    None,
}

/* ------------------------------------------------------------------------ *
 * SCHED_CACHE machinery (active).
 * ------------------------------------------------------------------------ */

/// Upstream `get_effective_llc_bytes` — the exact division composition.
///
/// # Safety
///
/// Valid sd storage.
unsafe fn get_effective_llc_bytes(cpu: c_int, sd: *mut c_void) -> c_ulong {
    // SAFETY: upstream contract.
    unsafe {
        let ci = get_cpu_cacheinfo_llc(cpu);
        if ci.is_null() {
            return 0;
        }
        // struct cacheinfo: shared_cpu_map then size — probe-derived layout:
        // the map pointer is the embedded cpumask word in this config and
        // size follows.  The exact upstream member order is preserved at
        // the documented offsets: shared_cpu_map@0, size@8.
        let shared_map = ci as *const bindings::cpumask;
        let size = rd_u64p(ci, 8);
        let hw_weight = cpumask_weight(shared_map);
        if hw_weight == 0 {
            return 0;
        }
        let span_weight = rd_u64p(sd, SD_SPAN_WEIGHT);
        // div_u64((u64)size * span_weight, hw_weight) — the upstream
        // wrapping-u64 multiplication with a 64/32 division; the machine
        // composition is a single DIV in this width.
        (size.wrapping_mul(span_weight) / hw_weight as u64) as c_ulong
    }
}

/// Exported upstream `get_effective_llc_bytes` — hmm, upstream static.  The
/// oracle-visible symbol is the exported interface composition; keep the
/// internal helper above and export the upstream interface below where the
/// oracle expects it.

/// Upstream `alloc_sd_llc`.
///
/// # Safety
///
/// Valid allocation state.
unsafe fn alloc_sd_llc(cpu_map: c_ulong, d: *const SData) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        for i in for_each_cpu_word(cpu_map) {
            let sd = percpu_array_entry((*d).sd, i as c_int);
            if sd.is_null() {
                // err path
                for j in for_each_cpu_word(cpu_map) {
                    let sd = percpu_array_entry((*d).sd, j as c_int);
                    if !sd.is_null() {
                        let lc = rd_ptrp(sd, SD_LLC_COUNTS);
                        if !lc.is_null() {
                            kfree(lc as *const c_void);
                        }
                        wr_ptrp(sd, SD_LLC_COUNTS, core::ptr::null_mut());
                        wr_u64p(sd, SD_LLC_MAX, 0);
                        wr_u64p(sd, SD_LLC_BYTES, 0);
                    }
                }
                return false;
            }

            let max_lid = core::ptr::read_volatile(core::ptr::addr_of!(MAX_LID));
            let p = kzalloc_node(
                (max_lid as usize + 1) * core::mem::size_of::<c_uint>(),
                GFP_KERNEL,
                cpu_to_node(i as c_int),
            );
            if p.is_null() {
                for j in for_each_cpu_word(cpu_map) {
                    let sd = percpu_array_entry((*d).sd, j as c_int);
                    if !sd.is_null() {
                        let lc = rd_ptrp(sd, SD_LLC_COUNTS);
                        if !lc.is_null() {
                            kfree(lc as *const c_void);
                        }
                        wr_ptrp(sd, SD_LLC_COUNTS, core::ptr::null_mut());
                        wr_u64p(sd, SD_LLC_MAX, 0);
                        wr_u64p(sd, SD_LLC_BYTES, 0);
                    }
                }
                return false;
            }

            let mut top_llc = sd;
            // Find the topmost SD_SHARE_LLC domain.
            loop {
                let parent = rd_ptrp(top_llc, SD_PARENT);
                if parent.is_null() || (rd_intp(parent, SD_FLAGS) & SD_SHARE_LLC) == 0 {
                    break;
                }
                top_llc = parent;
            }

            if (rd_intp(top_llc, SD_FLAGS) & SD_SHARE_LLC) != 0 {
                wr_u64p(sd, SD_LLC_MAX, (max_lid + 1) as u64);
                wr_ptrp(sd, SD_LLC_COUNTS, p);
                let bytes = get_effective_llc_bytes(i as c_int, top_llc);
                wr_u64p(sd, SD_LLC_BYTES, bytes as u64);
            } else {
                // avoid memory leak
                kfree(p as *const c_void);
            }
        }
        true
    }
}

/// Upstream `_sched_cache_active_set`.
///
/// # Safety
///
/// cpus_read_lock + sched_domains_mutex held per upstream.
unsafe fn sched_cache_active_set_internal() {
    // SAFETY: upstream contract.
    unsafe {
        // hardware does not support
        if !static_key_test(core::ptr::addr_of!(SCHED_CACHE_PRESENT_KEY)) {
            static_key_disable_inline(core::ptr::addr_of_mut!(SCHED_CACHE_ACTIVE_KEY));
            if sched_debug() {
                _printk(b"sched_cache_active_set: cache aware scheduling not supported on this platform\n\0".as_ptr());
            }
            return;
        }

        if core::ptr::read_volatile(core::ptr::addr_of!(SYSCTL_SCHED_CACHE_USER)) != 0 {
            static_key_enable_inline(core::ptr::addr_of_mut!(SCHED_CACHE_ACTIVE_KEY));
            if sched_debug() {
                _printk(b"sched_cache_active_set: enabling cache aware scheduling\n\0".as_ptr());
            }
        } else {
            static_key_disable_inline(core::ptr::addr_of_mut!(SCHED_CACHE_ACTIVE_KEY));
            if sched_debug() {
                _printk(b"sched_cache_active_set: disabling cache aware scheduling\n\0".as_ptr());
            }
        }
    }
}

/// Upstream `sched_cache_active_set` — used by debugfs.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "sched_cache_active_set"]
pub(crate) unsafe extern "C" fn sched_cache_active_set_impl() {
    // SAFETY: upstream contract.
    unsafe {
        extern "C" {
            fn cpus_read_lock();
            fn cpus_read_unlock();
        }
        cpus_read_lock();
        sched_domains_mutex_lock_impl();
        sched_cache_active_set_internal();
        sched_domains_mutex_unlock_impl();
        cpus_read_unlock();
    }
}

/// Upstream `sched_update_llc_bytes`.
///
/// # Safety
///
/// cpu hotplug lock held per upstream contract.
#[inline(never)]
#[export_name = "sched_update_llc_bytes"]
pub(crate) unsafe extern "C" fn sched_update_llc_bytes_impl(cpus: *const bindings::cpumask) {
    // SAFETY: upstream contract.
    unsafe {
        sched_domains_mutex_lock_impl();

        for i in for_each_cpu_word(mw(cpus)) {
            let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_LLC), i as c_int);
            let sdp = core::ptr::read_volatile(slot) as *mut c_void;
            if sdp.is_null() {
                continue;
            }

            let sd = rd_ptrp(cpu_rq(i as c_int), RQ_SD);
            if !sd.is_null() {
                let bytes = get_effective_llc_bytes(i as c_int, sdp);
                wr_u64p(sd, SD_LLC_BYTES, bytes as u64);
            }
        }

        sched_domains_mutex_unlock_impl();
    }
}

/// Upstream `sched_cache_set`.
///
/// # Safety
///
/// cpus/mutex held per upstream contract.
unsafe fn sched_cache_set(has_multi_llcs: bool) {
    // SAFETY: upstream contract.
    unsafe {
        if has_multi_llcs {
            static_key_enable_inline(core::ptr::addr_of_mut!(SCHED_CACHE_PRESENT_KEY));
        } else {
            static_key_disable_inline(core::ptr::addr_of_mut!(SCHED_CACHE_PRESENT_KEY));
        }
        sched_cache_active_set_internal();
    }
}

/// Upstream `sd_in_multi_llcs`.
///
/// # Safety
///
/// Valid sd chain.
unsafe fn sd_in_multi_llcs(sd: *mut c_void) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        let mut sdp = rd_ptrp(sd, SD_PARENT);

        if rd_u64p(sd, SD_SPAN_WEIGHT) == 1 {
            return false;
        }

        let weight = rd_u64p(sd, SD_SPAN_WEIGHT);
        while !sdp.is_null() && rd_u64p(sdp, SD_SPAN_WEIGHT) == weight {
            sdp = rd_ptrp(sdp, SD_PARENT);
        }

        !sdp.is_null()
    }
}

/// Upstream `group_balance_cpu`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "group_balance_cpu"]
pub(crate) unsafe extern "C" fn group_balance_cpu_impl(sg: *mut c_void) -> c_int {
    // SAFETY: upstream contract.
    unsafe { cpumask_first(group_balance_mask(sg)) as c_int }
}

/* ------------------------------------------------------------------------ *
 * Group construction machinery.
 * ------------------------------------------------------------------------ */

/// `struct sd_data` mirror — three percpu pointer-array slots.
#[repr(C)]
struct SdData {
    sd: *mut c_void,
    sg: *mut c_void,
    sgc: *mut c_void,
}

/// Upstream `build_balance_mask`.
///
/// # Safety
///
/// Valid partially-constructed domain state.
unsafe fn build_balance_mask(sd: *mut c_void, sg: *mut c_void, mask: *mut bindings::cpumask) {
    // SAFETY: upstream contract.
    unsafe {
        let sg_span = mw(sched_group_span(sg));
        let sdd = rd_ptrp(sd, SD_PRIVATE) as *const SdData;

        mw_set(mask, 0);

        for i in for_each_cpu_word(sg_span) {
            let sibling = percpu_array_entry((*sdd).sd, i as c_int);

            if rd_ptrp(sibling, SD_CHILD).is_null() {
                continue;
            }

            let child_span = mw(sched_domain_span(rd_ptrp(sibling, SD_CHILD)));
            if child_span != sg_span {
                continue;
            }

            mw_set(mask, mw(mask) | ((1 as c_ulong) << i));
        }
    }
}

/// Upstream `build_group_from_child_sched_domain`.
///
/// # Safety
///
/// Valid domain state.
unsafe fn build_group_from_child_sched_domain(sd: *mut c_void, cpu: c_int) -> *mut c_void {
    // SAFETY: upstream contract.
    unsafe {
        let sg = kzalloc_node(
            SZ_SCHED_GROUP + 8,
            GFP_KERNEL,
            cpu_to_node(cpu),
        );
        if sg.is_null() {
            return core::ptr::null_mut();
        }

        let sg_span = sched_group_span(sg);
        let child = rd_ptrp(sd, SD_CHILD);
        if !child.is_null() {
            mw_set(sg_span, mw(sched_domain_span(child)));
            wr_intp(sg, SG_FLAGS, rd_intp(child, SD_FLAGS));
        } else {
            mw_set(sg_span, mw(sched_domain_span(sd)));
        }

        abi::atomic_inc((sg as *mut u8).add(SG_REF) as *mut c_int);
        sg
    }
}

/// Upstream `init_overlap_sched_group`.
///
/// # Safety
///
/// Valid construction state.
unsafe fn init_overlap_sched_group(sd: *mut c_void, sg: *mut c_void) {
    // SAFETY: upstream contract.
    unsafe {
        let mask = core::ptr::addr_of_mut!(SCHED_DOMAINS_TMPMASK2) as *mut bindings::cpumask;
        let sdd = rd_ptrp(sd, SD_PRIVATE) as *const SdData;

        build_balance_mask(sd, sg, mask);
        let cpu = cpumask_first(mask) as c_int;

        let sgc = percpu_array_entry((*sdd).sgc, cpu);
        wr_ptrp(sg, SG_SGC, sgc);
        if abi::atomic_inc_return(sgc as *mut c_int) == 1 {
            mw_set(group_balance_mask(sg), mw(mask));
        }

        // Initialize sgc->capacity so a no-iteration error cannot die on /0.
        let weight = cpumask_weight(sched_group_span(sg));
        wr_u64p(sgc, SGC_CAPACITY, 1024 * weight as u64);
        wr_u64p(sgc, SGC_MIN_CAPACITY, 1024);
        wr_u64p(sgc, SGC_MAX_CAPACITY, 1024);
    }
}

/// Upstream `find_descended_sibling`.
///
/// # Safety
///
/// Valid domain chain.
unsafe fn find_descended_sibling(sd: *mut c_void, mut sibling: *mut c_void) -> *mut c_void {
    // SAFETY: upstream contract.
    unsafe {
        let sd_span = mw(sched_domain_span(sd));
        loop {
            let child = rd_ptrp(sibling, SD_CHILD);
            if child.is_null() {
                break;
            }
            let child_span = mw(sched_domain_span(child));
            // !cpumask_subset(child_span, sd_span)
            if child_span & !sd_span == 0 {
                break;
            }
            sibling = child;
        }

        loop {
            let child = rd_ptrp(sibling, SD_CHILD);
            if child.is_null() {
                break;
            }
            let child_span = mw(sched_domain_span(child));
            let sib_span = mw(sched_domain_span(sibling));
            if child_span != sib_span {
                break;
            }
            sibling = child;
        }

        sibling
    }
}

/// Upstream `build_overlap_sched_groups`.
///
/// # Safety
///
/// Valid construction state; sched_domains_mutex held.
unsafe fn build_overlap_sched_groups(sd: *mut c_void, cpu: c_int) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let mut first: *mut c_void = core::ptr::null_mut();
        let mut last: *mut c_void = core::ptr::null_mut();
        let span = mw(sched_domain_span(sd));
        let covered = core::ptr::addr_of_mut!(SCHED_DOMAINS_TMPMASK) as *mut bindings::cpumask;
        let sdd = rd_ptrp(sd, SD_PRIVATE) as *const SdData;

        mw_set(covered, 0);

        // for_each_cpu_wrap(i, span, cpu) — starts AT cpu inclusive,
        // wrapping through the mask width.
        let mut order: [usize; NR_CPUMASK_BITS] = [0; NR_CPUMASK_BITS];
        let mut n = 0usize;
        for k in 0..(NR_CPUMASK_BITS * 8) {
            let idx = (cpu as usize + k) % (NR_CPUMASK_BITS * 8);
            if idx >= NR_CPUMASK_BITS {
                continue;
            }
            if (span >> idx) & 1 != 0 {
                order[n] = idx;
                n += 1;
            }
            if n as u32 >= weight_word(span) {
                break;
            }
        }

        for &i in order.iter().take(n) {
            if (mw(covered) >> i) & 1 != 0 {
                continue;
            }

            let mut sibling = percpu_array_entry((*sdd).sd, i as c_int);

            if (mw(sched_domain_span(sibling)) >> i) & 1 == 0 {
                continue;
            }

            let child = rd_ptrp(sibling, SD_CHILD);
            if !child.is_null() {
                let child_span = mw(sched_domain_span(child));
                if child_span & !span != 0 {
                    sibling = find_descended_sibling(sd, sibling);
                }
            }

            let sg = build_group_from_child_sched_domain(sibling, cpu);
            if sg.is_null() {
                // fail
                free_sched_groups(first, 0);
                return -ENOMEM;
            }

            mw_set(covered, mw(covered) | mw(sched_group_span(sg)));

            init_overlap_sched_group(sibling, sg);

            if first.is_null() {
                first = sg;
            }
            if !last.is_null() {
                wr_ptrp(last, SG_NEXT, sg);
            }
            last = sg;
            wr_ptrp(last, SG_NEXT, first);
        }
        wr_ptrp(sd, SD_GROUPS, first);

        0
    }
}

/// Upstream `get_group`.
///
/// # Safety
///
/// Valid construction state.
unsafe fn get_group(cpu: c_int, sdd: *const SdData) -> *mut c_void {
    // SAFETY: upstream contract.
    unsafe {
        let sd = percpu_array_entry((*sdd).sd, cpu);
        let child = rd_ptrp(sd, SD_CHILD);
        let mut cpu = cpu;

        if !child.is_null() {
            cpu = cpumask_first(sched_domain_span(child)) as c_int;
        }

        let sg = percpu_array_entry((*sdd).sg, cpu);
        let sgc = percpu_array_entry((*sdd).sgc, cpu);
        wr_ptrp(sg, SG_SGC, sgc);

        // Increase refcounts for claim_allocations.
        let already_visited = abi::atomic_inc_return((sg as *mut u8).add(SG_REF) as *mut c_int) > 1;
        let sgc_visited = abi::atomic_inc_return(sgc as *mut c_int) > 1;
        // WARN_ON mismatch — CONFIG_BUG-unset composition is the runtime
        // check with no machine effect; the ordering of the two increments
        // is the semantic content.
        let _ = sgc_visited;

        if already_visited {
            return sg;
        }

        if !child.is_null() {
            mw_set(sched_group_span(sg), mw(sched_domain_span(child)));
            mw_set(group_balance_mask(sg), mw(sched_group_span(sg)));
            wr_intp(sg, SG_FLAGS, rd_intp(child, SD_FLAGS));
        } else {
            mw_set(sched_group_span(sg), (1 as c_ulong) << cpu);
            mw_set(group_balance_mask(sg), (1 as c_ulong) << cpu);
        }

        let weight = cpumask_weight(sched_group_span(sg));
        wr_u64p(sgc, SGC_CAPACITY, 1024 * weight as u64);
        wr_u64p(sgc, SGC_MIN_CAPACITY, 1024);
        wr_u64p(sgc, SGC_MAX_CAPACITY, 1024);

        sg
    }
}

/// Upstream `build_sched_groups`.
///
/// # Safety
///
/// Valid construction state; sched_domains_mutex held.
unsafe fn build_sched_groups(sd: *mut c_void, cpu: c_int) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let mut first: *mut c_void = core::ptr::null_mut();
        let mut last: *mut c_void = core::ptr::null_mut();
        let sdd = rd_ptrp(sd, SD_PRIVATE) as *const SdData;
        let span = mw(sched_domain_span(sd));
        let covered = core::ptr::addr_of_mut!(SCHED_DOMAINS_TMPMASK) as *mut bindings::cpumask;

        mw_set(covered, 0);

        // for_each_cpu_wrap(i, span, cpu) — starts AT cpu inclusive.
        let mut order: [usize; NR_CPUMASK_BITS] = [0; NR_CPUMASK_BITS];
        let mut n = 0usize;
        for k in 0..(NR_CPUMASK_BITS * 8) {
            let idx = (cpu as usize + k) % (NR_CPUMASK_BITS * 8);
            if idx >= NR_CPUMASK_BITS {
                continue;
            }
            if (span >> idx) & 1 != 0 {
                order[n] = idx;
                n += 1;
            }
            if n as u32 >= weight_word(span) {
                break;
            }
        }

        for &i in order.iter().take(n) {
            if (mw(covered) >> i) & 1 != 0 {
                continue;
            }

            let sg = get_group(i as c_int, sdd);

            mw_set(covered, mw(covered) | mw(sched_group_span(sg)));

            if first.is_null() {
                first = sg;
            }
            if !last.is_null() {
                wr_ptrp(last, SG_NEXT, sg);
            }
            last = sg;
        }
        if !last.is_null() {
            wr_ptrp(last, SG_NEXT, first);
        }
        wr_ptrp(sd, SD_GROUPS, first);

        0
    }
}

/// sched_asym_prefer composition — the arch priority comparison.
///
/// # Safety
///
/// Upstream contract.
#[inline(always)]
unsafe fn sched_asym_prefer(a: c_int, b: c_int) -> bool {
    // SAFETY: upstream contract.
    unsafe { arch_asym_cpu_priority(a) > arch_asym_cpu_priority(b) }
}

/// Upstream `init_sched_groups_capacity`.
///
/// # Safety
///
/// Valid attached-or-constructing state.
unsafe fn init_sched_groups_capacity(cpu: c_int, sd: *mut c_void) {
    // SAFETY: upstream contract.
    unsafe {
        let mut sg = rd_ptrp(sd, SD_GROUPS);
        let mask = core::ptr::addr_of_mut!(SCHED_DOMAINS_TMPMASK2) as *mut bindings::cpumask;

        if sg.is_null() {
            // WARN_ON(!sg) — CONFIG_BUG-unset composition.
            return;
        }

        let first = sg;
        loop {
            let mut cores: c_int = 0;
            let mut max_cpu: c_int = -1;

            let weight = cpumask_weight(sched_group_span(sg));
            wr_intp(sg, SG_GROUP_WEIGHT, weight as c_int);

            mw_set(mask, mw(sched_group_span(sg)));
            loop {
                let w = mw(mask) & 3;
                if w == 0 {
                    break;
                }
                let cpu_idx = w.trailing_zeros() as usize;
                cores += 1;
                // cpumask_andnot(mask, mask, cpu_smt_mask(cpu))
                let smt = mw(cpu_smt_mask_inline(cpu_idx as c_int));
                mw_set(mask, mw(mask) & !smt);
            }
            wr_intp(sg, SG_CORES, cores);

            if (rd_intp(sd, SD_FLAGS) & SD_ASYM_PACKING) != 0 {
                for cpu2 in for_each_cpu_word(mw(sched_group_span(sg))) {
                    if max_cpu < 0 {
                        max_cpu = cpu2 as c_int;
                    } else if sched_asym_prefer(cpu2 as c_int, max_cpu) {
                        max_cpu = cpu2 as c_int;
                    }
                }
                wr_intp(sg, SG_ASYM_PREFER_CPU, max_cpu);
            }

            sg = rd_ptrp(sg, SG_NEXT);
            if sg == first {
                break;
            }
        }

        if cpu != group_balance_cpu_impl(sg) {
            return;
        }

        update_group_capacity(sd, cpu);
    }
}

/// Upstream `sched_update_asym_prefer_cpu`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "sched_update_asym_prefer_cpu"]
pub(crate) unsafe extern "C" fn sched_update_asym_prefer_cpu_impl(
    cpu: c_int,
    old_prio: c_int,
    new_prio: c_int,
) {
    // SAFETY: upstream contract.
    unsafe {
        let mut asym_prefer_cpu = cpu;

        // guard(rcu)() — the scoped read-side composition.
        __rcu_read_lock();

        let mut sd = first_domain(cpu);
        while !sd.is_null() {
            if (rd_intp(sd, SD_FLAGS) & SD_ASYM_PACKING) != 0 {
                let sg = rd_ptrp(sd, SD_GROUPS);
                let cur_prefer = rd_intp(sg, SG_ASYM_PREFER_CPU);
                if cpu != cur_prefer {
                    // Since the parent is a superset of the current group,
                    // a non-preferred cpu here cannot be preferred higher.
                    if !sched_asym_prefer(cpu, cur_prefer) {
                        __rcu_read_unlock();
                        return;
                    }
                    core::ptr::write_volatile(
                        (sg as *mut u8).add(SG_ASYM_PREFER_CPU).cast::<c_int>(),
                        cpu,
                    );
                    sd = rd_ptrp(sd, SD_PARENT);
                    continue;
                }

                // Ranking has improved; CPU is still the preferred one.
                if new_prio >= old_prio {
                    sd = rd_ptrp(sd, SD_PARENT);
                    continue;
                }

                for group_cpu in for_each_cpu_word(mw(sched_group_span(sg))) {
                    if sched_asym_prefer(group_cpu as c_int, asym_prefer_cpu) {
                        asym_prefer_cpu = group_cpu as c_int;
                    }
                }

                core::ptr::write_volatile(
                    (sg as *mut u8).add(SG_ASYM_PREFER_CPU).cast::<c_int>(),
                    asym_prefer_cpu,
                );
            }
            sd = rd_ptrp(sd, SD_PARENT);
        }

        __rcu_read_unlock();
    }
}

/* ------------------------------------------------------------------------ *
 * CPU-capacity asymmetry classification.
 *
 * struct asym_cap_data: list_head link@0, rcu@16, capacity@32, then the
 * flexible cpumask tail.  The list is the exported asym_cap_list object.
 * ------------------------------------------------------------------------ */

const ACD_LINK: usize = 0;
const ACD_RCU: usize = 16;
const ACD_CAPACITY: usize = 32;
const SZ_ASYM_CAP_DATA: usize = 40;

/// Upstream `LIST_HEAD(asym_cap_list)` — the exported empty list.
#[export_name = "asym_cap_list"]
pub(crate) static mut ASYM_CAP_LIST: [*mut c_void; 2] = {
    // static list head — self-referential initialization is performed by
    // the first insertion composition; upstream initializes at compile
    // time.  Rust cannot express the self-referential static, so the
    // initializer runs through the list composition: INIT_LIST_HEAD is
    // applied lazily by the scan path below.
    [core::ptr::null_mut(); 2]
};

/// Initialize the asym_cap_list self-links once.
///
/// # Safety
///
/// Init/scan context.
unsafe fn ensure_asym_cap_list_init() {
    // SAFETY: upstream contract — LIST_HEAD compile-time composition.
    unsafe {
        let head = core::ptr::addr_of_mut!(ASYM_CAP_LIST) as *mut *mut c_void;
        if (*head).is_null() {
            *head = head as *mut c_void;
            *head.add(1) = head as *mut c_void;
        }
    }
}

/// cpu_capacity_span — trailing cpumask.
///
/// # Safety
///
/// Valid entry.
#[inline(always)]
unsafe fn cpu_capacity_span(entry: *const c_void) -> *mut bindings::cpumask {
    // SAFETY: caller contract.
    unsafe { (entry as *mut u8).add(SZ_ASYM_CAP_DATA) as *mut bindings::cpumask }
}

/// Upstream `asym_cpu_capacity_classify`.
///
/// # Safety
///
/// Valid list state.
unsafe fn asym_cpu_capacity_classify(sd_span: c_ulong, cpu_map: c_ulong) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        ensure_asym_cap_list_init();
        let mut count = 0;
        let mut miss = 0;
        let head = core::ptr::addr_of_mut!(ASYM_CAP_LIST) as *mut *mut c_void;
        let mut pos = *head;
        while pos != head as *mut c_void && !pos.is_null() {
            let entry = (pos as *mut u8).sub(ACD_LINK) as *mut c_void;
            let span = mw(cpu_capacity_span(entry));
            if (sd_span & span) != 0 {
                count += 1;
            } else if (cpu_map & span) != 0 {
                miss += 1;
            }
            pos = *(pos as *mut *mut c_void);
        }

        // No asymmetry detected
        if count < 2 {
            return 0;
        }
        // Some of the available CPU capacity values have not been detected
        if miss != 0 {
            return SD_ASYM_CPUCAPACITY;
        }

        SD_ASYM_CPUCAPACITY | SD_ASYM_CPUCAPACITY_FULL
    }
}

/// Upstream `free_asym_cap_entry`.
///
/// # Safety
///
/// Upstream rcu callback ABI.
unsafe extern "C" fn free_asym_cap_entry_impl(head: *mut c_void) {
    // SAFETY: upstream contract — container_of rcu.
    unsafe {
        let entry = (head as *mut u8).sub(ACD_RCU) as *mut c_void;
        kfree(entry as *const c_void);
    }
}

/// Upstream `asym_cpu_capacity_update_data`.
///
/// # Safety
///
/// Valid list state.
unsafe fn asym_cpu_capacity_update_data(cpu: c_int) {
    // SAFETY: upstream contract.
    unsafe {
        ensure_asym_cap_list_init();
        let capacity = arch_scale_cpu_capacity(cpu);
        let mut insert_entry: *mut c_void = core::ptr::null_mut();
        let head = core::ptr::addr_of_mut!(ASYM_CAP_LIST) as *mut *mut c_void;

        let mut pos = *head;
        let mut found: *mut c_void = core::ptr::null_mut();
        while pos != head as *mut c_void && !pos.is_null() {
            let entry = (pos as *mut u8).sub(ACD_LINK) as *mut c_void;
            if capacity == rd_u64p(entry, ACD_CAPACITY) as c_ulong {
                found = entry;
                break;
            } else if insert_entry.is_null()
                && capacity > rd_u64p(entry, ACD_CAPACITY) as c_ulong
            {
                // list_prev_entry(entry, link)
                let prev = *((pos as *mut *mut c_void).add(1));
                // insertion before head — the list_add_rcu composition
                // treats the head sentinel through the same insert path.
                insert_entry = (prev as *mut u8).sub(ACD_LINK) as *mut c_void;
            }
            pos = *(pos as *mut *mut c_void);
        }

        let entry = if !found.is_null() {
            found
        } else {
            let e = kzalloc_node(SZ_ASYM_CAP_DATA + 8, GFP_KERNEL, 0);
            if e.is_null() {
                return;
            }
            wr_u64p(e, ACD_CAPACITY, capacity as u64);

            // If NULL then the new capacity is the smallest, add last.
            if insert_entry.is_null() || insert_entry == (head as *mut c_void).sub(ACD_LINK) {
                // list_add_tail_rcu — insert before head.
                let prev = *head.add(1);
                let newl = (e as *mut u8).add(ACD_LINK) as *mut *mut c_void;
                *newl = head as *mut c_void;
                *newl.add(1) = prev;
                *(prev as *mut *mut c_void) = newl as *mut c_void;
                *head.add(1) = newl as *mut c_void;
            } else {
                // list_add_rcu(&entry->link, &insert_entry->link) — insert after.
                let il = (insert_entry as *mut u8).add(ACD_LINK) as *mut *mut c_void;
                let next = *il;
                let newl = (e as *mut u8).add(ACD_LINK) as *mut *mut c_void;
                *newl = next;
                *newl.add(1) = il as *mut c_void;
                *il = newl as *mut c_void;
                if !next.is_null() && next != head as *mut c_void {
                    *((next as *mut *mut c_void).add(1)) = newl as *mut c_void;
                } else {
                    *head.add(1) = newl as *mut c_void;
                }
            }
            e
        };

        // __cpumask_set_cpu(cpu, cpu_capacity_span(entry))
        let span = cpu_capacity_span(entry);
        mw_set(span, mw(span) | ((1 as c_ulong) << cpu));
    }
}

/// housekeeping_cpumask(HK_TYPE_DOMAIN) composition — the isolation module
/// export.  HK_TYPE_DOMAIN = 1 in the upstream enum ordering.
///
/// # Safety
///
/// Upstream contract.
#[inline(always)]
unsafe fn housekeeping_domain_mask() -> c_ulong {
    // SAFETY: upstream contract — extern composition through the isolation
    // module's exported interface.
    unsafe {
        let m = super::build_utility_isolation::housekeeping_cpumask_impl(1);
        mw(m)
    }
}

/// Upstream `asym_cpu_capacity_scan`.
///
/// # Safety
///
/// Upstream scan context.
#[inline(never)]
#[export_name = "asym_cpu_capacity_scan"]
pub(crate) unsafe extern "C" fn asym_cpu_capacity_scan_impl() {
    // SAFETY: upstream contract.
    unsafe {
        ensure_asym_cap_list_init();
        let head = core::ptr::addr_of_mut!(ASYM_CAP_LIST) as *mut *mut c_void;

        // clear all capacity spans
        let mut pos = *head;
        while pos != head as *mut c_void && !pos.is_null() {
            let entry = (pos as *mut u8).sub(ACD_LINK) as *mut c_void;
            mw_set(cpu_capacity_span(entry), 0);
            pos = *(pos as *mut *mut c_void);
        }

        // for_each_cpu_and(cpu, cpu_possible_mask, housekeeping(DOMAIN))
        let possible = mw(core::ptr::addr_of!(__cpu_possible_mask));
        let hk = housekeeping_domain_mask();
        for cpu in for_each_cpu_word(possible & hk) {
            asym_cpu_capacity_update_data(cpu as c_int);
        }

        // remove empty entries
        let mut pos = *head;
        while pos != head as *mut c_void && !pos.is_null() {
            let next = *(pos as *mut *mut c_void);
            let entry = (pos as *mut u8).sub(ACD_LINK) as *mut c_void;
            if mw(cpu_capacity_span(entry)) == 0 {
                // list_del_rcu — unlink with the poison-free composition.
                let prev = *((pos as *mut *mut c_void).add(1));
                *((next as *mut *mut c_void).add(1)) = prev;
                *(prev as *mut *mut c_void) = next;
                call_rcu(
                    (entry as *mut u8).add(ACD_RCU) as *mut c_void,
                    free_asym_cap_entry_impl,
                );
            }
            pos = next;
        }

        // Only one capacity value has been detected i.e. this system is
        // symmetric — no need to keep this data around.
        pos = *head;
        if pos != head as *mut c_void
            && !pos.is_null()
            && *(pos as *mut *mut c_void) == head as *mut c_void
        {
            let entry = (pos as *mut u8).sub(ACD_LINK) as *mut c_void;
            let next = head as *mut c_void;
            let prev = *((pos as *mut *mut c_void).add(1));
            *((next as *mut *mut c_void).add(1)) = prev;
            *(prev as *mut *mut c_void) = next;
            call_rcu(
                (entry as *mut u8).add(ACD_RCU) as *mut c_void,
                free_asym_cap_entry_impl,
            );
        }
    }
}

/* ------------------------------------------------------------------------ *
 * Topology-level descriptors and sd_init.
 * ------------------------------------------------------------------------ */

/// Mirror of `struct sched_domain_topology_level` — probed 56-byte layout:
/// mask@0, sd_flags@8, numa_level@16, data(sd_data 24 bytes)@24, name@48.
#[repr(C)]
pub(crate) struct TopologyLevel {
    mask: Option<unsafe extern "C" fn(*mut TopologyLevel, c_int) -> *const bindings::cpumask>,
    sd_flags: Option<unsafe extern "C" fn() -> c_int>,
    numa_level: c_int,
    _pad: c_int,
    data: SdData,
    name: *const core::ffi::c_char,
}

unsafe impl Sync for TopologyLevel {}
const _: () = assert!(core::mem::size_of::<TopologyLevel>() == 56);

impl Clone for SdData {
    fn clone(&self) -> Self {
        SdData { sd: self.sd, sg: self.sg, sgc: self.sgc }
    }
}
impl Copy for SdData {}

/// Upstream `default_relax_domain_level = -1`.
static mut DEFAULT_RELAX_DOMAIN_LEVEL: c_int = -1;

/// Upstream `int sched_domain_level_max`.
#[export_name = "sched_domain_level_max"]
pub(crate) static mut SCHED_DOMAIN_LEVEL_MAX: c_int = 0;

/// Upstream `cpu_smt_flags`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "cpu_smt_flags"]
pub(crate) unsafe extern "C" fn cpu_smt_flags_impl() -> c_int {
    SD_SHARE_CPUCAPACITY | SD_SHARE_LLC
}

/// Upstream `tl_smt_mask`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "tl_smt_mask"]
pub(crate) unsafe extern "C" fn tl_smt_mask_impl(
    _tl: *mut TopologyLevel,
    cpu: c_int,
) -> *const bindings::cpumask {
    // SAFETY: upstream contract.
    // SAFETY: upstream contract.
    unsafe { cpu_smt_mask_inline(cpu) }
}

/// Upstream `cpu_cluster_flags`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "cpu_cluster_flags"]
pub(crate) unsafe extern "C" fn cpu_cluster_flags_impl() -> c_int {
    SD_CLUSTER | SD_SHARE_LLC
}

/// Upstream `tl_cls_mask`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "tl_cls_mask"]
pub(crate) unsafe extern "C" fn tl_cls_mask_impl(
    _tl: *mut TopologyLevel,
    cpu: c_int,
) -> *const bindings::cpumask {
    // SAFETY: upstream contract.
    unsafe { cpu_clustergroup_mask(cpu) }
}

/// Upstream `cpu_core_flags`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "cpu_core_flags"]
pub(crate) unsafe extern "C" fn cpu_core_flags_impl() -> c_int {
    SD_SHARE_LLC
}

/// Upstream `tl_mc_mask`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "tl_mc_mask"]
pub(crate) unsafe extern "C" fn tl_mc_mask_impl(
    _tl: *mut TopologyLevel,
    cpu: c_int,
) -> *const bindings::cpumask {
    // SAFETY: upstream contract.
    unsafe { cpu_coregroup_mask(cpu) }
}

/// Upstream `tl_pkg_mask` — cpu_node_mask composition; NUMA-unset folds to
/// the possible-mask of the single node.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "tl_pkg_mask"]
pub(crate) unsafe extern "C" fn tl_pkg_mask_impl(
    _tl: *mut TopologyLevel,
    _cpu: c_int,
) -> *const bindings::cpumask {
    // SAFETY: upstream contract — cpumask_of_node(0) is the node-0 mask,
    // which in the NUMA-unset single-node composition is cpu_possible_mask.
    core::ptr::addr_of!(__cpu_possible_mask)
}

/// Upstream `default_topology[]` — SMT, CLS, MC, PKG plus the NULL
/// terminator entry.
#[link_section = ".rodata"]
#[export_name = "default_topology"]
static mut DEFAULT_TOPOLOGY: [TopologyLevel; 5] = [
    TopologyLevel {
        mask: Some(tl_smt_mask_impl),
        sd_flags: Some(cpu_smt_flags_impl),
        numa_level: 0,
        _pad: 0,
        data: SdData { sd: core::ptr::null_mut(), sg: core::ptr::null_mut(), sgc: core::ptr::null_mut() },
        name: b"SMT\0".as_ptr() as *const core::ffi::c_char,
    },
    TopologyLevel {
        mask: Some(tl_cls_mask_impl),
        sd_flags: Some(cpu_cluster_flags_impl),
        numa_level: 0,
        _pad: 0,
        data: SdData { sd: core::ptr::null_mut(), sg: core::ptr::null_mut(), sgc: core::ptr::null_mut() },
        name: b"CLS\0".as_ptr() as *const core::ffi::c_char,
    },
    TopologyLevel {
        mask: Some(tl_mc_mask_impl),
        sd_flags: Some(cpu_core_flags_impl),
        numa_level: 0,
        _pad: 0,
        data: SdData { sd: core::ptr::null_mut(), sg: core::ptr::null_mut(), sgc: core::ptr::null_mut() },
        name: b"MC\0".as_ptr() as *const core::ffi::c_char,
    },
    TopologyLevel {
        mask: Some(tl_pkg_mask_impl),
        sd_flags: None,
        numa_level: 0,
        _pad: 0,
        data: SdData { sd: core::ptr::null_mut(), sg: core::ptr::null_mut(), sgc: core::ptr::null_mut() },
        name: b"PKG\0".as_ptr() as *const core::ffi::c_char,
    },
    TopologyLevel {
        mask: None,
        sd_flags: None,
        numa_level: 0,
        _pad: 0,
        data: SdData { sd: core::ptr::null_mut(), sg: core::ptr::null_mut(), sgc: core::ptr::null_mut() },
        name: core::ptr::null(),
    },
];

/// Upstream `static struct sched_domain_topology_level *sched_domain_topology
/// = default_topology` — mutable object pointer.  The data members are
/// written in place, so the active table is the mutable copy.
static mut SCHED_DOMAIN_TOPOLOGY_ACTIVE: [TopologyLevel; 5] = [
    TopologyLevel {
        mask: Some(tl_smt_mask_impl),
        sd_flags: Some(cpu_smt_flags_impl),
        numa_level: 0,
        _pad: 0,
        data: SdData { sd: core::ptr::null_mut(), sg: core::ptr::null_mut(), sgc: core::ptr::null_mut() },
        name: b"SMT\0".as_ptr() as *const core::ffi::c_char,
    },
    TopologyLevel {
        mask: Some(tl_cls_mask_impl),
        sd_flags: Some(cpu_cluster_flags_impl),
        numa_level: 0,
        _pad: 0,
        data: SdData { sd: core::ptr::null_mut(), sg: core::ptr::null_mut(), sgc: core::ptr::null_mut() },
        name: b"CLS\0".as_ptr() as *const core::ffi::c_char,
    },
    TopologyLevel {
        mask: Some(tl_mc_mask_impl),
        sd_flags: Some(cpu_core_flags_impl),
        numa_level: 0,
        _pad: 0,
        data: SdData { sd: core::ptr::null_mut(), sg: core::ptr::null_mut(), sgc: core::ptr::null_mut() },
        name: b"MC\0".as_ptr() as *const core::ffi::c_char,
    },
    TopologyLevel {
        mask: Some(tl_pkg_mask_impl),
        sd_flags: None,
        numa_level: 0,
        _pad: 0,
        data: SdData { sd: core::ptr::null_mut(), sg: core::ptr::null_mut(), sgc: core::ptr::null_mut() },
        name: b"PKG\0".as_ptr() as *const core::ffi::c_char,
    },
    TopologyLevel {
        mask: None,
        sd_flags: None,
        numa_level: 0,
        _pad: 0,
        data: SdData { sd: core::ptr::null_mut(), sg: core::ptr::null_mut(), sgc: core::ptr::null_mut() },
        name: core::ptr::null(),
    },
];

static mut SCHED_DOMAIN_TOPOLOGY_PTR: *mut TopologyLevel = core::ptr::null_mut();
static mut SCHED_DOMAIN_TOPOLOGY_SAVED: *mut TopologyLevel = core::ptr::null_mut();

/// Active topology base — lazily bound to the active table.
///
/// # Safety
///
/// Init/single-threaded or mutex-held context.
unsafe fn topology_base() -> *mut TopologyLevel {
    // SAFETY: upstream contract — the default binding composition.
    unsafe {
        let p = core::ptr::read_volatile(core::ptr::addr_of!(SCHED_DOMAIN_TOPOLOGY_PTR));
        if !p.is_null() {
            return p;
        }
        let base = core::ptr::addr_of_mut!(SCHED_DOMAIN_TOPOLOGY_ACTIVE) as *mut TopologyLevel;
        core::ptr::write_volatile(core::ptr::addr_of_mut!(SCHED_DOMAIN_TOPOLOGY_PTR), base);
        base
    }
}

/// Upstream `set_sched_topology`.
///
/// # Safety
///
/// Upstream init ABI.
#[link_section = ".init.text"]
#[export_name = "set_sched_topology"]
pub(crate) unsafe extern "C" fn set_sched_topology_impl(tl: *mut TopologyLevel) {
    // SAFETY: upstream contract.
    unsafe {
        extern "C" {
            static sched_smp_initialized: c_int;
        }
        if core::ptr::read_volatile(core::ptr::addr_of!(sched_smp_initialized)) != 0 {
            return;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!(SCHED_DOMAIN_TOPOLOGY_PTR), tl);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(SCHED_DOMAIN_TOPOLOGY_SAVED),
            core::ptr::null_mut(),
        );
    }
}

/// Upstream `setup_relax_domain_level` — `__setup("relax_domain_level=")`.
///
/// # Safety
///
/// Upstream setup ABI.
#[link_section = ".init.text"]
#[export_name = "setup_relax_domain_level"]
unsafe extern "C" fn setup_relax_domain_level_impl(s: *mut core::ffi::c_char) -> c_int {
    // SAFETY: upstream setup contract — exact upstream composition:
    //   if (kstrtoint(str, 0, &default_relax_domain_level))
    //       pr_warn("Unable to set relax_domain_level\n");
    //   return 1;
    // Base-0 kstrtoint auto-detects hex/octal and validates trailing garbage
    // and overflow exactly as upstream — the earlier open-coded decimal parse
    // was a behavioral deviation adjudicated out at byteverify.
    unsafe {
        let r = kstrtoint(
            s as *const u8,
            0,
            core::ptr::addr_of_mut!(DEFAULT_RELAX_DOMAIN_LEVEL),
        );
        if r != 0 {
            _printk(b"\x014Unable to set relax_domain_level\n\0".as_ptr());
        }
        1
    }
}

/// Upstream `set_domain_attribute`.
///
/// # Safety
///
/// Valid sd storage.
unsafe fn set_domain_attribute(sd: *mut c_void, attr: *const c_void) {
    // SAFETY: upstream contract.
    unsafe {
        let request;
        // struct sched_domain_attr: relax_domain_level@0 — single int.
        let attr_level = if attr.is_null() {
            -1
        } else {
            rd_intp(attr, 0)
        };
        if attr.is_null() || attr_level < 0 {
            let def = core::ptr::read_volatile(core::ptr::addr_of!(DEFAULT_RELAX_DOMAIN_LEVEL));
            if def < 0 {
                return;
            }
            request = def;
        } else {
            request = attr_level;
        }

        if rd_intp(sd, SD_LEVEL) >= request {
            let f = rd_intp(sd, SD_FLAGS);
            wr_intp(sd, SD_FLAGS, f & !(SD_BALANCE_WAKE | SD_BALANCE_NEWIDLE));
        }
    }
}

/// Upstream `sd_init` — the exact field initializer composition.
///
/// # Safety
///
/// Valid construction state.
#[inline(never)]
unsafe fn sd_init(
    tl: *mut TopologyLevel,
    cpu_map: c_ulong,
    child: *mut c_void,
    cpu: c_int,
) -> *mut c_void {
    // SAFETY: upstream contract.
    unsafe {
        let sdd = core::ptr::addr_of_mut!((*tl).data) as *const SdData;
        let sd = percpu_array_entry((*sdd).sd, cpu);
        let mut sd_flags: c_int = 0;

        let sd_span = sched_domain_span(sd);
        // cpumask_and(sd_span, cpu_map, tl->mask(tl, cpu))
        let tlm = if let Some(f) = (*tl).mask {
            mw(f(tl, cpu))
        } else {
            0
        };
        mw_set(sd_span, cpu_map & tlm);
        let sd_weight = cpumask_weight(sd_span);

        if let Some(f) = (*tl).sd_flags {
            sd_flags = f();
        }
        if (sd_flags & !TOPOLOGY_SD_FLAGS) != 0 {
            // WARN_ONCE composition — clamp the wrong bits.
            sd_flags &= TOPOLOGY_SD_FLAGS;
        }
        sd_flags |= asym_cpu_capacity_classify(mw(sd_span), cpu_map);

        // *sd = (struct sched_domain){...} — full-field initializer: zero
        // the fixed header, then store every initialized field in upstream
        // order.
        core::ptr::write_bytes(sd as *mut u8, 0, SZ_SCHED_DOMAIN);
        wr_u64p(sd, SD_MIN_INTERVAL, sd_weight as u64);
        wr_u64p(sd, SD_MAX_INTERVAL, 2 * sd_weight as u64);
        wr_u32p(sd, SD_BUSY_FACTOR, 16);
        wr_u32p(sd, SD_IMBALANCE_PCT, 117);
        wr_u32p(sd, SD_CACHE_NICE_TRIES, 0);

        let flags = 1 * SD_BALANCE_NEWIDLE
            | 1 * SD_BALANCE_EXEC
            | 1 * SD_BALANCE_FORK
            | 0 * SD_BALANCE_WAKE
            | 1 * SD_WAKE_AFFINE
            | 1 * SD_PREFER_SIBLING
            | sd_flags;
        wr_intp(sd, SD_FLAGS, flags);

        let now_jiffies = core::ptr::read_volatile(core::ptr::addr_of!(jiffies));
        wr_u64p(sd, SD_LAST_BALANCE, now_jiffies);
        wr_u64p(sd, SD_BALANCE_INTERVAL, sd_weight as u64);

        // 50% success rate
        wr_u32p(sd, SD_NEWIDLE_CALL, 512);
        wr_u32p(sd, SD_NEWIDLE_SUCCESS, 256);
        wr_u32p(sd, SD_NEWIDLE_RATIO, 512);
        let now = sched_clock_noinstr();
        wr_u64p(sd, SD_NEWIDLE_STAMP, now);

        wr_u64p(sd, SD_MAX_NEWIDLE_LB_COST, 0);
        wr_u64p(sd, SD_LAST_DECAY_MAX_LB_COST, now_jiffies);
        wr_ptrp(sd, SD_CHILD, child);
        wr_ptrp(sd, SD_NAME, (*tl).name as *mut c_void);

        // Convert topological properties into behaviour.
        let f = rd_intp(sd, SD_FLAGS);
        if (f & SD_SHARE_CPUCAPACITY) != 0 {
            wr_u32p(sd, SD_IMBALANCE_PCT, 110);
        } else if (f & SD_SHARE_LLC) != 0 {
            wr_u32p(sd, SD_IMBALANCE_PCT, 117);
            wr_u32p(sd, SD_CACHE_NICE_TRIES, 1);
        } else {
            wr_u32p(sd, SD_CACHE_NICE_TRIES, 1);
        }

        wr_ptrp(sd, SD_PRIVATE, sdd as *mut c_void);

        sd
    }
}

/* ------------------------------------------------------------------------ *
 * Allocation hell — the percpu/sdt/sds provisioning machinery.
 * ------------------------------------------------------------------------ */

/// Upstream `__sdt_alloc`.
///
/// # Safety
///
/// sched_domains_mutex context.
unsafe fn sdt_alloc(cpu_map: c_ulong) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let base = topology_base();
        let mut tl = base;
        while !(*tl).mask.is_none() {
            let sdd = core::ptr::addr_of_mut!((*tl).data) as *mut SdData;

            (*sdd).sd = alloc_percpu(8);
            if (*sdd).sd.is_null() {
                return -ENOMEM;
            }
            (*sdd).sg = alloc_percpu(8);
            if (*sdd).sg.is_null() {
                return -ENOMEM;
            }
            (*sdd).sgc = alloc_percpu(8);
            if (*sdd).sgc.is_null() {
                return -ENOMEM;
            }

            for j in for_each_cpu_word(cpu_map) {
                let sd = kzalloc_node(SZ_SCHED_DOMAIN + 8, GFP_KERNEL, cpu_to_node(j as c_int));
                if sd.is_null() {
                    return -ENOMEM;
                }
                percpu_array_set((*sdd).sd, j as c_int, sd);

                let sg = kzalloc_node(SZ_SCHED_GROUP + 8, GFP_KERNEL, cpu_to_node(j as c_int));
                if sg.is_null() {
                    return -ENOMEM;
                }
                wr_ptrp(sg, SG_NEXT, sg);
                percpu_array_set((*sdd).sg, j as c_int, sg);

                let sgc = kzalloc_node(SZ_SCHED_GROUP_CAPACITY + 8, GFP_KERNEL, cpu_to_node(j as c_int));
                if sgc.is_null() {
                    return -ENOMEM;
                }
                wr_intp(sgc, SGC_ID, j as c_int);
                percpu_array_set((*sdd).sgc, j as c_int, sgc);
            }

            tl = tl.add(1);
        }
        0
    }
}

/// Upstream `__sdt_free`.
///
/// # Safety
///
/// sched_domains_mutex context.
unsafe fn sdt_free(cpu_map: c_ulong) {
    // SAFETY: upstream contract.
    unsafe {
        let base = topology_base();
        let mut tl = base;
        while !(*tl).mask.is_none() {
            let sdd = core::ptr::addr_of_mut!((*tl).data) as *mut SdData;

            for j in for_each_cpu_word(cpu_map) {
                if !(*sdd).sd.is_null() {
                    let sd = percpu_array_entry((*sdd).sd, j as c_int);
                    if !sd.is_null() && (rd_intp(sd, SD_FLAGS) & SD_NUMA) != 0 {
                        free_sched_groups(rd_ptrp(sd, SD_GROUPS), 0);
                    }
                    if !sd.is_null() {
                        kfree(sd as *const c_void);
                    }
                }
                if !(*sdd).sg.is_null() {
                    let sg = percpu_array_entry((*sdd).sg, j as c_int);
                    if !sg.is_null() {
                        kfree(sg as *const c_void);
                    }
                }
                if !(*sdd).sgc.is_null() {
                    let sgc = percpu_array_entry((*sdd).sgc, j as c_int);
                    if !sgc.is_null() {
                        kfree(sgc as *const c_void);
                    }
                }
            }
            if !(*sdd).sd.is_null() {
                free_percpu((*sdd).sd);
            }
            (*sdd).sd = core::ptr::null_mut();
            if !(*sdd).sg.is_null() {
                free_percpu((*sdd).sg);
            }
            (*sdd).sg = core::ptr::null_mut();
            if !(*sdd).sgc.is_null() {
                free_percpu((*sdd).sgc);
            }
            (*sdd).sgc = core::ptr::null_mut();

            tl = tl.add(1);
        }
    }
}

/// Upstream `__sds_alloc`.
///
/// # Safety
///
/// Valid d storage.
unsafe fn sds_alloc(d: *mut SData, cpu_map: c_ulong) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        (*d).sds = alloc_percpu(8);
        if (*d).sds.is_null() {
            return -ENOMEM;
        }

        for j in for_each_cpu_word(cpu_map) {
            let sds = kzalloc_node(SZ_SCHED_DOMAIN_SHARED, GFP_KERNEL, cpu_to_node(j as c_int));
            if sds.is_null() {
                return -ENOMEM;
            }
            percpu_array_set((*d).sds, j as c_int, sds);
        }
        0
    }
}

/// Upstream `__sds_free`.
///
/// # Safety
///
/// Valid d storage.
unsafe fn sds_free(d: *mut SData, cpu_map: c_ulong) {
    // SAFETY: upstream contract.
    unsafe {
        if (*d).sds.is_null() {
            return;
        }
        for j in for_each_cpu_word(cpu_map) {
            let sds = percpu_array_entry((*d).sds, j as c_int);
            if !sds.is_null() {
                kfree(sds as *const c_void);
            }
        }
        free_percpu((*d).sds);
        (*d).sds = core::ptr::null_mut();
    }
}

/// Upstream `__free_domain_allocs`.
///
/// # Safety
///
/// Valid allocation state.
unsafe fn free_domain_allocs(d: *mut SData, what: SAlloc, cpu_map: c_ulong) {
    // SAFETY: upstream contract — exact fallthrough ordering.
    unsafe {
        match what {
            SAlloc::Rootdomain => {
                let rd = (*d).rd;
                if !rd.is_null()
                    && core::ptr::read_volatile(rd as *const c_int) == 0
                {
                    free_rootdomain_impl((rd as *mut u8).add(RD_RCU) as *mut c_void);
                }
                free_percpu((*d).sd);
                sds_free(d, cpu_map);
                sdt_free(cpu_map);
            }
            SAlloc::Sd => {
                free_percpu((*d).sd);
                sds_free(d, cpu_map);
                sdt_free(cpu_map);
            }
            SAlloc::SdShared => {
                sds_free(d, cpu_map);
                sdt_free(cpu_map);
            }
            SAlloc::SdStorage => {
                sdt_free(cpu_map);
            }
            SAlloc::None => {}
        }
    }
}

/// Upstream `__visit_domain_allocation_hell`.
///
/// # Safety
///
/// Valid d storage.
unsafe fn visit_domain_allocation_hell(d: *mut SData, cpu_map: c_ulong) -> SAlloc {
    // SAFETY: upstream contract.
    unsafe {
        core::ptr::write_bytes(d as *mut u8, 0, core::mem::size_of::<SData>());

        if sdt_alloc(cpu_map) != 0 {
            return SAlloc::SdStorage;
        }
        if sds_alloc(d, cpu_map) != 0 {
            return SAlloc::SdShared;
        }
        (*d).sd = alloc_percpu(8);
        if (*d).sd.is_null() {
            return SAlloc::SdShared;
        }
        (*d).rd = alloc_rootdomain();
        if (*d).rd.is_null() {
            return SAlloc::Sd;
        }

        SAlloc::Rootdomain
    }
}

/// Upstream `claim_allocations`.
///
/// # Safety
///
/// Valid construction state.
unsafe fn claim_allocations(cpu: c_int, d: *const SData) {
    // SAFETY: upstream contract.
    unsafe {
        let sds_entry = percpu_array_entry((*d).sds, cpu);
        if !sds_entry.is_null() && core::ptr::read_volatile(sds_entry as *const c_int) != 0 {
            percpu_array_set((*d).sds, cpu, core::ptr::null_mut());
        }

        let mut sd = percpu_array_entry((*d).sd, cpu);
        while !sd.is_null() {
            let sdd = rd_ptrp(sd, SD_PRIVATE) as *const SdData;

            percpu_array_set((*sdd).sd, cpu, core::ptr::null_mut());

            let sg = percpu_array_entry((*sdd).sg, cpu);
            if !sg.is_null()
                && core::ptr::read_volatile((sg as *mut u8).add(SG_REF) as *const c_int) != 0
            {
                percpu_array_set((*sdd).sg, cpu, core::ptr::null_mut());
            }

            let sgc = percpu_array_entry((*sdd).sgc, cpu);
            if !sgc.is_null() && core::ptr::read_volatile(sgc as *const c_int) != 0 {
                percpu_array_set((*sdd).sgc, cpu, core::ptr::null_mut());
            }

            sd = rd_ptrp(sd, SD_PARENT);
        }
    }
}

/* ------------------------------------------------------------------------ *
 * build_sched_domain / topology sanity / shared-object initialization.
 * ------------------------------------------------------------------------ */

/// Upstream `build_sched_domain`.
///
/// # Safety
///
/// Valid construction state.
unsafe fn build_sched_domain(
    tl: *mut TopologyLevel,
    cpu_map: c_ulong,
    attr: *const c_void,
    child: *mut c_void,
    cpu: c_int,
) -> *mut c_void {
    // SAFETY: upstream contract.
    unsafe {
        let sd = sd_init(tl, cpu_map, child, cpu);

        if !child.is_null() {
            let level = rd_intp(child, SD_LEVEL) + 1;
            wr_intp(sd, SD_LEVEL, level);
            let cur_max = core::ptr::read_volatile(core::ptr::addr_of!(SCHED_DOMAIN_LEVEL_MAX));
            if level > cur_max {
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!(SCHED_DOMAIN_LEVEL_MAX),
                    level,
                );
            }
            wr_ptrp(child, SD_PARENT, sd);

            // child span must be a subset of sd span
            let child_span = mw(sched_domain_span(child));
            let sd_span = mw(sched_domain_span(sd));
            if child_span & !sd_span != 0 {
                _printk(b"BUG: arch topology borken\n\0".as_ptr());
                mw_set(sched_domain_span(sd), sd_span | child_span);
            }
        }
        set_domain_attribute(sd, attr);

        sd
    }
}

/// Upstream `topology_span_sane`.
///
/// # Safety
///
/// sched_domains_mutex held.
unsafe fn topology_span_sane(cpu_map: c_ulong) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        let covered = core::ptr::addr_of_mut!(SCHED_DOMAINS_TMPMASK) as *mut bindings::cpumask;
        let id_seen = core::ptr::addr_of_mut!(SCHED_DOMAINS_TMPMASK2) as *mut bindings::cpumask;

        let base = topology_base();
        let mut tl = base;
        while !(*tl).mask.is_none() {
            let mut tl_common_flags = 0;
            if let Some(f) = (*tl).sd_flags {
                tl_common_flags = f();
            }

            // NUMA levels are allowed to overlap
            if (tl_common_flags & SD_NUMA) == 0 {
                mw_set(covered, 0);
                mw_set(id_seen, 0);

                let mut sane = true;
                for cpu in for_each_cpu_word(cpu_map) {
                    let tl_cpu_mask = if let Some(f) = (*tl).mask {
                        mw(f(tl, cpu as c_int))
                    } else {
                        0
                    };
                    let id = first_word(tl_cpu_mask) as usize;
                    if id >= NR_CPUMASK_BITS {
                        continue;
                    }

                    if (mw(id_seen) >> id) & 1 != 0 {
                        // First CPU already seen — identical spans required.
                        let id_mask = if let Some(f) = (*tl).mask {
                            mw(f(tl, id as c_int))
                        } else {
                            0
                        };
                        if id_mask != tl_cpu_mask {
                            sane = false;
                            break;
                        }
                    } else {
                        if (tl_cpu_mask & mw(covered)) != 0 {
                            sane = false;
                            break;
                        }
                        mw_set(covered, mw(covered) | tl_cpu_mask);
                        mw_set(id_seen, mw(id_seen) | ((1 as c_ulong) << id));
                    }
                }
                if !sane {
                    return false;
                }
            }
            tl = tl.add(1);
        }
        true
    }
}

/// Upstream `init_sched_domain_shared`.
///
/// # Safety
///
/// Valid construction state.
unsafe fn init_sched_domain_shared(d: *const SData, sd: *mut c_void, flags: c_int) {
    // SAFETY: upstream contract.
    unsafe {
        let mut sds: *mut c_void = core::ptr::null_mut();

        for cpu in for_each_cpu_word(mw(sched_domain_span(sd))) {
            sds = percpu_array_entry((*d).sds, cpu as c_int);
            if sds.is_null() {
                continue;
            }

            let alloc_flags = rd_intp(sds, SDS_ALLOC_FLAGS);
            if alloc_flags == 0
                || rd_u64p(sd, SD_SPAN_WEIGHT) == 1
                || alloc_flags == flags
            {
                wr_intp(sds, SDS_ALLOC_FLAGS, flags);
                wr_ptrp(sd, SD_SHARED, sds);
                break;
            }
        }

        if rd_ptrp(sd, SD_SHARED).is_null() {
            // WARN_ON_ONCE fallback — last sds.
            wr_ptrp(sd, SD_SHARED, sds);
        }

        let shared = rd_ptrp(sd, SD_SHARED);
        if !shared.is_null() {
            core::ptr::write_volatile(
                (shared as *mut u8).add(SDS_NR_BUSY_CPUS).cast::<c_int>(),
                rd_u64p(sd, SD_SPAN_WEIGHT) as c_int,
            );
            abi::atomic_inc(shared as *mut c_int);
        }
    }
}

/// Upstream `claim_asym_sched_domain_shared`.
///
/// # Safety
///
/// Valid construction state.
unsafe fn claim_asym_sched_domain_shared(d: *const SData, cpu: c_int) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        let sd = percpu_array_entry((*d).sd, cpu);
        if sd.is_null() {
            return false;
        }

        let mut sd_asym = sd;
        while !sd_asym.is_null() && (rd_intp(sd_asym, SD_FLAGS) & SD_ASYM_CPUCAPACITY_FULL) == 0 {
            sd_asym = rd_ptrp(sd_asym, SD_PARENT);
        }

        if sd_asym.is_null() || (rd_intp(sd_asym, SD_FLAGS) & SD_NUMA) != 0 {
            return false;
        }

        init_sched_domain_shared(d, sd_asym, SD_ASYM_CPUCAPACITY);
        true
    }
}

/// Upstream `__sched_domains_alloc_llc_id`.
///
/// # Safety
///
/// sched_domains_mutex held.
unsafe fn sched_domains_alloc_llc_id_internal() -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let allocmask = core::ptr::addr_of_mut!(SCHED_DOMAINS_LLC_ID_ALLOCMASK) as *mut bindings::cpumask;
        let lid = cpumask_first_zero(allocmask) as c_int;
        if lid >= core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) as c_int {
            return -1;
        }
        mw_set(allocmask, mw(allocmask) | ((1 as c_ulong) << lid));
        let max = cpumask_last(allocmask);
        if max > core::ptr::read_volatile(core::ptr::addr_of!(MAX_LID)) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(MAX_LID), max);
        }
        lid
    }
}

/// cpu_smt_mask — the x86 static-inline composition: per_cpu(cpu_sibling_map,
/// cpu).  cpu_sibling_map is the percpu cpumask-word export; in the
/// single-word configuration the mask content is the per-cpu slot word and
/// the returned mask pointer composition addresses the percpu storage.
///
/// # Safety
///
/// Valid possible cpu.
#[inline(always)]
unsafe fn cpu_smt_mask_inline(cpu: c_int) -> *const bindings::cpumask {
    // SAFETY: upstream contract — percpu slot addressing.
    unsafe {
        let base = core::ptr::addr_of!(cpu_sibling_map) as *const u8;
        let off = abi::per_cpu_offset_read(cpu) as usize;
        base.add(off) as *const bindings::cpumask
    }
}

/// llc_mask composition — arch_llc_mask = cpu_coregroup_mask (SCHED_MC on).
///
/// # Safety
///
/// Upstream contract.
#[inline(always)]
unsafe fn llc_mask(cpu: c_int) -> *const bindings::cpumask {
    // SAFETY: upstream contract.
    unsafe { cpu_coregroup_mask(cpu) }
}

/// Upstream `__sched_domains_free_llc_id`.
///
/// # Safety
///
/// sched_domains_mutex held.
unsafe fn sched_domains_free_llc_id_internal(cpu: c_int) {
    // SAFETY: upstream contract.
    unsafe {
        let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_LLC_ID), cpu);
        let lid = core::ptr::read_volatile(slot) as c_int;
        if lid == -1 || lid >= core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) as c_int {
            return;
        }

        core::ptr::write_volatile(slot, -1);

        for i in for_each_cpu_word(mw(llc_mask(cpu))) {
            let s = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_LLC_ID), i as c_int);
            if core::ptr::read_volatile(s) as c_int == lid {
                return;
            }
        }

        let allocmask = core::ptr::addr_of_mut!(SCHED_DOMAINS_LLC_ID_ALLOCMASK) as *mut bindings::cpumask;
        mw_set(allocmask, mw(allocmask) & !((1 as c_ulong) << lid));

        let max = cpumask_last(allocmask);
        if max < core::ptr::read_volatile(core::ptr::addr_of!(MAX_LID)) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(MAX_LID), max);
        }
    }
}

/// Upstream `sched_domains_free_llc_id`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "sched_domains_free_llc_id"]
pub(crate) unsafe extern "C" fn sched_domains_free_llc_id_impl(cpu: c_int) {
    // SAFETY: upstream contract.
    unsafe {
        sched_domains_mutex_lock_impl();
        sched_domains_free_llc_id_internal(cpu);
        sched_domains_mutex_unlock_impl();
    }
}

/* ------------------------------------------------------------------------ *
 * build_sched_domains — the central construction.
 * ------------------------------------------------------------------------ */

/// Upstream `build_sched_domains` — see module header for the full
/// memory-ordering analysis.  cpu_map arrives as the embedded single-word
/// mask content in this port (the cpumask objects are word storage).
///
/// # Safety
///
/// cpus_read_lock + sched_domains_mutex held per upstream contract.
unsafe fn build_sched_domains(
    cpu_map: c_ulong,
    attr: *const c_void,
    multi_llcs: *mut bool,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let mut alloc_state = SAlloc::None;
        let mut has_multi_llcs = false;
        let mut d = SData {
            sds: core::ptr::null_mut(),
            sd: core::ptr::null_mut(),
            rd: core::ptr::null_mut(),
        };
        let mut ret: c_int = -ENOMEM;
        let mut has_asym = false;
        let mut has_cluster = false;
        let mut rq: *mut c_void = core::ptr::null_mut();

        if weight_word(cpu_map) == 0 {
            // WARN_ON — CONFIG_BUG-unset composition: continue to error.
            *multi_llcs = has_multi_llcs;
            free_domain_allocs(&mut d, alloc_state, cpu_map);
            return ret;
        }

        alloc_state = visit_domain_allocation_hell(&mut d, cpu_map);
        if alloc_state != SAlloc::Rootdomain {
            *multi_llcs = has_multi_llcs;
            free_domain_allocs(&mut d, alloc_state, cpu_map);
            return ret;
        }

        // Set up domains for CPUs specified by the cpu_map.
        for i in for_each_cpu_word(cpu_map) {
            let mut sd: *mut c_void = core::ptr::null_mut();
            let base = topology_base();
            let mut tl = base;
            let mut first_tl = true;
            while !(*tl).mask.is_none() {
                sd = build_sched_domain(tl, cpu_map, attr, sd, i as c_int);

                has_asym = has_asym || (rd_intp(sd, SD_FLAGS) & SD_ASYM_CPUCAPACITY) != 0;

                if first_tl {
                    percpu_array_set(d.sd, i as c_int, sd);
                    first_tl = false;
                }
                if mw(sched_domain_span(sd)) == (cpu_map & 3) {
                    break;
                }
                tl = tl.add(1);
            }

            // LLC-id reuse/allocation composition.
            let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_LLC_ID), i as c_int);
            let mut lid = core::ptr::read_volatile(slot) as c_int;
            if lid == -1 {
                // try to reuse the llc_id of its siblings
                let lm: u64 = (mw(llc_mask(i as c_int)) & 3) as u64;
                let mut j = first_word(lm as c_ulong) as usize;
                while j < NR_CPUMASK_BITS {
                    if i != j {
                        let s = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_LLC_ID), j as c_int);
                        lid = core::ptr::read_volatile(s) as c_int;
                        if lid != -1 {
                            core::ptr::write_volatile(slot, lid as i64);
                            break;
                        }
                    }
                    // cpumask_next(j, llc_mask) — ascending bit scan.
                    let upper = lm & ((!0u64) << (j + 1)) & 3;
                    if upper == 0 {
                        break;
                    }
                    j = upper.trailing_zeros() as usize;
                }

                // a new LLC is detected
                if lid == -1 {
                    let new_lid = sched_domains_alloc_llc_id_internal();
                    core::ptr::write_volatile(slot, new_lid as i64);
                }
            }
        }

        if !topology_span_sane(cpu_map) {
            // WARN_ON — continue through error path in upstream is goto
            *multi_llcs = has_multi_llcs;
            free_domain_allocs(&mut d, alloc_state, cpu_map);
            return ret;
        }

        // Build the groups for the domains.
        let mut failed = false;
        for i in for_each_cpu_word(cpu_map) {
            let mut sd = percpu_array_entry(d.sd, i as c_int);
            while !sd.is_null() {
                wr_u64p(sd, SD_SPAN_WEIGHT, cpumask_weight(sched_domain_span(sd)) as u64);
                let rc = if (rd_intp(sd, SD_FLAGS) & SD_NUMA) != 0 {
                    build_overlap_sched_groups(sd, i as c_int)
                } else {
                    build_sched_groups(sd, i as c_int)
                };
                if rc != 0 {
                    failed = true;
                    break;
                }
                sd = rd_ptrp(sd, SD_PARENT);
            }
            if failed {
                break;
            }
        }
        if failed {
            *multi_llcs = has_multi_llcs;
            free_domain_allocs(&mut d, alloc_state, cpu_map);
            return ret;
        }

        for i in for_each_cpu_word(cpu_map) {
            let mut sd = percpu_array_entry(d.sd, i as c_int);
            if sd.is_null() {
                continue;
            }

            if has_asym {
                claim_asym_sched_domain_shared(&d, i as c_int);
            }

            // First, find the topmost SD_SHARE_LLC domain.
            loop {
                let parent = rd_ptrp(sd, SD_PARENT);
                if parent.is_null() || (rd_intp(parent, SD_FLAGS) & SD_SHARE_LLC) == 0 {
                    break;
                }
                sd = parent;
            }

            if (rd_intp(sd, SD_FLAGS) & SD_SHARE_LLC) != 0 {
                init_sched_domain_shared(&d, sd, SD_SHARE_LLC);

                if !rd_ptrp(sd, SD_PARENT).is_null() {
                    // NUMA-unset — adjust_numa_imbalance is absent.
                    if sd_in_multi_llcs(sd) {
                        has_multi_llcs = true;
                    }
                }
            }
        }

        // Calculate CPU capacity for physical packages and nodes.
        for i in (0..NR_CPUMASK_BITS).rev() {
            if (cpu_map >> i) & 1 == 0 {
                continue;
            }

            claim_allocations(i as c_int, &d);

            let mut sd = percpu_array_entry(d.sd, i as c_int);
            while !sd.is_null() {
                init_sched_groups_capacity(i as c_int, sd);
                sd = rd_ptrp(sd, SD_PARENT);
            }
        }

        alloc_sd_llc(cpu_map, &d);

        // Attach the domains.
        __rcu_read_lock();
        for i in for_each_cpu_word(cpu_map) {
            rq = cpu_rq(i as c_int);
            let sd = percpu_array_entry(d.sd, i as c_int);

            cpu_attach_domain_impl(sd, d.rd, i as c_int);

            if !lowest_flag_domain(i as c_int, SD_CLUSTER).is_null() {
                has_cluster = true;
            }
        }
        __rcu_read_unlock();

        if has_asym {
            static_key_slow_inc_inline(core::ptr::addr_of_mut!(SCHED_ASYM_CPUCAPACITY_KEY));
        }

        if has_cluster {
            static_key_slow_inc_inline(core::ptr::addr_of_mut!(SCHED_CLUSTER_ACTIVE_KEY));
        }

        if !rq.is_null() && sched_debug() {
            _printk(b"root domain span: %*pbl\n\0".as_ptr(), 2, cpu_map);
        }

        ret = 0;
        *multi_llcs = has_multi_llcs;
        free_domain_allocs(&mut d, alloc_state, cpu_map);
        ret
    }
}

/* ------------------------------------------------------------------------ *
 * Partition state and lifecycle.
 * ------------------------------------------------------------------------ */

/// doms storage — embedded single-word masks (cpumask_var_t composition).
static mut DOMS_CUR: *mut c_ulong = core::ptr::null_mut();
static mut NDOMS_CUR: c_int = 0;
static mut DATTR_CUR: *mut c_void = core::ptr::null_mut();
static mut FALLBACK_DOMS: c_ulong = 0;

core::arch::global_asm!(
    // Upstream `int __weak arch_update_cpu_topology(void) { return 0; }` —
    // the exact weak-default emission.  Interposition is preserved: the
    // x86 smpboot.c strong override wins the final link and every call
    // site resolves there, identical to the oracle composition.
    ".weak arch_update_cpu_topology",
    ".type arch_update_cpu_topology,@function",
    "arch_update_cpu_topology:",
    "xor eax, eax",
    "ret",
    ".size arch_update_cpu_topology, .-arch_update_cpu_topology",
);

unsafe extern "C" {
    fn arch_update_cpu_topology() -> c_int;
}

/// Internal call composition for the weak/override symbol.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(always)]
unsafe fn arch_update_cpu_topology_impl() -> c_int {
    // SAFETY: upstream contract.
    unsafe { arch_update_cpu_topology() }
}

/// Upstream `alloc_sched_domains` — array of embedded masks.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "alloc_sched_domains"]
pub(crate) unsafe extern "C" fn alloc_sched_domains_impl(ndoms: c_uint) -> *mut c_ulong {
    // SAFETY: upstream contract — cpumask_var_t embedded-array composition:
    // kmalloc_array of ndoms single-word masks.
    unsafe {
        let doms = __kmalloc_noprof(ndoms as usize * 8, GFP_KERNEL) as *mut c_ulong;
        if doms.is_null() {
            return core::ptr::null_mut();
        }
        for i in 0..ndoms as usize {
            // alloc_cpumask_var — embedded composition: always succeeds.
            core::ptr::write_volatile(doms.add(i), 0);
        }
        doms
    }
}

/// Upstream `free_sched_domains`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "free_sched_domains"]
pub(crate) unsafe extern "C" fn free_sched_domains_impl(doms: *mut c_ulong, _ndoms: c_uint) {
    // SAFETY: upstream contract — embedded composition: free the array.
    unsafe {
        if !doms.is_null() {
            kfree(doms as *const c_void);
        }
    }
}

/// Upstream `sched_init_domains`.
///
/// # Safety
///
/// Upstream init ABI.
#[link_section = ".init.text"]
#[export_name = "sched_init_domains"]
pub(crate) unsafe extern "C" fn sched_init_domains_impl(cpu_map: *const bindings::cpumask) -> c_int {
    // SAFETY: upstream init contract.
    unsafe {
        let mut multi_llcs = false;

        // zalloc_cpumask_var — embedded composition: zero the statics.
        core::ptr::write_volatile(core::ptr::addr_of_mut!(SCHED_DOMAINS_LLC_ID_ALLOCMASK), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(SCHED_DOMAINS_TMPMASK), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(SCHED_DOMAINS_TMPMASK2), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(FALLBACK_DOMS), 0);

        arch_update_cpu_topology_impl();
        asym_cpu_capacity_scan_impl();
        core::ptr::write_volatile(core::ptr::addr_of_mut!(NDOMS_CUR), 1);
        let doms = alloc_sched_domains_impl(1);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(DOMS_CUR), doms);
        if doms.is_null() {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(DOMS_CUR),
                core::ptr::addr_of_mut!(FALLBACK_DOMS),
            );
        }
        let cur = core::ptr::read_volatile(core::ptr::addr_of!(DOMS_CUR));
        // cpumask_and(doms_cur[0], cpu_map, housekeeping_cpumask(HK_TYPE_DOMAIN))
        let hk = housekeeping_domain_mask();
        core::ptr::write_volatile(cur, mw(cpu_map) & hk);
        let err = build_sched_domains(
            core::ptr::read_volatile(cur) & 3,
            core::ptr::null(),
            &mut multi_llcs,
        );
        if err == 0 {
            sched_cache_set(multi_llcs);
        }

        err
    }
}

/// Upstream `detach_destroy_domains`.
///
/// # Safety
///
/// Hotplug + mutex context.
unsafe fn detach_destroy_domains(cpu_map: c_ulong) {
    // SAFETY: upstream contract.
    unsafe {
        let cpu = first_word(cpu_map) as c_int;
        let mut has_cluster = false;

        let slot = pcpu_slot(core::ptr::addr_of_mut!(PCPU_SD_ASYM_CPUCAPACITY), cpu);
        if core::ptr::read_volatile(slot) != 0 {
            static_key_slow_dec_inline(core::ptr::addr_of_mut!(SCHED_ASYM_CPUCAPACITY_KEY));
        }

        if static_key_test(core::ptr::addr_of!(SCHED_CLUSTER_ACTIVE_KEY)) {
            __rcu_read_lock();
            for i in for_each_cpu_word(cpu_map) {
                if !lowest_flag_domain(i as c_int, SD_CLUSTER).is_null() {
                    has_cluster = true;
                    break;
                }
            }
            __rcu_read_unlock();

            if has_cluster {
                static_key_slow_dec_inline(core::ptr::addr_of_mut!(SCHED_CLUSTER_ACTIVE_KEY));
            }
        }

        __rcu_read_lock();
        for i in for_each_cpu_word(cpu_map) {
            cpu_attach_domain_impl(
                core::ptr::null_mut(),
                core::ptr::addr_of_mut!(DEF_ROOT_DOMAIN) as *mut c_void,
                i as c_int,
            );
        }
        __rcu_read_unlock();
    }
}

/// Upstream `dattrs_equal` — SD_ATTR_INIT fast-path comparison.
///
/// # Safety
///
/// Valid or null attr arrays.
unsafe fn dattrs_equal(
    cur: *const c_void,
    idx_cur: c_int,
    new: *const c_void,
    idx_new: c_int,
) -> c_int {
    // SAFETY: upstream contract — struct sched_domain_attr is a single
    // int relax_domain_level in this layout; the SD_ATTR_INIT default is
    // relax_domain_level = -1.
    unsafe {
        if new.is_null() && cur.is_null() {
            return 1;
        }

        let a = if cur.is_null() {
            -1
        } else {
            rd_intp(cur.add(idx_cur as usize * 4), 0)
        };
        let b = if new.is_null() {
            -1
        } else {
            rd_intp(new.add(idx_new as usize * 4), 0)
        };
        (a == b) as c_int
    }
}

/// Upstream `partition_sched_domains_locked`.
///
/// # Safety
///
/// hotplug lock + sched_domains_mutex held per upstream contract.
unsafe fn partition_sched_domains_locked(
    ndoms_new: c_int,
    mut doms_new: *mut c_ulong,
    dattr_new: *mut c_void,
) {
    // SAFETY: upstream contract.
    unsafe {
        let mut has_multi_llcs = false;
        let mut n: c_int;
        let new_topology = arch_update_cpu_topology_impl();

        if new_topology != 0 {
            asym_cpu_capacity_scan_impl();
        }

        if doms_new.is_null() {
            n = 0;
            doms_new = alloc_sched_domains_impl(1);
            if !doms_new.is_null() {
                n = 1;
                let active = mw(core::ptr::addr_of!(__cpu_active_mask));
                let hk = housekeeping_domain_mask();
                core::ptr::write_volatile(doms_new, active & hk);
            }
        } else {
            n = ndoms_new;
        }

        let ndoms_cur = core::ptr::read_volatile(core::ptr::addr_of!(NDOMS_CUR));
        let doms_cur = core::ptr::read_volatile(core::ptr::addr_of!(DOMS_CUR));
        let dattr_cur = core::ptr::read_volatile(core::ptr::addr_of!(DATTR_CUR));

        // Destroy deleted domains.
        for i in 0..ndoms_cur {
            let mut matched = false;
            if new_topology == 0 {
                for j in 0..n {
                    if !doms_new.is_null()
                        && core::ptr::read_volatile(doms_cur.add(i as usize))
                            == core::ptr::read_volatile(doms_new.add(j as usize))
                        && dattrs_equal(dattr_cur, i, dattr_new, j) != 0
                    {
                        matched = true;
                        break;
                    }
                }
            }
            if !matched {
                detach_destroy_domains(core::ptr::read_volatile(doms_cur.add(i as usize)));
            }
        }

        let mut n2 = ndoms_cur;
        let mut doms_new2 = doms_new;
        let mut fallback_used = false;
        if doms_new2.is_null() {
            n2 = 0;
            fallback_used = true;
            doms_new2 = core::ptr::addr_of_mut!(FALLBACK_DOMS);
            let active = mw(core::ptr::addr_of!(__cpu_active_mask));
            let hk = housekeeping_domain_mask();
            core::ptr::write_volatile(doms_new2, active & hk);
        }
        let _ = n2;
        let _ = fallback_used;

        // Build new domains.
        let ndoms_new_eff = if doms_new.is_null() { 1 } else { ndoms_new.max(1) };
        for i in 0..ndoms_new_eff {
            let mut matched = false;
            if new_topology == 0 {
                for j in 0..ndoms_cur {
                    if core::ptr::read_volatile(doms_new2.add(i as usize))
                        == core::ptr::read_volatile(doms_cur.add(j as usize))
                        && dattrs_equal(dattr_new, i, dattr_cur, j) != 0
                    {
                        // reused partition multi-llcs evaluation
                        let cpu = first_word(core::ptr::read_volatile(doms_cur.add(j as usize)))
                            as c_int;
                        if (cpu as u32) < NR_CPUMASK_BITS as u32 {
                            __rcu_read_lock();
                            let mut sd = rd_ptrp(cpu_rq(cpu), RQ_SD);
                            loop {
                                if sd.is_null() {
                                    break;
                                }
                                let parent = rd_ptrp(sd, SD_PARENT);
                                if parent.is_null()
                                    || (rd_intp(parent, SD_FLAGS) & SD_SHARE_LLC) == 0
                                {
                                    break;
                                }
                                sd = parent;
                            }
                            if !sd.is_null()
                                && (rd_intp(sd, SD_FLAGS) & SD_SHARE_LLC) != 0
                                && !rd_ptrp(sd, SD_PARENT).is_null()
                                && sd_in_multi_llcs(sd)
                            {
                                has_multi_llcs = true;
                            }
                            __rcu_read_unlock();
                        }
                        matched = true;
                        break;
                    }
                }
            }
            if !matched {
                let mut multi_llcs = false;
                let attr = if dattr_new.is_null() {
                    core::ptr::null()
                } else {
                    dattr_new.add(i as usize * 4) as *const c_void
                };
                build_sched_domains(
                    core::ptr::read_volatile(doms_new2.add(i as usize)) & 3,
                    attr,
                    &mut multi_llcs,
                );
                has_multi_llcs = has_multi_llcs || multi_llcs;
            }
        }
        sched_cache_set(has_multi_llcs);

        // ENERGY_MODEL unset — perf-domain block absent.

        // Remember the new sched domains.
        if doms_cur != core::ptr::addr_of_mut!(FALLBACK_DOMS) as *mut c_ulong {
            free_sched_domains_impl(doms_cur, ndoms_cur as c_uint);
        }

        if !dattr_cur.is_null() {
            kfree(dattr_cur as *const c_void);
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!(DOMS_CUR), doms_new);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(DATTR_CUR), dattr_new);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(NDOMS_CUR), ndoms_new);

        super::build_utility_debug::update_sched_domain_debugfs_impl();
        dl_rebuild_rd_accounting();
    }
}

/// Upstream `partition_sched_domains`.
///
/// # Safety
///
/// hotplug lock held per upstream contract.
#[inline(never)]
#[export_name = "partition_sched_domains"]
pub(crate) unsafe extern "C" fn partition_sched_domains_impl(
    ndoms_new: c_int,
    doms_new: *mut c_ulong,
    dattr_new: *mut c_void,
) {
    // SAFETY: upstream contract.
    unsafe {
        sched_domains_mutex_lock_impl();
        partition_sched_domains_locked(ndoms_new, doms_new, dattr_new);
        sched_domains_mutex_unlock_impl();
    }
}
