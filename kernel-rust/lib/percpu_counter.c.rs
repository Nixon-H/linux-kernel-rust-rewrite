// SPDX-License-Identifier: GPL-2.0

//! Fast batching percpu counters — pure-Rust migration of `lib/percpu_counter.c`.
//!
//! The upstream approximate-counter algorithm, locking discipline, hotplug
//! folding, batch computation, ABI, and exports are preserved exactly for the
//! recorded configuration (CONFIG_SMP=y, CONFIG_HOTPLUG_CPU=y,
//! CONFIG_HAVE_CMPXCHG_LOCAL=y, CONFIG_DEBUG_OBJECTS_PERCPU_COUNTER unset).
//! Primitive-only helpers expose percpu/cpu/hotplug/lockdep macro operations
//! that bindgen cannot expand; they implement none of the counter algorithm,
//! are not a C fallback implementation, and are not an export shim.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};
use kernel::prelude::*;

// The validated configuration has neither CONFIG_DEBUG_SPINLOCK nor
// CONFIG_PREEMPT_RT, so spinlock_t is the architecture word whose zero value
// is the unlocked state, exactly as with the upstream static initializer.
#[cfg(all(CONFIG_HOTPLUG_CPU = "y", not(any(CONFIG_DEBUG_SPINLOCK = "y", CONFIG_PREEMPT_RT = "y"))))]
static mut PERCPU_COUNTERS_LOCK: bindings::spinlock_t = bindings::spinlock {
    _bindgen_opaque_blob: 0,
};

#[cfg(all(
    CONFIG_HOTPLUG_CPU = "y",
    any(CONFIG_DEBUG_SPINLOCK = "y", CONFIG_PREEMPT_RT = "y")
))]
compile_error!(
    "percpu_counter static lock initialization needs a configuration-specific nonzero initializer"
);

// CONFIG_HOTPLUG_CPU=y in the recorded configuration: all percpu_counters
// are on a statically initialized list, exactly like upstream LIST_HEAD.
#[cfg(CONFIG_HOTPLUG_CPU = "y")]
static mut PERCPU_COUNTERS: bindings::list_head = bindings::list_head {
    next: core::ptr::addr_of_mut!(PERCPU_COUNTERS),
    prev: core::ptr::addr_of_mut!(PERCPU_COUNTERS),
};

#[inline(always)]
#[cfg(CONFIG_HOTPLUG_CPU = "y")]
fn counters_lock() -> *mut bindings::spinlock_t {
    core::ptr::addr_of_mut!(PERCPU_COUNTERS_LOCK)
}

#[cfg(CONFIG_HOTPLUG_CPU = "y")]
#[inline(always)]
fn counters_head() -> *mut bindings::list_head {
    core::ptr::addr_of_mut!(PERCPU_COUNTERS)
}

#[cfg(CONFIG_HOTPLUG_CPU = "y")]
unsafe fn percpu_counter_hotplug_init_one(fbc: *mut bindings::percpu_counter) {
    unsafe {
        bindings::pcc_init_list_head(core::ptr::addr_of_mut!((*fbc).list));
    }
}

#[cfg(not(CONFIG_HOTPLUG_CPU = "y"))]
unsafe fn percpu_counter_hotplug_init_one(fbc: *mut bindings::percpu_counter) {
    let _ = fbc;
}

#[cfg(CONFIG_HOTPLUG_CPU = "y")]
unsafe fn percpu_counter_hotplug_add_many(
    fbc: *mut bindings::percpu_counter,
    nr_counters: u32,
) {
    unsafe {
        let flags = bindings::spin_lock_irqsave(counters_lock());
        let mut i = 0u32;
        while i < nr_counters {
            let slot = fbc.add(i as usize);
            bindings::list_add(core::ptr::addr_of_mut!((*slot).list), counters_head());
            i += 1;
        }
        bindings::spin_unlock_irqrestore(counters_lock(), flags);
    }
}

#[cfg(not(CONFIG_HOTPLUG_CPU = "y"))]
unsafe fn percpu_counter_hotplug_add_many(
    fbc: *mut bindings::percpu_counter,
    nr_counters: u32,
) {
    let _ = (fbc, nr_counters);
}

#[cfg(CONFIG_HOTPLUG_CPU = "y")]
unsafe fn percpu_counter_hotplug_remove_many(
    fbc: *mut bindings::percpu_counter,
    nr_counters: u32,
) {
    unsafe {
        let flags = bindings::spin_lock_irqsave(counters_lock());
        let mut i = 0u32;
        while i < nr_counters {
            let slot = fbc.add(i as usize);
            bindings::list_del(core::ptr::addr_of_mut!((*slot).list));
            i += 1;
        }
        bindings::spin_unlock_irqrestore(counters_lock(), flags);
    }
}

