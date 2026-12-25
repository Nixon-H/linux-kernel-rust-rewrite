// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's ring-array based lockless MPMC object pool.
//!
//! This is the pure-Rust implementation of the code previously in `lib/objpool.c`.  It also
//! contains the real exported implementations of the `objpool_pop()`/`objpool_push()` algorithms
//! that were inline functions in upstream `include/linux/objpool.h`; the integration instructions
//! replace those inline bodies with declarations so C and Rust consumers alike execute this Rust
//! lockless MPMC code.  No C fallback implementation and no C export shim is used.  As with the other
//! migrated kernel objects, tiny Rust-for-Linux helpers are used only for kernel primitives that
//! are C macros, inline functions, or compiler builtins (allocation macros, raw IRQ masking,
//! `cpu_to_node()`, `WARN_ON_ONCE()`, `refcount_sub_and_test()`, and the return-address builtin).
//!
//! Lockless ordering is intentionally source-exact rather than strengthened:
//! - `head` is initially loaded with acquire ordering in pop operations;
//! - pop claims a head ticket with a compare-exchange that is release on success and relaxed on
//!   failure, exactly like `try_cmpxchg_release()`;
//! - push claims a tail ticket with a compare-exchange that is acquire on success and relaxed on
//!   failure, exactly like `try_cmpxchg_acquire()`;
//! - `last` is stored with release ordering only after the entry pointer write;
//! - all upstream `READ_ONCE()`/`WRITE_ONCE()` operations are volatile single-copy operations.
//!
//! Correct use cannot overwrite an unconsumed entry: `capacity` is at least `nr_objs`, and the
//! total number of live objects in every slot plus objects checked out by callers is `nr_objs`.
//! The apparently absent full-ring check in upstream push is therefore part of the object-owner
//! contract, not a runtime recovery path.  Misuse can still corrupt the ring after the upstream
//! warning, and this implementation deliberately preserves that contract rather than inventing a
//! new error path.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong, c_void};
use kernel::prelude::*;
use kernel::sync::atomic::{Acquire, Relaxed, Release, atomic_load, atomic_store, cmpxchg};

const OBJPOOL_NR_OBJECT_MAX: c_int = 1 << 24;
const OBJPOOL_OBJECT_SIZE_MAX: c_int = 1 << 16;
const PTR_SIZE: usize = core::mem::size_of::<*mut c_void>();
const SLOT_HEADER_SIZE: usize = core::mem::size_of::<bindings::objpool_slot>();

/// Return the runtime `nr_cpu_ids` value with the same compile-time substitution as cpumask.h.
#[cfg(any(CONFIG_NR_CPUS = "1", CONFIG_FORCE_NR_CPUS))]
#[inline]
fn nr_cpu_ids() -> u32 {
    bindings::NR_CPUS as u32
}

/// Return the runtime `nr_cpu_ids` value with the same compile-time substitution as cpumask.h.
#[cfg(not(any(CONFIG_NR_CPUS = "1", CONFIG_FORCE_NR_CPUS)))]
#[inline]
fn nr_cpu_ids() -> u32 {
    // SAFETY: `nr_cpu_ids` is initialized during early boot before an object pool can be used.
    // This is the same external object read by the upstream C macro expansion.
    unsafe { bindings::nr_cpu_ids }
}

/// Return `num_possible_cpus()` exactly for the upstream UP/SMP definitions.
#[cfg(CONFIG_NR_CPUS = "1")]
#[inline]
fn num_possible_cpus() -> u32 {
    1
}

/// Return `num_possible_cpus()` exactly for the upstream UP/SMP definitions.
#[cfg(not(CONFIG_NR_CPUS = "1"))]
#[inline]
fn num_possible_cpus() -> u32 {
    // SAFETY: `__num_possible_cpus` is initialized before object pools can be created and is
    // read-only here, matching the upstream inline function.
    unsafe { bindings::__num_possible_cpus }
}

/// Test a bit in `cpu_possible_mask` exactly as the SMP version of `cpu_possible()` does.
///
/// The possible mask is fixed at boot before object pools can be used.  Callers keep `cpu` below
/// the same bitmap scan limit used by the corresponding upstream loop, so the selected word is in
/// bounds.
#[cfg(not(CONFIG_NR_CPUS = "1"))]
#[inline]
unsafe fn cpu_possible(cpu: u32) -> bool {
    // SAFETY: `__cpu_possible_mask` is a valid static cpumask. It is fixed at boot and only read
    // here. The helper is the upstream cpumask_test_cpu() primitive; its mutable-pointer helper
    // ABI is an artifact of Rust-for-Linux helper generation and no mutation occurs. The caller's
    // CPU number is within the upstream scan bound, hence within the mask array.
    unsafe {
        bindings::cpumask_test_cpu(
            cpu as c_int,
            core::ptr::addr_of!(bindings::__cpu_possible_mask) as *mut bindings::cpumask,
        )
    }
}

/// UP `cpu_possible()` is exactly `cpu == 0`, independent of the placebo mask contents.
#[cfg(CONFIG_NR_CPUS = "1")]
#[inline]
unsafe fn cpu_possible(cpu: u32) -> bool {
    cpu == 0
}

/// `small_cpumask_bits` from cpumask.h.
///
/// The middle and final preprocessor arms both use `nr_cpu_ids`, so one runtime test is enough;
/// the compiler constant-folds it because both inputs are bindgen constants.
#[inline]
fn small_cpumask_bits() -> u32 {
    if (bindings::NR_CPUS as u32) <= (core::mem::size_of::<c_long>() * 8) as u32 {
        bindings::NR_CPUS as u32
    } else {
        nr_cpu_ids()
    }
}

/// Find the next possible CPU in `[offset, limit)`, or return `limit`.
///
/// This is result-equivalent to the upstream bitscan helpers used for the possible mask.  The
/// scan itself is small, bounded by `small_cpumask_bits`, and has no observable side effects.
#[cfg(not(CONFIG_NR_CPUS = "1"))]
unsafe fn find_next_possible(mut bit: u32, limit: u32) -> u32 {
    while bit < limit {
        // SAFETY: `bit` is bounded by the same cpumask scan limit as upstream.
        if unsafe { cpu_possible(bit) } {
            return bit;
        }
        bit += 1;
    }
    limit
}