#[cfg(not(CONFIG_HOTPLUG_CPU = "y"))]
unsafe fn percpu_counter_hotplug_remove_many(
    fbc: *mut bindings::percpu_counter,
    nr_counters: u32,
) {
    let _ = (fbc, nr_counters);
}

#[inline(always)]
fn nr_cpu_ids() -> c_uint {
    kernel::cpu::nr_cpu_ids()
}

#[inline(always)]
unsafe fn pcc_per_cpu_ptr(p: *mut i32, cpu: c_uint) -> *mut i32 {
    // SAFETY: primitive helper contract.
    unsafe { bindings::pcc_per_cpu_ptr(p, cpu) }
}

#[inline(always)]
unsafe fn pcc_this_cpu_read(p: *mut i32) -> i32 {
    // SAFETY: primitive helper contract.
    unsafe { bindings::pcc_this_cpu_read(p) }
}

#[inline(always)]
unsafe fn pcc_this_cpu_try_cmpxchg(p: *mut i32, old: *mut i64, new: i64) -> bool {
    // SAFETY: primitive helper contract.
    unsafe { bindings::pcc_this_cpu_try_cmpxchg(p, old, new) }
}

#[inline(always)]
unsafe fn pcc_local_cpu_read(p: *mut i32) -> i32 {
    // SAFETY: primitive helper contract.
    unsafe { bindings::pcc___this_cpu_read(p) }
}

#[inline(always)]
unsafe fn pcc_local_cpu_sub(p: *mut i32, amount: i32) {
    // SAFETY: primitive helper contract.
    unsafe { bindings::pcc___this_cpu_sub(p, amount) }
}

#[inline(always)]
unsafe fn pcc_this_cpu_add(p: *mut i32, amount: i32) {
    // SAFETY: primitive helper contract.
    unsafe { bindings::pcc_this_cpu_add(p, amount) }
}

#[inline(always)]
unsafe fn cpu_possible(cpu: c_uint) -> bool {
    // SAFETY: primitive helper contract.
    unsafe { bindings::pcc_cpu_possible(cpu) }
}

#[inline(always)]
unsafe fn cpu_online_or_dying(cpu: c_uint) -> bool {
    // SAFETY: primitive helper contract.
    unsafe { bindings::pcc_cpu_online_or_dying(cpu) }
}

#[inline(always)]
fn counters_ptr(fbc: *mut bindings::percpu_counter) -> *mut i32 {
    // SAFETY: valid by the caller contract; reads the counters field.
    unsafe { (*fbc).counters }
}

/// Per-cpu counter batch threshold; `__read_mostly` section exactly as upstream.
#[allow(non_upper_case_globals)]
#[no_mangle]
#[link_section = ".data..read_mostly"]
pub static mut percpu_counter_batch: c_int = 32;

kernel::export_c_symbol!(percpu_counter_batch);

#[inline(always)]
fn batch_value() -> c_int {
    // SAFETY: written only under the cpu-hotplug / init paths and read for
    // approximate batching; the plain read matches upstream exactly.
    unsafe { percpu_counter_batch }
}

/// Upstream `batch * num_online_cpus()` arithmetic. `num_online_cpus()` is
/// unsigned int, so the signed batch is first converted modulo 2^32 and the
/// multiplication wraps in unsigned 32-bit arithmetic before conversion to s64.
#[inline(always)]
unsafe fn batch_times_online_cpus(batch: i32) -> i64 {
    let cpus = unsafe { bindings::pcc_num_online_cpus() };
    (batch as u32).wrapping_mul(cpus) as i64
}

#[cfg(CONFIG_DEBUG_OBJECTS_PERCPU_COUNTER = "y")]
unsafe extern "C" fn percpu_counter_fixup_free(
    addr: *mut c_void,
    state: bindings::debug_obj_state,
) -> bool {
    unsafe {
        if state == bindings::debug_obj_state_ODEBUG_STATE_ACTIVE {
            let fbc = addr as *mut bindings::percpu_counter;
            percpu_counter_destroy_many(fbc, 1);
            bindings::pcc_debug_object_free(
                addr,
                core::ptr::addr_of!(PERCPU_COUNTER_DEBUG_DESCR.0),
            );
            true
        } else {
            false
        }
    }
}

#[cfg(CONFIG_DEBUG_OBJECTS_PERCPU_COUNTER = "y")]
#[repr(transparent)]
struct PercpuCounterDebugDescr(bindings::debug_obj_descr);

#[cfg(CONFIG_DEBUG_OBJECTS_PERCPU_COUNTER = "y")]
unsafe impl Sync for PercpuCounterDebugDescr {}

#[cfg(CONFIG_DEBUG_OBJECTS_PERCPU_COUNTER = "y")]
static PERCPU_COUNTER_DEBUG_DESCR: PercpuCounterDebugDescr =
    PercpuCounterDebugDescr(bindings::debug_obj_descr {
        name: b"percpu_counter\0".as_ptr().cast(),
        debug_hint: None,
        is_static_object: None,
        fixup_init: None,
        fixup_activate: None,
        fixup_destroy: None,
        fixup_free: Some(percpu_counter_fixup_free),
        fixup_assert_init: None,
    });

#[cfg(CONFIG_DEBUG_OBJECTS_PERCPU_COUNTER = "y")]
unsafe fn debug_percpu_counter_activate(fbc: *mut bindings::percpu_counter) {
    unsafe {
        let addr = fbc as *mut c_void;
        let descr = core::ptr::addr_of!(PERCPU_COUNTER_DEBUG_DESCR.0);
        bindings::pcc_debug_object_init(addr, descr);
        bindings::pcc_debug_object_activate(addr, descr);
    }
}

#[cfg(not(CONFIG_DEBUG_OBJECTS_PERCPU_COUNTER = "y"))]
unsafe fn debug_percpu_counter_activate(fbc: *mut bindings::percpu_counter) {
    let _ = fbc;
}

#[cfg(CONFIG_DEBUG_OBJECTS_PERCPU_COUNTER = "y")]
unsafe fn debug_percpu_counter_deactivate(fbc: *mut bindings::percpu_counter) {
    unsafe {
        let addr = fbc as *mut c_void;
        let descr = core::ptr::addr_of!(PERCPU_COUNTER_DEBUG_DESCR.0);
        bindings::pcc_debug_object_deactivate(addr, descr);
        bindings::pcc_debug_object_free(addr, descr);
    }
}

#[cfg(not(CONFIG_DEBUG_OBJECTS_PERCPU_COUNTER = "y"))]
unsafe fn debug_percpu_counter_deactivate(fbc: *mut bindings::percpu_counter) {
    let _ = fbc;
}

/// # Safety
/// `fbc` must point at a valid initialized percpu_counter.
#[export]
pub unsafe extern "C" fn percpu_counter_set(fbc: *mut bindings::percpu_counter, amount: i64) {
    unsafe {
        let lock = core::ptr::addr_of_mut!((*fbc).lock);
        let flags = bindings::raw_spin_lock_irqsave(lock);
        let counters = counters_ptr(fbc);
        let mut cpu = 0;
        while cpu < nr_cpu_ids() {
            if cpu_possible(cpu) {
                let pcount = pcc_per_cpu_ptr(counters, cpu);
                *pcount = 0;
            }
            cpu += 1;
        }
        (*fbc).count = amount;
        bindings::raw_spin_unlock_irqrestore(lock, flags);
    }
}
kernel::export_c_symbol!(percpu_counter_set);

/// Add to a counter while respecting batch size.
///
/// CONFIG_HAVE_CMPXCHG_LOCAL=y implementation: the fast path uses the local
/// cmpxchg (no lock prefix) and the slow path operates with interrupts
/// disabled, exactly as upstream.
///
/// # Safety
/// `fbc` must point at a valid initialized percpu_counter.
#[cfg(CONFIG_HAVE_CMPXCHG_LOCAL = "y")]
#[export]
pub unsafe extern "C" fn percpu_counter_add_batch(
    fbc: *mut bindings::percpu_counter,
    amount: i64,
    batch: i32,
) {
    unsafe {
        let counters = counters_ptr(fbc);
        let mut count = pcc_this_cpu_read(counters) as i64;
        loop {
            if count.wrapping_add(amount).wrapping_abs() >= batch as i64 {
                let lock = core::ptr::addr_of_mut!((*fbc).lock);
                let flags = bindings::raw_spin_lock_irqsave(lock);
                // By now we might have migrated to another CPU or the value
                // might have changed, exactly as upstream notes.
                let count_inner = pcc_local_cpu_read(counters) as i64;
                (*fbc).count = (*fbc).count.wrapping_add(count_inner.wrapping_add(amount));
                pcc_local_cpu_sub(counters, count_inner as i32);
                bindings::raw_spin_unlock_irqrestore(lock, flags);
                return;
            }
            // On failure the cmpxchg reloads `count` with the current value,
            // exactly like upstream.
            // Upstream passes `&count` where `count` is s64 even though the
            // percpu object is s32. The x86 macro accesses only the first four
            // bytes of that object on failure. Keep the same width/punning
            // behavior through the primitive helper rather than "correcting"
            // a subtle upstream reload path.
            if pcc_this_cpu_try_cmpxchg(
                counters,
                core::ptr::addr_of_mut!(count),
                count.wrapping_add(amount),
            ) {
                break;
            }
        }
    }
}
#[cfg(CONFIG_HAVE_CMPXCHG_LOCAL = "y")]
kernel::export_c_symbol!(percpu_counter_add_batch);