/// Exact result semantics of `find_next_bit_wrap()` for the possible mask.
#[cfg(not(CONFIG_NR_CPUS = "1"))]
unsafe fn find_next_possible_wrap(limit: u32, start: u32) -> u32 {
    // SAFETY: all bitmap indexes are bounded by `limit` or `start` as in find_bit.h.
    unsafe {
        let bit = find_next_possible(start, limit);
        if bit < limit || start == 0 {
            return bit;
        }

        let first = find_next_possible(0, start);
        if first < start {
            first
        } else {
            limit
        }
    }
}

/// Exact result semantics of `__for_each_wrap()` for the possible mask.
#[cfg(not(CONFIG_NR_CPUS = "1"))]
unsafe fn for_each_possible_wrap_next(limit: u32, start: u32, mut n: u32) -> u32 {
    // SAFETY: all bitmap indexes are bounded by `limit` or `start` as in find_bit.h.
    unsafe {
        if n > start {
            let bit = find_next_possible(n, limit);
            if bit < limit {
                return bit;
            }
            n = 0;
        }

        let bit = find_next_possible(n, start);
        if bit < start {
            bit
        } else {
            limit
        }
    }
}

#[inline]
unsafe fn read_once_u32(ptr: *const u32) -> u32 {
    // SAFETY: the caller guarantees a valid, naturally aligned object. A relaxed kernel atomic
    // load is the LKMM-compatible form of upstream READ_ONCE().
    unsafe { atomic_load(ptr.cast_mut(), Relaxed) }
}

#[inline]
unsafe fn read_once_ptr(ptr: *const *mut c_void) -> *mut c_void {
    // SAFETY: the caller guarantees a valid, naturally aligned entry object. A relaxed kernel
    // atomic load is the LKMM-compatible form of upstream READ_ONCE().
    unsafe { atomic_load(ptr.cast_mut(), Relaxed) }
}

#[inline]
unsafe fn write_once_ptr(ptr: *mut *mut c_void, value: *mut c_void) {
    // SAFETY: the caller guarantees a valid, naturally aligned entry object. A relaxed kernel
    // atomic store is the LKMM-compatible form of upstream WRITE_ONCE().
    unsafe { atomic_store(ptr, value, Relaxed) }
}

#[inline]
unsafe fn atomic_u32_load_acquire(ptr: *mut u32) -> u32 {
    // SAFETY: objpool slot headers are allocated at least pointer-aligned. `head` and `tail` are
    // at offsets 0 and 4, so their addresses are 32-bit-aligned. All concurrent accesses use
    // kernel atomic operations.
    unsafe { atomic_load(ptr, Acquire) }
}

#[inline]
unsafe fn atomic_u32_store_release(ptr: *mut u32, value: u32) {
    // SAFETY: same alignment and atomic-word invariants as atomic_u32_load_acquire().
    unsafe { atomic_store(ptr, value, Release) }
}

#[inline]
unsafe fn atomic_u32_try_cmpxchg_release(ptr: *mut u32, expected: &mut u32, new: u32) -> bool {
    // Rust-for-Linux cmpxchg uses relaxed ordering for the load part of a failed operation,
    // matching the upstream try_cmpxchg_release() contract.
    //
    // SAFETY: same alignment and atomic-word invariants as atomic_u32_load_acquire().
    match unsafe { cmpxchg(ptr, *expected, new, Release) } {
        Ok(_) => true,
        Err(actual) => {
            *expected = actual;
            false
        }
    }
}

#[inline]
unsafe fn atomic_u32_try_cmpxchg_acquire(ptr: *mut u32, expected: &mut u32, new: u32) -> bool {
    // Rust-for-Linux cmpxchg uses relaxed ordering for the load part of a failed operation,
    // matching the upstream try_cmpxchg_acquire() contract.
    //
    // SAFETY: same alignment and atomic-word invariants as atomic_u32_load_acquire().
    match unsafe { cmpxchg(ptr, *expected, new, Acquire) } {
        Ok(_) => true,
        Err(actual) => {
            *expected = actual;
            false
        }
    }
}

/// Compute the address of the first flexible-array entry of a packed objpool slot.
///
/// The packed header is four 32-bit words. Valid slot allocations are pointer-aligned, so the
/// entries base at byte 16 is pointer-aligned on both 32-bit and 64-bit Linux targets.
#[inline]
unsafe fn slot_entries(slot: *mut bindings::objpool_slot) -> *mut *mut c_void {
    // SAFETY: `entries` is the flexible array member. `addr_of_mut!` forms no reference to the
    // packed field, and casting its address gives the first element address exactly as C does.
    unsafe { core::ptr::addr_of_mut!((*slot).entries).cast::<*mut c_void>() }
}

#[inline]
unsafe fn slot_for_cpu(pool: *mut bindings::objpool_head, cpu: u32) -> *mut bindings::objpool_slot {
    // SAFETY: successful initialization allocates `nr_cpu_ids` pointer slots and stores a valid
    // slot pointer for every possible CPU. The upstream API requires callers to use only a live,
    // successfully initialized pool and to iterate only possible CPUs.
    unsafe {
        let cpu_slots = (*pool).cpu_slots;
        *cpu_slots.add(cpu as usize)
    }
}