/// Add to a counter while respecting batch size.
///
/// CONFIG_HAVE_CMPXCHG_LOCAL=n implementation: interrupts are disabled around
/// the complete local-counter decision exactly as upstream. The fold subtracts
/// only the pre-add local value because `count` already includes `amount`.
///
/// # Safety
/// `fbc` must point at a valid initialized percpu_counter.
#[cfg(not(CONFIG_HAVE_CMPXCHG_LOCAL = "y"))]
#[export]
pub unsafe extern "C" fn percpu_counter_add_batch(
    fbc: *mut bindings::percpu_counter,
    amount: i64,
    batch: i32,
) {
    unsafe {
        let counters = counters_ptr(fbc);
        let flags = bindings::local_irq_save();
        let mut count = pcc_local_cpu_read(counters) as i64;
        count = count.wrapping_add(amount);
        if count.wrapping_abs() >= batch as i64 {
            let lock = core::ptr::addr_of_mut!((*fbc).lock);
            bindings::raw_spin_lock(lock);
            (*fbc).count = (*fbc).count.wrapping_add(count);
            pcc_local_cpu_sub(counters, count.wrapping_sub(amount) as i32);
            bindings::raw_spin_unlock(lock);
        } else {
            pcc_this_cpu_add(counters, amount as i32);
        }
        bindings::local_irq_restore(flags);
    }
}
#[cfg(not(CONFIG_HAVE_CMPXCHG_LOCAL = "y"))]
kernel::export_c_symbol!(percpu_counter_add_batch);

/// Fold this CPU's percpu count back into the global count, reducing the
/// deviation of subsequent approximate reads. Exact upstream semantics.
///
/// # Safety
/// `fbc` must point at a valid initialized percpu_counter.
#[export]
pub unsafe extern "C" fn percpu_counter_sync(fbc: *mut bindings::percpu_counter) {
    unsafe {
        let counters = counters_ptr(fbc);
        let lock = core::ptr::addr_of_mut!((*fbc).lock);
        let flags = bindings::raw_spin_lock_irqsave(lock);
        let count = pcc_local_cpu_read(counters) as i64;
        (*fbc).count = (*fbc).count.wrapping_add(count);
        pcc_local_cpu_sub(counters, count as i32);
        bindings::raw_spin_unlock_irqrestore(lock, flags);
    }
}
kernel::export_c_symbol!(percpu_counter_sync);

/// Add up all the per-cpu counts, returning the exact result. Iterates the
/// mask of (cpu_online_mask | cpu_dying_mask) exactly as upstream so that
/// counts from CPUs being taken offline are not lost.
///
/// # Safety
/// `fbc` must point at a valid initialized percpu_counter.
#[export]
pub unsafe extern "C" fn __percpu_counter_sum(fbc: *mut bindings::percpu_counter) -> i64 {
    unsafe {
        let counters = counters_ptr(fbc);
        let lock = core::ptr::addr_of_mut!((*fbc).lock);
        let flags = bindings::raw_spin_lock_irqsave(lock);
        let mut ret = (*fbc).count;
        let mut cpu = 0;
        while cpu < nr_cpu_ids() {
            if cpu_online_or_dying(cpu) {
                let pcount = pcc_per_cpu_ptr(counters, cpu);
                ret = ret.wrapping_add(*pcount as i64);
            }
            cpu += 1;
        }
        bindings::raw_spin_unlock_irqrestore(lock, flags);
        ret
    }
}
kernel::export_c_symbol!(__percpu_counter_sum);

/// Initialize `nr_counters` counters sharing one percpu allocation, exactly
/// like upstream: counter slots are `ALIGN(sizeof(s32), alignof(s32))` apart
/// within a single `__alloc_percpu_gfp` allocation.
///
/// # Safety
/// `fbc` must point at storage for `nr_counters` percpu_counter objects.
#[export]
pub unsafe extern "C" fn __percpu_counter_init_many(
    fbc: *mut bindings::percpu_counter,
    amount: i64,
    gfp: bindings::gfp_t,
    nr_counters: u32,
    key: *mut bindings::lock_class_key,
) -> c_int {
    unsafe {
        let counter_size = core::mem::size_of::<i32>().max(core::mem::align_of::<i32>());
        let counters = bindings::pcc_alloc_percpu_gfp(
            nr_counters as usize * counter_size,
            core::mem::align_of::<i32>(),
            gfp,
        ) as *mut i32;
        if counters.is_null() {
            (*fbc).counters = core::ptr::null_mut();
            return -(bindings::ENOMEM as c_int);
        }

        let mut i = 0u32;
        while i < nr_counters {
            let slot = fbc.add(i as usize);
            bindings::raw_spin_lock_init(core::ptr::addr_of_mut!((*slot).lock));
            bindings::pcc_lockdep_set_class(core::ptr::addr_of_mut!((*slot).lock), key);
            percpu_counter_hotplug_init_one(slot);
            (*slot).count = amount;
            (*slot).counters = (counters as *mut u8).add(i as usize * counter_size).cast::<i32>();
            debug_percpu_counter_activate(slot);
            i += 1;
        }

        // CONFIG_HOTPLUG_CPU=y: register every counter on the global list;
        // compiled out exactly like upstream when hotplug is disabled.
        percpu_counter_hotplug_add_many(fbc, nr_counters);
        0
    }
}
kernel::export_c_symbol!(__percpu_counter_init_many);

/// # Safety
/// `fbc` must be null or point at counters initialized by
/// `__percpu_counter_init_many` with the same `nr_counters`.
#[export]
pub unsafe extern "C" fn percpu_counter_destroy_many(
    fbc: *mut bindings::percpu_counter,
    nr_counters: u32,
) {
    unsafe {
        if bindings::pcc_warn_on_once(fbc.is_null()) != 0 {
            return;
        }

        if (*fbc).counters.is_null() {
            return;
        }

        let mut i = 0u32;
        while i < nr_counters {
            debug_percpu_counter_deactivate(fbc.add(i as usize));
            i += 1;
        }

        percpu_counter_hotplug_remove_many(fbc, nr_counters);

        bindings::pcc_free_percpu((*fbc).counters as *mut c_void);

        let mut i = 0u32;
        while i < nr_counters {
            let slot = fbc.add(i as usize);
            (*slot).counters = core::ptr::null_mut();
            i += 1;
        }
    }
}
kernel::export_c_symbol!(percpu_counter_destroy_many);

unsafe extern "C" fn compute_batch_value(_cpu: c_uint) -> c_int {
    // SAFETY: primitive helper contract.
    let nr = unsafe { bindings::pcc_num_online_cpus() } as c_int;
    // SAFETY: plain write to the batch static, exactly like upstream.
    unsafe {
        let doubled = nr.wrapping_mul(2);
        percpu_counter_batch = if 32 > doubled { 32 } else { doubled }
    };
    0
}

#[cfg(CONFIG_HOTPLUG_CPU = "y")]
unsafe extern "C" fn percpu_counter_cpu_dead(cpu: c_uint) -> c_int {
    // CONFIG_HOTPLUG_CPU=y path.
    unsafe {
        compute_batch_value(cpu);

        bindings::pcc_spin_lock_irq(counters_lock());
        let head = counters_head();
        let mut pos = (*head).next;
        while pos != head {
            // container_of(pos, struct percpu_counter, list)
            let fbc = (pos as *mut u8)
                .sub(core::mem::offset_of!(bindings::percpu_counter, list))
                as *mut bindings::percpu_counter;
            let lock = core::ptr::addr_of_mut!((*fbc).lock);
            bindings::raw_spin_lock(lock);
            let counters = (*fbc).counters;
            let pcount = pcc_per_cpu_ptr(counters, cpu);
            (*fbc).count = (*fbc).count.wrapping_add(*pcount as i64);
            *pcount = 0;
            bindings::raw_spin_unlock(lock);
            pos = (*pos).next;
        }
        bindings::pcc_spin_unlock_irq(counters_lock());
    }
    0
}

#[cfg(not(CONFIG_HOTPLUG_CPU = "y"))]
unsafe extern "C" fn percpu_counter_cpu_dead(cpu: c_uint) -> c_int {
    let _ = cpu;
    0
}