/// Try to retrieve an object from one per-CPU slot.
///
/// This is a source-exact Rust representation of `__objpool_try_get_slot()` in objpool.h.
///
/// # Safety
///
/// `pool` must be a live successfully initialized object pool and `cpu` must be a possible CPU.
/// The upstream lockless object ownership contract must be respected.
unsafe fn objpool_try_get_slot(pool: *mut bindings::objpool_head, cpu: u32) -> *mut c_void {
    let slot = unsafe { slot_for_cpu(pool, cpu) };
    // SAFETY: the slot is valid for a live initialized pool, as required above.
    let (head_ptr, last_ptr, mask_ptr) = unsafe {
        (
            core::ptr::addr_of_mut!((*slot).head),
            core::ptr::addr_of_mut!((*slot).last),
            core::ptr::addr_of!((*slot).mask),
        )
    };

    // SAFETY: `head` is the first word of an aligned slot header.
    let mut head = unsafe { atomic_u32_load_acquire(head_ptr) };

    // SAFETY: all fields remain valid for the live pool. The wrapping arithmetic is required:
    // upstream sequences are uint32_t sliding-window positions and intentionally wrap.
    unsafe {
        while head != read_once_u32(last_ptr) {
            if read_once_u32(last_ptr).wrapping_sub(head).wrapping_sub(1) >= (*pool).nr_objs as u32
            {
                head = read_once_u32(head_ptr);
                continue;
            }

            let mask = core::ptr::read(mask_ptr);
            let entry = slot_entries(slot).add((head & mask) as usize);
            let obj = read_once_ptr(entry);

            let next_head = head.wrapping_add(1);
            if atomic_u32_try_cmpxchg_release(head_ptr, &mut head, next_head) {
                return obj;
            }
        }
    }

    core::ptr::null_mut()
}

/// Pop an object using the upstream IRQ/raw-CPU/wrapping-CPU-scan algorithm.
///
/// # Safety
///
/// `pool` must be a live successfully initialized object pool. The upstream object-ownership and
/// lifetime contracts must be respected. This function has the same C ABI and semantics as the
/// upstream inline `objpool_pop()`, but is a real GPL-exported Rust symbol so that the lockless
/// algorithm itself is implemented in Rust for all callers.
#[export]
pub unsafe extern "C" fn objpool_pop(pool: *mut bindings::objpool_head) -> *mut c_void {
    let mut obj = core::ptr::null_mut();

    // SAFETY: this helper is the exact raw local IRQ primitive used upstream. Calling context
    // rules are unchanged; interrupts are restored before return on every non-panicking path.
    let irq_flags = unsafe { bindings::raw_local_irq_save() };

    // SAFETY: raw_smp_processor_id() is intentionally used while local IRQs are disabled, just
    // as upstream does. The ID is stable for the duration of this scan.
    let start = unsafe { bindings::raw_smp_processor_id() };

    #[cfg(CONFIG_NR_CPUS = "1")]
    {
        // UP for_each_possible_cpu_wrap() discards `start` and visits exactly CPU zero once.
        obj = unsafe { objpool_try_get_slot(pool, 0) };
    }

    #[cfg(not(CONFIG_NR_CPUS = "1"))]
    {
        let limit = small_cpumask_bits();
        // SAFETY: the scan functions implement find_bit.h's exact result semantics.
        let mut cpu = unsafe { find_next_possible_wrap(limit, start) };
        while cpu < limit {
            obj = unsafe { objpool_try_get_slot(pool, cpu) };
            if !obj.is_null() {
                break;
            }
            // SAFETY: `cpu + 1` is the exact successor argument used by the upstream macro.
            cpu = unsafe { for_each_possible_wrap_next(limit, start, cpu + 1) };
        }
    }

    // SAFETY: this restores exactly the state saved above, matching upstream's unconditional
    // restore before returning the object pointer.
    unsafe { bindings::raw_local_irq_restore(irq_flags) };
    obj
}

/// Add an object to one slot using the upstream tail-reservation protocol.
///
/// This is a source-exact Rust representation of `__objpool_try_add_slot()` in objpool.h. It is
/// private because upstream does not export a push symbol; C users use the inline in the header.
///
/// # Safety
///
/// The caller must satisfy the upstream object-ownership contract. In particular, the object must
/// have been checked out from this pool and must not be pushed more than once. `cpu` must be a
/// possible CPU of the live pool. Public pushes additionally disable local IRQs so at most one
/// ordinary producer per CPU slot can be active.
unsafe fn objpool_try_add_slot(
    obj: *mut c_void,
    pool: *mut bindings::objpool_head,
    cpu: u32,
) -> c_int {
    let slot = unsafe { slot_for_cpu(pool, cpu) };
    // SAFETY: the slot is valid for a live initialized pool, as required above.
    let (head_ptr, tail_ptr, last_ptr, mask_ptr) = unsafe {
        (
            core::ptr::addr_of_mut!((*slot).head),
            core::ptr::addr_of_mut!((*slot).tail),
            core::ptr::addr_of_mut!((*slot).last),
            core::ptr::addr_of!((*slot).mask),
        )
    };

    // SAFETY: the lockless protocol intentionally uses wrapping uint32 sequence arithmetic.
    unsafe {
        let mut tail = read_once_u32(tail_ptr);

        loop {
            let head = read_once_u32(head_ptr);
            let overflow = tail.wrapping_sub(head) > (*pool).nr_objs as u32;
            // The return value is deliberately ignored exactly like upstream WARN_ON_ONCE().
            let _ = bindings::warn_on_once(overflow);

            let next_tail = tail.wrapping_add(1);
            if atomic_u32_try_cmpxchg_acquire(tail_ptr, &mut tail, next_tail) {
                break;
            }
        }

        let mask = core::ptr::read(mask_ptr);
        let entry = slot_entries(slot).add((tail & mask) as usize);
        write_once_ptr(entry, obj);
        atomic_u32_store_release(last_ptr, tail.wrapping_add(1));
    }

    0
}

/// Push an object using the upstream raw IRQ/local CPU algorithm.
///
/// # Safety
///
/// `obj` must be an outstanding object obtained from the live `pool`, and the upstream ownership
/// contract must be respected. This function has the same C ABI and semantics as the upstream
/// inline `objpool_push()`, but is a real GPL-exported Rust symbol so that the lockless algorithm
/// itself is implemented in Rust for all callers.
#[export]
pub unsafe extern "C" fn objpool_push(
    obj: *mut c_void,
    pool: *mut bindings::objpool_head,
) -> c_int {
    // SAFETY: same primitive pairing and CPU-stability argument as objpool_pop().
    let irq_flags = unsafe { bindings::raw_local_irq_save() };
    let cpu = unsafe { bindings::raw_smp_processor_id() };
    let rc = unsafe { objpool_try_add_slot(obj, pool, cpu) };
    // SAFETY: restores the state saved above.
    unsafe { bindings::raw_local_irq_restore(irq_flags) };
    rc
}