/// Compare counter against given value: return 1 if greater, 0 if equal,
/// -1 if less. Exact upstream two-phase approximate/precise logic.
///
/// # Safety
/// `fbc` must point at a valid initialized percpu_counter.
#[export]
pub unsafe extern "C" fn __percpu_counter_compare(
    fbc: *mut bindings::percpu_counter,
    rhs: i64,
    batch: i32,
) -> c_int {
    unsafe {
        // percpu_counter_read(fbc)
        let mut count = (*fbc).count;
        if (count.wrapping_sub(rhs)).wrapping_abs() > batch_times_online_cpus(batch) {
            return if count > rhs { 1 } else { -1 };
        }
        count = __percpu_counter_sum(fbc);
        if count > rhs {
            1
        } else if count < rhs {
            -1
        } else {
            0
        }
    }
}
kernel::export_c_symbol!(__percpu_counter_compare);

/// Compare counter, and add amount if total is within the limit. Exact
/// upstream semantics, including the fast path, the bounded-skip of the
/// precise sum, and the final fold of this CPU's count. Not exported
/// upstream, but globally visible for built-in callers.
///
/// # Safety
/// `fbc` must point at a valid initialized percpu_counter.
#[no_mangle]
pub unsafe extern "C" fn __percpu_counter_limited_add(
    fbc: *mut bindings::percpu_counter,
    limit: i64,
    amount: i64,
    batch: i32,
) -> bool {
    unsafe {
        if amount == 0 {
            return true;
        }

        let flags = bindings::local_irq_save();
        let unknown = batch_times_online_cpus(batch);
        let counters = counters_ptr(fbc);
        let mut count = pcc_local_cpu_read(counters) as i64;

        // Skip taking the lock when safe.
        if count.wrapping_add(amount).wrapping_abs() <= batch as i64
            && ((amount > 0 && (*fbc).count.wrapping_add(unknown) <= limit)
                || (amount < 0 && (*fbc).count.wrapping_sub(unknown) >= limit))
        {
            pcc_this_cpu_add(counters, amount as i32);
            bindings::local_irq_restore(flags);
            return true;
        }

        let lock = core::ptr::addr_of_mut!((*fbc).lock);
        bindings::raw_spin_lock(lock);
        count = (*fbc).count.wrapping_add(amount);
        let mut good = false;

        // Skip percpu_counter_sum() when safe.
        if amount > 0 {
            if count.wrapping_sub(unknown) > limit {
                bindings::raw_spin_unlock(lock);
                bindings::local_irq_restore(flags);
                return false;
            }
            if count.wrapping_add(unknown) <= limit {
                good = true;
            }
        } else {
            if count.wrapping_add(unknown) < limit {
                bindings::raw_spin_unlock(lock);
                bindings::local_irq_restore(flags);
                return false;
            }
            if count.wrapping_sub(unknown) >= limit {
                good = true;
            }
        }

        if !good {
            let mut cpu = 0;
            while cpu < nr_cpu_ids() {
                if cpu_online_or_dying(cpu) {
                    let pcount = pcc_per_cpu_ptr(counters, cpu);
                    count = count.wrapping_add(*pcount as i64);
                }
                cpu += 1;
            }
            if amount > 0 {
                if count > limit {
                    bindings::raw_spin_unlock(lock);
                    bindings::local_irq_restore(flags);
                    return false;
                }
            } else if count < limit {
                bindings::raw_spin_unlock(lock);
                bindings::local_irq_restore(flags);
                return false;
            }
        }

        count = pcc_local_cpu_read(counters) as i64;
        (*fbc).count = (*fbc).count.wrapping_add(count.wrapping_add(amount));
        pcc_local_cpu_sub(counters, count as i32);
        bindings::raw_spin_unlock(lock);
        bindings::local_irq_restore(flags);
        true
    }
}

struct PercpuCounterModule;

impl kernel::Module for PercpuCounterModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        unsafe {
            // module_init ordering is preserved exactly: this module init
            // lands in .initcall6.init like the upstream module_init.
            let ret = bindings::pcc_cpuhp_setup_state(
                bindings::cpuhp_state_CPUHP_AP_ONLINE_DYN,
                b"lib/percpu_cnt:online\0".as_ptr().cast(),
                Some(compute_batch_value),
                None,
            );
            bindings::WARN_ON(ret < 0);
            let ret = bindings::pcc_cpuhp_setup_state_nocalls(
                bindings::cpuhp_state_CPUHP_PERCPU_CNT_DEAD,
                b"lib/percpu_cnt:dead\0".as_ptr().cast(),
                None,
                Some(percpu_counter_cpu_dead),
            );
            bindings::WARN_ON(ret < 0);
        }
        Ok(Self)
    }
}