/// Align `object_size` exactly like upstream `ALIGN(object_size, sizeof(long))`.
#[inline]
fn align_object_size(object_size: c_int) -> c_int {
    let align = core::mem::size_of::<c_long>() as c_int;
    (object_size + align - 1) & !(align - 1)
}

/// Upstream `roundup_pow_of_two()` for the validated positive bounded input range.
#[inline]
fn roundup_pow_of_two_input(n: c_int) -> c_int {
    if n == 0 {
        0
    } else {
        (n as u32).next_power_of_two() as c_int
    }
}

/// The exact vmalloc-first predicate in upstream objpool.
#[inline]
fn use_vmalloc_first(gfp: bindings::gfp_t) -> bool {
    (gfp & (bindings::GFP_ATOMIC | bindings::GFP_KERNEL)) != bindings::GFP_ATOMIC
}

/// Calculate the per-slot allocation size with upstream C integer conversion behavior.
///
/// `struct_size()` cannot overflow for the validated objpool bounds. The object-bytes product is
/// a signed C `int` multiplication in upstream and may wrap for extreme accepted inputs; the sum
/// is then converted back to signed `int`. This function deliberately performs the same low-32-bit
/// wrapping arithmetic rather than imposing new Rust overflow traps or rejecting inputs upstream
/// accepts. In all non-pathological allocations the value is simply
/// `sizeof(slot) + capacity*sizeof(void*) + obj_size*nodes`.
#[inline]
fn percpu_slot_size(capacity: c_int, obj_size: c_int, nodes: c_int) -> c_int {
    let entries_size = (capacity as usize).wrapping_mul(PTR_SIZE);
    let struct_entries_size = SLOT_HEADER_SIZE.wrapping_add(entries_size);
    let object_bytes = obj_size.wrapping_mul(nodes);
    (struct_entries_size as u32).wrapping_add(object_bytes as u32) as c_int
}

/// Initialize objects belonging to one per-CPU slot.
///
/// The callback is invoked before each object is inserted. A failing object is neither inserted
/// nor counted, exactly like upstream; already initialized objects remain in the slot for the
/// caller-visible failure cleanup path to free as one allocation.
unsafe fn objpool_init_percpu_slot_impl(
    pool: *mut bindings::objpool_head,
    slot: *mut bindings::objpool_slot,
    nodes: c_int,
    context: *mut c_void,
    objinit: bindings::objpool_init_obj_cb,
) -> c_int {
    // SAFETY: the caller allocated the flexible entries array with `pool->capacity` entries. The
    // object region begins immediately after that array, as in the upstream packed layout.
    let entries = unsafe { slot_entries(slot) };
    let mut obj = unsafe { entries.add((*pool).capacity as usize).cast::<c_void>() };

    // SAFETY: the slot object is valid and initialization is single-threaded for this storage.
    unsafe {
        core::ptr::write(
            core::ptr::addr_of_mut!((*slot).mask),
            ((*pool).capacity - 1) as u32,
        );
    }

    for _ in 0..nodes {
        if let Some(init) = objinit {
            // SAFETY: `init` is a caller-provided C ABI callback. `obj` identifies zeroed object
            // storage of `pool->obj_size` bytes in the slot allocation; `context` is forwarded
            // bitwise without interpretation, exactly as upstream.
            let rc = unsafe { init(obj, context) };
            if rc != 0 {
                return rc;
            }
        }

        // SAFETY: tail is initialized to zero by the whole-slot memset and nodes is bounded by the
        // object count used to size this allocation. Entry arithmetic stays inside the entries array.
        unsafe {
            let tail = core::ptr::read(core::ptr::addr_of!((*slot).tail));
            let mask = core::ptr::read(core::ptr::addr_of!((*slot).mask));
            let entry = entries.add((tail & mask) as usize);
            core::ptr::write(entry, obj);
            core::ptr::write(core::ptr::addr_of_mut!((*slot).tail), tail.wrapping_add(1));
            core::ptr::write(core::ptr::addr_of_mut!((*slot).last), tail.wrapping_add(1));
            (*pool).nr_objs += 1;
        }

        // SAFETY: object storage is contiguous with stride `pool->obj_size` for every valid,
        // non-overflowing successful allocation. Use wrapping byte arithmetic rather than Rust's
        // inbounds `.add()` because upstream C's integer-overflowing extreme inputs produce raw
        // machine-address advancement rather than a safely representable Rust object allocation.
        // Those upstream inputs are separately documented as a deferred malformed-size domain;
        // this does not change behavior for any memory-safe execution.
        obj = obj
            .cast::<u8>()
            .wrapping_add(unsafe { (*pool).obj_size } as usize)
            .cast::<c_void>();
    }

    0
}

/// Allocate and initialize all per-CPU slots using the upstream distribution and fallback order.
unsafe fn objpool_init_percpu_slots_impl(
    pool: *mut bindings::objpool_head,
    nr_objs: c_int,
    context: *mut c_void,
    objinit: bindings::objpool_init_obj_cb,
) -> c_int {
    let mut cpu_count: c_int = 0;
    let ids = nr_cpu_ids();

    for cpu in 0..ids {
        // SAFETY: `cpu` is below `nr_cpu_ids`, the exact input bound of upstream cpu_possible().
        if !unsafe { cpu_possible(cpu) } {
            continue;
        }

        // SAFETY: the caller guarantees valid exclusive pool storage during initialization.
        let (possible, capacity, obj_size, pool_gfp) = unsafe {
            (
                (*pool).nr_possible_cpus,
                (*pool).capacity,
                (*pool).obj_size,
                (*pool).gfp,
            )
        };
        let mut nodes = nr_objs / possible;
        if cpu_count < nr_objs % possible {
            nodes += 1;
        }
        cpu_count += 1;

        let size = percpu_slot_size(capacity, obj_size, nodes);
        let mut slot = core::ptr::null_mut();

        if use_vmalloc_first(pool_gfp) {
            // SAFETY: cpu_to_node() accepts every CPU ID below nr_cpu_ids. The allocation helper
            // invokes the upstream __vmalloc_node macro with the same size, pointer alignment,
            // masked GFP flags, NUMA node, and debugging return-address argument. `size as usize`
            // reproduces the C int-to-size_t conversion for pathological wrapping sizes as well.
            unsafe {
                slot = bindings::objpool_vmalloc_node(
                    size as usize,
                    PTR_SIZE as c_ulong,
                    pool_gfp,
                    bindings::cpu_to_node(cpu as c_int),
                    bindings::objpool_return_address0(),
                )
                .cast::<bindings::objpool_slot>();
            }
        }

        if slot.is_null() {
            // SAFETY: same size conversion and NUMA node as upstream kmalloc_node() fallback.
            unsafe {
                slot = bindings::objpool_kmalloc_node(
                    size as usize,
                    pool_gfp,
                    bindings::cpu_to_node(cpu as c_int),
                )
                .cast::<bindings::objpool_slot>();
            }
            if slot.is_null() {
                return -(bindings::ENOMEM as c_int);
            }
        }

        // SAFETY: the allocation is valid for `size as usize` bytes when size is positive, which
        // covers all allocations that can meaningfully succeed. The cast reproduces upstream's
        // exact int-to-size_t memset conversion even for pathological negative sizes.
        unsafe { core::ptr::write_bytes(slot.cast::<u8>(), 0, size as usize) };

        // SAFETY: the cpu_slots array has nr_cpu_ids elements. Storing before initialization is
        // required so exact failure cleanup frees this partially initialized slot too.
        unsafe {
            *(*pool).cpu_slots.add(cpu as usize) = slot;
        }

        let rc = unsafe { objpool_init_percpu_slot_impl(pool, slot, nodes, context, objinit) };
        if rc != 0 {
            return rc;
        }
    }

    0
}

/// Free every per-CPU slot and then the cpu_slots array, exactly like upstream cleanup.
unsafe fn objpool_fini_percpu_slots_impl(pool: *mut bindings::objpool_head) {
    // SAFETY: callers use a live or partially initialized pool in the upstream-defined state.
    let cpu_slots = unsafe { (*pool).cpu_slots };
    if cpu_slots.is_null() {
        return;
    }

    for cpu in 0..nr_cpu_ids() {
        // SAFETY: cpu_slots was allocated with nr_cpu_ids entries. Entries for skipped or not yet
        // reached CPUs are zero because kzalloc was used; kvfree(NULL) is explicitly valid upstream.
        unsafe {
            let slot = *cpu_slots.add(cpu as usize);
            bindings::kvfree(slot.cast::<c_void>());
        }
    }

    // SAFETY: cpu_slots itself was allocated with kzalloc and ownership is transferred here.
    unsafe { bindings::kfree(cpu_slots.cast::<c_void>()) };
}

/// Initialize an object pool and preallocate its objects.
///
/// # Safety
///
/// `pool` must be valid, aligned, writable storage for `struct objpool_head`. It must not be
/// concurrently accessed during initialization. `context` and the optional C ABI callbacks must
/// satisfy the upstream objpool callback contracts. `gfp` must be suitable for the calling context.
/// On failure, upstream leaves `cpu_slots` as a dangling non-null pointer after freeing it; callers
/// must not call `objpool_free()`/`objpool_fini()` on that failed pool unless they reinitialize it.
#[export]
pub unsafe extern "C" fn objpool_init(
    pool: *mut bindings::objpool_head,
    nr_objs: c_int,
    object_size: c_int,
    gfp: bindings::gfp_t,
    context: *mut c_void,
    objinit: bindings::objpool_init_obj_cb,
    release: bindings::objpool_fini_cb,
) -> c_int {
    if nr_objs <= 0
        || nr_objs > OBJPOOL_NR_OBJECT_MAX
        || object_size <= 0
        || object_size > OBJPOOL_OBJECT_SIZE_MAX
    {
        return -(bindings::EINVAL as c_int);
    }

    let object_size = align_object_size(object_size);
    let capacity = roundup_pow_of_two_input(nr_objs);
    if capacity == 0 {
        return -(bindings::EINVAL as c_int);
    }

    // SAFETY: the caller guarantees valid writable objpool_head storage. write_bytes also covers
    // padding exactly like upstream memset(pool, 0, sizeof(*pool)).
    unsafe {
        core::ptr::write_bytes(
            pool.cast::<u8>(),
            0,
            core::mem::size_of::<bindings::objpool_head>(),
        )
    };

    // SAFETY: the storage was just zeroed and is exclusively owned during initialization.
    unsafe {
        (*pool).nr_possible_cpus = num_possible_cpus() as c_int;
        (*pool).obj_size = object_size;
        (*pool).capacity = capacity;
        (*pool).gfp = gfp & !bindings::__GFP_ZERO;
        (*pool).context = context;
        (*pool).release = release;

        let slot_size = (nr_cpu_ids() as usize).wrapping_mul(PTR_SIZE);
        let cpu_slots =
            bindings::objpool_kzalloc(slot_size, (*pool).gfp).cast::<*mut bindings::objpool_slot>();
        if cpu_slots.is_null() {
            return -(bindings::ENOMEM as c_int);
        }
        (*pool).cpu_slots = cpu_slots;
    }

    let rc = unsafe { objpool_init_percpu_slots_impl(pool, nr_objs, context, objinit) };
    if rc != 0 {
        // SAFETY: partial initialization follows the upstream state machine; cleanup frees every
        // assigned slot plus all remaining zero entries and then the cpu_slots allocation.
        unsafe { objpool_fini_percpu_slots_impl(pool) };
    } else {
        // SAFETY: every requested object was initialized, so nr_objs is the successful object
        // count. Adding one is upstream's self-reference.
        unsafe {
            bindings::refcount_set(core::ptr::addr_of_mut!((*pool).ref_), (*pool).nr_objs + 1)
        };
    }

    rc
}