module! {
    type: PercpuCounterModule,
    name: "percpu_counter",
    authors: ["David S. Miller", "Alexey Kuznetsov", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Fast batching percpu counters in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(percpu_counter_rust)]
mod tests {
    use super::*;

    unsafe fn alloc_fbc() -> *mut bindings::percpu_counter {
        // SAFETY: primitive allocator contract; zeroed storage is valid for
        // initialization by __percpu_counter_init_many.
        unsafe {
            let size = core::mem::size_of::<bindings::percpu_counter>();
            let p = bindings::kmalloc_track_caller(size, bindings::GFP_KERNEL)
                as *mut bindings::percpu_counter;
            if !p.is_null() {
                core::ptr::write_bytes(p as *mut u8, 0, size);
            }
            p
        }
    }

    unsafe fn init_one(fbc: *mut bindings::percpu_counter, amount: i64) {
        // SAFETY: static lock class mirrors the upstream percpu_counter_init
        // macro's static key.
        let rc = unsafe {
            __percpu_counter_init_many(
                fbc,
                amount,
                bindings::GFP_KERNEL,
                1,
                kernel::static_lock_class!().as_ptr(),
            )
        };
        assert_eq!(rc, 0);
    }

    unsafe fn destroy(fbc: *mut bindings::percpu_counter) {
        unsafe {
            percpu_counter_destroy_many(fbc, 1);
            bindings::kfree(fbc as *const c_void);
        }
    }

    #[test]
    fn init_set_and_read_exact_baseline() {
        unsafe {
            let fbc = alloc_fbc();
            assert!(!fbc.is_null());
            init_one(fbc, 100);
            assert!(!(*fbc).counters.is_null());
            // percpu_counter_read() is the plain count read.
            assert_eq!((*fbc).count, 100);
            // Immediately after init every percpu slot is zero, so the exact
            // sum equals the initial amount.
            assert_eq!(__percpu_counter_sum(fbc), 100);

            percpu_counter_set(fbc, 42);
            assert_eq!((*fbc).count, 42);
            assert_eq!(__percpu_counter_sum(fbc), 42);
            destroy(fbc);
        }
    }

    #[test]
    fn add_below_batch_accumulates_exactly_in_sum() {
        unsafe {
            let fbc = alloc_fbc();
            init_one(fbc, 0);
            let batch = batch_value();
            // Small adds stay in the percpu slots: the approximate read may
            // deviate, but the exact sum must always account for everything.
            for _ in 0..10 {
                percpu_counter_add_batch(fbc, 1, batch);
            }
            assert_eq!(__percpu_counter_sum(fbc), 10);
            percpu_counter_add_batch(fbc, -4, batch);
            assert_eq!(__percpu_counter_sum(fbc), 6);
            destroy(fbc);
        }
    }

    #[test]
    fn large_adds_fold_into_global_count_exactly() {
        unsafe {
            let fbc = alloc_fbc();
            init_one(fbc, 0);
            let batch = batch_value();
            // An amount beyond the batch forces the slow-path fold, making
            // even the approximate read exact afterwards.
            let big = batch as i64 + 5;
            percpu_counter_add_batch(fbc, big, batch);
            assert_eq!(__percpu_counter_sum(fbc), big);
            assert_eq!((*fbc).count, big);
            percpu_counter_add_batch(fbc, -big, batch);
            assert_eq!(__percpu_counter_sum(fbc), 0);
            destroy(fbc);
        }
    }

    #[test]
    fn sync_folds_this_cpu_count() {
        unsafe {
            let fbc = alloc_fbc();
            init_one(fbc, 0);
            let batch = batch_value();
            percpu_counter_add_batch(fbc, 1, batch);
            percpu_counter_sync(fbc);
            // After sync, this CPU's slot is folded; the global read is exact.
            assert_eq!((*fbc).count, 1);
            assert_eq!(__percpu_counter_sum(fbc), 1);
            destroy(fbc);
        }
    }

    #[test]
    fn compare_reports_ordering_exactly() {
        unsafe {
            let fbc = alloc_fbc();
            init_one(fbc, 50);
            let batch = batch_value();
            assert_eq!(__percpu_counter_compare(fbc, 49, batch), 1);
            assert_eq!(__percpu_counter_compare(fbc, 50, batch), 0);
            assert_eq!(__percpu_counter_compare(fbc, 51, batch), -1);
            destroy(fbc);
        }
    }

    #[test]
    fn limited_add_enforces_limit_exactly() {
        unsafe {
            let fbc = alloc_fbc();
            init_one(fbc, 0);
            let batch = batch_value();
            // Within limit: accepted and accounted.
            assert!(percpu_counter_add_limited(fbc, 100, 60, batch));
            assert_eq!(__percpu_counter_sum(fbc), 60);
            // Beyond limit: rejected and unchanged.
            assert!(!percpu_counter_add_limited(fbc, 100, 60, batch));
            assert_eq!(__percpu_counter_sum(fbc), 60);
            assert!(percpu_counter_add_limited(fbc, 100, 40, batch));
            assert_eq!(__percpu_counter_sum(fbc), 100);
            // Negative direction: limit 0 floor.
            assert!(!percpu_counter_add_limited(fbc, 0, -101, batch));
            assert_eq!(__percpu_counter_sum(fbc), 100);
            assert!(percpu_counter_add_limited(fbc, 0, -100, batch));
            assert_eq!(__percpu_counter_sum(fbc), 0);
            // Zero amount is a no-op success.
            assert!(percpu_counter_add_limited(fbc, 0, 0, batch));
            destroy(fbc);
        }
    }

    #[test]
    fn limited_add_fast_path_stays_in_local_counter() {
        unsafe {
            let fbc = alloc_fbc();
            init_one(fbc, 0);
            let batch = batch_value();
            // A tiny positive amount with an inexhaustible positive limit must
            // take the lockless fast path: the exact sum changes immediately,
            // while the approximate global count remains unchanged until a
            // batch boundary or sync.
            assert!(percpu_counter_add_limited(fbc, i64::MAX, 1, batch));
            assert_eq!((*fbc).count, 0);
            assert_eq!(__percpu_counter_sum(fbc), 1);
            // The corresponding negative fast path uses this_cpu_add with a
            // negative amount and likewise leaves the global count untouched.
            assert!(percpu_counter_add_limited(fbc, i64::MIN, -1, batch));
            assert_eq!((*fbc).count, 0);
            assert_eq!(__percpu_counter_sum(fbc), 0);
            destroy(fbc);
        }
    }

    #[test]
    fn batch_times_online_cpus_uses_unsigned_32bit_width() {
        unsafe {
            let online = bindings::pcc_num_online_cpus();
            for batch in [32, i32::MAX, i32::MIN, -1] {
                // C converts the signed batch to unsigned int because
                // num_online_cpus() is unsigned int; the multiplication wraps
                // modulo 2^32 and is then zero-extended into s64.
                let expected = ((batch as u32 as u64).wrapping_mul(online as u64)
                    & 0xffff_ffff) as i64;
                assert_eq!(batch_times_online_cpus(batch), expected);
            }
        }
    }

    // Wrapper mirroring the upstream percpu_counter_limited_add inline shape
    // for readability of the test expectations.
    unsafe fn percpu_counter_add_limited(
        fbc: *mut bindings::percpu_counter,
        limit: i64,
        amount: i64,
        batch: i32,
    ) -> bool {
        unsafe { __percpu_counter_limited_add(fbc, limit, amount, batch) }
    }

    #[test]
    fn init_many_shares_one_allocation_and_destroy_nulls() {
        unsafe {
            let total = 3usize;
            let size = core::mem::size_of::<bindings::percpu_counter>() * total;
            let mem = bindings::kmalloc_track_caller(size, bindings::GFP_KERNEL)
                as *mut bindings::percpu_counter;
            assert!(!mem.is_null());
            core::ptr::write_bytes(mem as *mut u8, 0, size);
            let rc = __percpu_counter_init_many(
                mem,
                7,
                bindings::GFP_KERNEL,
                total as u32,
                kernel::static_lock_class!().as_ptr(),
            );
            assert_eq!(rc, 0);
            // Every counter starts at the initial amount and slots are
            // distinct but share the base allocation.
            let mut i = 0usize;
            while i < total {
                let slot = mem.add(i);
                assert!(!(*slot).counters.is_null());
                assert_eq!((*slot).count, 7);
                assert_eq!(__percpu_counter_sum(slot), 7);
                i += 1;
            }
            assert_ne!((*mem).counters, (*mem.add(1)).counters);
            // The shared allocation is one percpu region: slots are adjacent
            // counter-sized strides apart.
            assert_eq!(
                (*mem.add(1)).counters as usize - (*mem).counters as usize,
                core::mem::size_of::<i32>().max(core::mem::align_of::<i32>())
            );

            percpu_counter_destroy_many(mem, total as u32);
            let mut i = 0usize;
            while i < total {
                assert!((*mem.add(i)).counters.is_null());
                i += 1;
            }
            bindings::kfree(mem as *const c_void);
        }
    }
}