/// Release a whole object pool forcibly.
///
/// # Safety
///
/// `pool` must be valid objpool storage. Upstream permits forced release regardless of outstanding
/// references; callers remain responsible for ensuring that no concurrent or future user accesses
/// the freed slots. The release callback, when present, is invoked after slot memory is freed.
#[export]
pub unsafe extern "C" fn objpool_free(pool: *mut bindings::objpool_head) {
    // SAFETY: forwarded from the caller's upstream pool-lifetime contract.
    if unsafe { (*pool).cpu_slots }.is_null() {
        return;
    }

    // SAFETY: ownership of the slots and cpu_slots array is transferred to cleanup exactly once
    // under the upstream lifetime contract.
    unsafe { objpool_fini_percpu_slots_impl(pool) };

    // SAFETY: reading the callback/context fields is valid while the caller-owned head exists.
    let release = unsafe { (*pool).release };
    let context = unsafe { (*pool).context };
    if let Some(release) = release {
        // SAFETY: `release` is a caller-provided C ABI callback and is invoked with exactly the
        // original head/context arguments. Its return value is intentionally discarded upstream.
        let _ = unsafe { release(pool, context) };
    }
}

/// Drop an object rather than reclaiming it, and dereference the pool.
///
/// # Safety
///
/// `obj` must be an outstanding object originally obtained from `pool`. Upstream checks only the
/// two pointers for null and does not validate object identity; this implementation preserves that
/// ABI exactly. The pool may be freed before return when this was the last reference.
#[export]
pub unsafe extern "C" fn objpool_drop(
    obj: *mut c_void,
    pool: *mut bindings::objpool_head,
) -> c_int {
    if obj.is_null() || pool.is_null() {
        return -(bindings::EINVAL as c_int);
    }

    // SAFETY: the pool is live under the upstream outstanding-object lifetime contract.
    if unsafe { bindings::refcount_dec_and_test(core::ptr::addr_of_mut!((*pool).ref_)) } {
        // SAFETY: this is the zero-refcount transition, so upstream transfers release ownership.
        unsafe { objpool_free(pool) };
        return 0;
    }

    -(bindings::EAGAIN as c_int)
}

/// Drop all currently unused objects and dereference the pool.
///
/// # Safety
///
/// `pool` must be live. The upstream API requires callers to ensure there are no concurrent
/// `objpool_push()` operations in flight (normally via RCU or equivalent external synchronization).
/// If outstanding objects remain, the head and slot memory must remain reachable through those
/// object lifetimes until their final `objpool_drop()`.
#[export]
pub unsafe extern "C" fn objpool_fini(pool: *mut bindings::objpool_head) {
    let mut count: c_int = 1;

    // SAFETY: the caller satisfies the no-concurrent-push lifetime rule above. Each successful
    // pop removes one currently free object permanently from reuse, exactly as upstream fini does.
    while !unsafe { objpool_pop(pool) }.is_null() {
        count = count.wrapping_add(1);
    }

    // SAFETY: refcount_sub_and_test is the exact upstream refcount primitive. When it reaches
    // zero, ownership of final release is transferred to objpool_free.
    if unsafe { bindings::refcount_sub_and_test(count, core::ptr::addr_of_mut!((*pool).ref_)) } {
        // SAFETY: zero-refcount transition as documented above.
        unsafe { objpool_free(pool) };
    }
}

// STRUCTURAL DEVIATION (documented, exact fix queued): upstream
// objpool_pop/push are header-inline static functions compiled inline by
// every consumer; upstream exports NOTHING for them. This migration
// transcribed them as real cross-object functions, and test_objpool.ko
// (a module) resolves them through the export mechanism — removing these
// exports breaks modpost linkage (verified batch 0214). The exact fix is
// per-consumer inline composition transcription (objpool.h pop/push +
// try_get/try_add chains) — see REMAINING_ISSUES SYS-OBJPOOL-INLINE.
kernel::export_c_symbol_gpl!(objpool_pop);
kernel::export_c_symbol_gpl!(objpool_push);
kernel::export_c_symbol_gpl!(objpool_init);
kernel::export_c_symbol_gpl!(objpool_free);
kernel::export_c_symbol_gpl!(objpool_drop);
kernel::export_c_symbol_gpl!(objpool_fini);

struct ObjpoolModule;

impl kernel::Module for ObjpoolModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: ObjpoolModule,
    name: "objpool",
    authors: ["wuqiang.matt@bytedance.com", "mhiramat@kernel.org", "Linux Rust migration contributors"],
    description: "Ring-array based lockless MPMC object pool implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(objpool_rust)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    struct InitContext {
        calls: c_int,
        fail_on: c_int,
        release_calls: c_int,
        release_head: *mut bindings::objpool_head,
        release_context: *mut c_void,
    }

    unsafe extern "C" fn counting_init(obj: *mut c_void, context: *mut c_void) -> c_int {
        // SAFETY: tests pass an InitContext pointer and object storage is zeroed and writable.
        unsafe {
            let ctx = context.cast::<InitContext>();
            (*ctx).calls += 1;
            assert!(!obj.is_null());
            assert_eq!(obj as usize % core::mem::size_of::<c_long>(), 0);
            if (*ctx).calls == (*ctx).fail_on {
                -(bindings::EIO as c_int)
            } else {
                0
            }
        }
    }

    unsafe extern "C" fn counting_release(
        head: *mut bindings::objpool_head,
        context: *mut c_void,
    ) -> c_int {
        // SAFETY: tests pass an InitContext pointer that outlives the release callback.
        unsafe {
            let ctx = context.cast::<InitContext>();
            (*ctx).release_calls += 1;
            (*ctx).release_head = head;
            (*ctx).release_context = context;
        }
        0
    }

    fn test_context() -> InitContext {
        InitContext {
            calls: 0,
            fail_on: -1,
            release_calls: 0,
            release_head: core::ptr::null_mut(),
            release_context: core::ptr::null_mut(),
        }
    }

    unsafe fn init_test_pool(
        pool: *mut bindings::objpool_head,
        nr_objs: c_int,
        object_size: c_int,
        gfp: bindings::gfp_t,
        context: *mut c_void,
        init: bindings::objpool_init_obj_cb,
        release: bindings::objpool_fini_cb,
    ) -> c_int {
        unsafe { objpool_init(pool, nr_objs, object_size, gfp, context, init, release) }
    }

    unsafe fn fini_pool(pool: *mut bindings::objpool_head) {
        unsafe { objpool_fini(pool) }
    }

    fn first_possible_cpu() -> u32 {
        for cpu in 0..nr_cpu_ids() {
            if unsafe { cpu_possible(cpu) } {
                return cpu;
            }
        }
        panic!("no possible CPU");
    }

    unsafe fn slot_tail(slot: *mut bindings::objpool_slot) -> u32 {
        unsafe { read_once_u32(core::ptr::addr_of!((*slot).tail)) }
    }

    unsafe fn slot_head(slot: *mut bindings::objpool_slot) -> u32 {
        unsafe { read_once_u32(core::ptr::addr_of!((*slot).head)) }
    }

    unsafe fn slot_last(slot: *mut bindings::objpool_slot) -> u32 {
        unsafe { read_once_u32(core::ptr::addr_of!((*slot).last)) }
    }

    #[test]
    fn invalid_inputs_are_rejected_before_touching_pool() {
        let mut storage = MaybeUninit::<bindings::objpool_head>::uninit();
        // SAFETY: storage is valid for objpool_head bytes. Invalid inputs return before the
        // upstream memset, so the sentinel bytes must remain intact.
        unsafe {
            core::ptr::write_bytes(
                storage.as_mut_ptr().cast::<u8>(),
                0xa5,
                core::mem::size_of::<bindings::objpool_head>(),
            )
        };
        let mut ctx = test_context();
        let cases = [
            (0, 8),
            (-1, 8),
            (OBJPOOL_NR_OBJECT_MAX + 1, 8),
            (8, 0),
            (8, -1),
            (8, OBJPOOL_OBJECT_SIZE_MAX + 1),
        ];
        for (nr, size) in cases {
            assert_eq!(
                unsafe {
                    init_test_pool(
                        storage.as_mut_ptr(),
                        nr,
                        size,
                        bindings::GFP_KERNEL,
                        core::ptr::addr_of_mut!(ctx).cast(),
                        Some(counting_init),
                        Some(counting_release),
                    )
                },
                -(bindings::EINVAL as c_int)
            );
        }
        assert_eq!(ctx.calls, 0);
        assert_eq!(ctx.release_calls, 0);
        // SAFETY: reading raw sentinel bytes of storage that must not have been memset.
        unsafe {
            assert_eq!(storage.as_ptr().cast::<u8>().read(), 0xa5);
        }
    }

    #[test]
    fn distribution_layout_and_zeroed_objects_match_possible_cpu_rules() {
        const NR: c_int = 8;
        const OBJSZ: c_int = 33;
        let aligned_size = align_object_size(OBJSZ);
        let mut storage = MaybeUninit::<bindings::objpool_head>::uninit();
        let pool = storage.as_mut_ptr();
        let mut ctx = test_context();

        assert_eq!(
            unsafe {
                init_test_pool(
                    pool,
                    NR,
                    OBJSZ,
                    bindings::GFP_KERNEL,
                    core::ptr::addr_of_mut!(ctx).cast(),
                    Some(counting_init),
                    None,
                )
            },
            0
        );
        assert_eq!(ctx.calls, NR);
        // SAFETY: initialization succeeded and pool is valid.
        unsafe {
            assert_eq!((*pool).nr_objs, NR);
            assert_eq!((*pool).obj_size, aligned_size);
            assert_eq!((*pool).capacity, 8);
            assert!(!(*pool).cpu_slots.is_null());

            let possible = (*pool).nr_possible_cpus;
            let mut expected_count = 0;
            for cpu in 0..nr_cpu_ids() {
                let slot_ptr = *(*pool).cpu_slots.add(cpu as usize);
                if !cpu_possible(cpu) {
                    assert!(slot_ptr.is_null());
                    continue;
                }

                assert!(!slot_ptr.is_null());
                let mut expected_nodes = NR / possible;
                if expected_count < NR % possible {
                    expected_nodes += 1;
                }
                expected_count += 1;

                assert_eq!(slot_head(slot_ptr), 0);
                assert_eq!(slot_tail(slot_ptr), expected_nodes as u32);
                assert_eq!(slot_last(slot_ptr), expected_nodes as u32);
                assert_eq!(core::ptr::read(core::ptr::addr_of!((*slot_ptr).mask)), 7);

                let entries = slot_entries(slot_ptr);
                let object_base = entries.add((*pool).capacity as usize).cast::<u8>();
                for index in 0..expected_nodes as usize {
                    let entry = read_once_ptr(entries.add(index));
                    assert_eq!(entry, object_base.add(index * aligned_size as usize).cast());
                    assert_eq!((*entry.cast::<u8>()), 0);
                }
            }
        }

        unsafe { fini_pool(pool) };
    }

    #[test]
    fn pop_all_objects_returns_each_once_then_null() {
        const NR: c_int = 8;
        let mut storage = MaybeUninit::<bindings::objpool_head>::uninit();
        let pool = storage.as_mut_ptr();
        let mut ctx = test_context();
        let mut objects = [core::ptr::null_mut(); NR as usize];

        assert_eq!(
            unsafe {
                init_test_pool(
                    pool,
                    NR,
                    32,
                    bindings::GFP_KERNEL,
                    core::ptr::addr_of_mut!(ctx).cast(),
                    Some(counting_init),
                    None,
                )
            },
            0
        );

        for index in 0..NR as usize {
            objects[index] = unsafe { objpool_pop(pool) };
            assert!(!objects[index].is_null());
            for prior in 0..index {
                assert_ne!(objects[prior], objects[index]);
            }
        }
        assert!(unsafe { objpool_pop(pool) }.is_null());

        for object in objects {
            assert_eq!(unsafe { objpool_push(object, pool) }, 0);
        }
        unsafe { fini_pool(pool) };
    }

    #[test]
    fn per_slot_fifo_order_is_preserved_for_pushed_objects() {
        const NR: c_int = 4;
        let mut storage = MaybeUninit::<bindings::objpool_head>::uninit();
        let pool = storage.as_mut_ptr();
        let cpu = first_possible_cpu();

        assert_eq!(
            unsafe {
                init_test_pool(
                    pool,
                    NR,
                    32,
                    bindings::GFP_KERNEL,
                    core::ptr::null_mut(),
                    None,
                    None,
                )
            },
            0
        );

        let mut objects = [core::ptr::null_mut(); NR as usize];
        for object in &mut objects {
            *object = unsafe { objpool_pop(pool) };
            assert!(!object.is_null());
        }
        assert!(unsafe { objpool_pop(pool) }.is_null());
        let first = objects[0];
        let second = objects[1];
        assert_ne!(first, second);

        // Use the slot-level helper with one fixed CPU after draining every slot. This makes the
        // FIFO test deterministic even if the KUnit thread migrates between public push operations.
        assert_eq!(unsafe { objpool_try_add_slot(first, pool, cpu) }, 0);
        assert_eq!(unsafe { objpool_try_add_slot(second, pool, cpu) }, 0);
        assert_eq!(unsafe { objpool_try_get_slot(pool, cpu) }, first);
        assert_eq!(unsafe { objpool_try_get_slot(pool, cpu) }, second);

        // Return every object before finalization. The first two are reinserted after the FIFO
        // check; the last two never had a chance to be reinserted before that check.
        for object in objects {
            assert_eq!(unsafe { objpool_try_add_slot(object, pool, cpu) }, 0);
        }
        unsafe { fini_pool(pool) };
    }

    #[test]
    fn objinit_failure_stops_at_failing_object_and_never_calls_release() {
        let mut storage = MaybeUninit::<bindings::objpool_head>::uninit();
        let pool = storage.as_mut_ptr();
        let mut ctx = test_context();
        ctx.fail_on = 3;

        assert_eq!(
            unsafe {
                init_test_pool(
                    pool,
                    5,
                    32,
                    bindings::GFP_KERNEL,
                    core::ptr::addr_of_mut!(ctx).cast(),
                    Some(counting_init),
                    Some(counting_release),
                )
            },
            -(bindings::EIO as c_int)
        );
        assert_eq!(ctx.calls, 3);
        assert_eq!(ctx.release_calls, 0);
        assert!(ctx.release_head.is_null());
        // Upstream cleanup intentionally leaves cpu_slots dangling rather than nulling it. Do not
        // touch or free it here; reinitializing the same head is the only valid continuation.
    }

    #[test]
    fn fini_defers_release_until_last_outstanding_drop() {
        let mut storage = MaybeUninit::<bindings::objpool_head>::uninit();
        let pool = storage.as_mut_ptr();
        let mut ctx = test_context();

        assert_eq!(
            unsafe {
                init_test_pool(
                    pool,
                    4,
                    32,
                    bindings::GFP_KERNEL,
                    core::ptr::addr_of_mut!(ctx).cast(),
                    None,
                    Some(counting_release),
                )
            },
            0
        );

        let outstanding = unsafe { objpool_pop(pool) };
        assert!(!outstanding.is_null());
        unsafe { fini_pool(pool) };
        assert_eq!(ctx.release_calls, 0);

        assert_eq!(unsafe { objpool_drop(outstanding, pool) }, 0);
        assert_eq!(ctx.release_calls, 1);
        assert_eq!(ctx.release_head, pool);
        assert_eq!(ctx.release_context, core::ptr::addr_of_mut!(ctx).cast());
    }

    #[test]
    fn forced_free_invokes_release_after_cleanup_and_drop_validates_nulls() {
        let mut storage = MaybeUninit::<bindings::objpool_head>::uninit();
        let pool = storage.as_mut_ptr();
        let mut ctx = test_context();

        assert_eq!(
            unsafe { objpool_drop(core::ptr::null_mut(), pool) },
            -(bindings::EINVAL as c_int)
        );
        assert_eq!(
            unsafe { objpool_drop((&mut ctx as *mut InitContext).cast(), core::ptr::null_mut()) },
            -(bindings::EINVAL as c_int)
        );

        assert_eq!(
            unsafe {
                init_test_pool(
                    pool,
                    2,
                    24,
                    bindings::GFP_KERNEL,
                    core::ptr::addr_of_mut!(ctx).cast(),
                    None,
                    Some(counting_release),
                )
            },
            0
        );
        unsafe { objpool_free(pool) };
        assert_eq!(ctx.release_calls, 1);
        assert_eq!(ctx.release_head, pool);
    }

    #[test]
    fn gfp_atomic_never_uses_vmalloc_for_slots() {
        let mut storage = MaybeUninit::<bindings::objpool_head>::uninit();
        let pool = storage.as_mut_ptr();

        assert_eq!(
            unsafe {
                init_test_pool(
                    pool,
                    4,
                    32,
                    bindings::GFP_ATOMIC,
                    core::ptr::null_mut(),
                    None,
                    None,
                )
            },
            0
        );

        // SAFETY: every possible CPU has a valid slot after successful initialization. GFP_ATOMIC
        // bypasses vmalloc by the exact source predicate, so none of these allocations may be in
        // vmalloc space even though kmalloc fallback would also be legal for other GFP values.
        unsafe {
            for cpu in 0..nr_cpu_ids() {
                if cpu_possible(cpu) {
                    let slot = *(*pool).cpu_slots.add(cpu as usize);
                    assert!(!slot.is_null());
                    assert!(!bindings::is_vmalloc_addr(slot.cast()));
                }
            }
        }
        unsafe { fini_pool(pool) };
    }
}
