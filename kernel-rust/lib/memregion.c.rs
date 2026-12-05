// SPDX-License-Identifier: GPL-2.0
//! Identifiers for device / performance-differentiated memory regions.
//!
//! Pure-Rust migration of `lib/memregion.c`.

use core::cell::UnsafeCell;

use kernel::bindings;
use kernel::ffi::{c_int, c_uint};
use kernel::prelude::*;

/// Static IDA storage equivalent to C `DEFINE_IDA(memregion_ids)`.
///
/// # Invariants
///
/// - The contained `struct ida` is initialized equivalently to C
///   `DEFINE_IDA(memregion_ids)` / `IDA_INIT(name)`: the xarray head is
///   zeroed, the xarray spinlock is in its unlocked state, and `xa_flags` is
///   set to `IDA_INIT_FLAGS` (`XA_FLAGS_LOCK_IRQ | XA_FLAGS_ALLOC`).
/// - After static initialization, the IDA is accessed only through the kernel
///   IDA C API (`ida_alloc_range` / `ida_free`), which provides its own
///   internal synchronization as required by the IDA/xarray contract.
struct MemregionIds(UnsafeCell<bindings::ida>);

// SAFETY: `struct ida`/xarray operations are synchronized internally by the
// IDA's own irq-safe lock (`XA_FLAGS_LOCK_IRQ`), matching the original C
// `DEFINE_IDA(memregion_ids)` usage where concurrent callers rely on IDA
// internal locking rather than an external mutex.
unsafe impl Sync for MemregionIds {}

/// Constructs the static IDA initializer equivalent to C `DEFINE_IDA`.
///
/// C `DEFINE_IDA(name)` expands to `IDA_INIT(name)`, which initializes the
/// embedded xarray with a zeroed head, an unlocked spinlock, and
/// `IDA_INIT_FLAGS`. Zeroing the whole `struct ida` produces the zeroed xarray
/// head and unlocked spinlock state; setting `xa_flags` to `IDA_INIT_FLAGS`
/// completes the `XARRAY_INIT(name, IDA_INIT_FLAGS)` / `IDA_INIT` contract.
const fn ida_init() -> bindings::ida {
    // SAFETY: A zeroed `struct ida` is the documented C-equivalent base state
    // for `DEFINE_IDA`/`IDA_INIT`: it yields a zeroed xarray head and an
    // unlocked spinlock. The IDA flags are then set to `IDA_INIT_FLAGS`
    // (`XA_FLAGS_LOCK_IRQ | XA_FLAGS_ALLOC`) to match `IDA_INIT`.
    let mut ida: bindings::ida = unsafe { core::mem::zeroed() };
    // IDA_INIT_FLAGS = XA_FLAGS_LOCK_IRQ | XA_FLAGS_ALLOC; XA_LOCK_IRQ == 1.
    ida.xa.xa_flags = (bindings::XA_FLAGS_ALLOC | 1) as _;
    ida
}

/// Single global memregion ID allocator, equivalent to C:
/// `static DEFINE_IDA(memregion_ids);`
static MEMREGION_IDS: MemregionIds = MemregionIds(UnsafeCell::new(ida_init()));

/// Allocates a memory region identifier.
///
/// Semantically equivalent to the upstream C implementation:
/// `return ida_alloc(&memregion_ids, gfp);`
/// where `ida_alloc()` is the inline wrapper for
/// `ida_alloc_range(ida, 0, ~0, gfp)`.
///
/// # Safety
///
/// Callers must pass a valid `gfp` value accepted by the kernel IDA/xarray
/// allocation path. This matches the C API contract for `memregion_alloc()`.
#[no_mangle]
pub unsafe extern "C" fn memregion_alloc(gfp: c_uint) -> c_int {
    // SAFETY: `MEMREGION_IDS` points to a valid static IDA initialized by
    // `ida_init()` to the C `DEFINE_IDA` equivalent state. `ida_alloc_range`
    // is the kernel C IDA API; calling it with min=0 and max=~0u32 is
    // semantically identical to the C inline `ida_alloc(&memregion_ids, gfp)`.
    // The IDA provides its own internal synchronization.
    unsafe { bindings::ida_alloc_range(MEMREGION_IDS.0.get(), 0, !0u32, gfp) }
}
kernel::export_c_symbol!(memregion_alloc);

/// Frees a previously allocated memory region identifier.
///
/// Semantically equivalent to the upstream C implementation:
/// `ida_free(&memregion_ids, id);`
///
/// # Safety
///
/// `id` must be valid for `ida_free()` as required by the C API contract
/// (an ID previously allocated from this IDA, or an ID value accepted by the
/// underlying IDA implementation). This matches the C API contract for
/// `memregion_free()`.
#[no_mangle]
pub unsafe extern "C" fn memregion_free(id: c_int) {
    // SAFETY: `MEMREGION_IDS` points to a valid static IDA initialized by
    // `ida_init()` to the C `DEFINE_IDA` equivalent state. `ida_free` is the
    // kernel C IDA API; passing the IDA pointer and the caller-provided ID
    // preserves the upstream C behavior, including the C implicit int-to-unsigned
    // conversion.
    unsafe { bindings::ida_free(MEMREGION_IDS.0.get(), id as c_uint) };
}
kernel::export_c_symbol!(memregion_free);

#[kunit_tests(memregion_rust)]
mod tests {
    use super::*;
    use kernel::bindings;

    #[test]
    fn test_alloc_free_reuse() {
        // SAFETY: `GFP_KERNEL` is valid in KUnit process context and the static
        // memregion IDA is initialized.
        let id0 = unsafe { super::memregion_alloc(bindings::GFP_KERNEL as c_uint) };
        // SAFETY: Same as above.
        let id1 = unsafe { super::memregion_alloc(bindings::GFP_KERNEL as c_uint) };
        // SAFETY: Same as above.
        let id2 = unsafe { super::memregion_alloc(bindings::GFP_KERNEL as c_uint) };

        assert!(id0 >= 0);
        assert!(id1 >= 0);
        assert!(id2 >= 0);
        assert_ne!(id0, id1);
        assert_ne!(id1, id2);
        assert_ne!(id0, id2);

        // Free one ID and assert the IDA reuses the lowest free ID.
        // SAFETY: `id1` was allocated by `memregion_alloc` above and has not
        // been freed.
        unsafe { super::memregion_free(id1) };

        // SAFETY: `GFP_KERNEL` is valid in KUnit process context and the static
        // memregion IDA is initialized.
        let reused = unsafe { super::memregion_alloc(bindings::GFP_KERNEL as c_uint) };
        assert_eq!(reused, id1);

        // Free the remaining allocated IDs.
        // SAFETY: `id0` was allocated above and has not been freed.
        unsafe { super::memregion_free(id0) };
        // SAFETY: `reused` (the reused `id1`) was allocated above and has not
        // been freed.
        unsafe { super::memregion_free(reused) };
        // SAFETY: `id2` was allocated above and has not been freed.
        unsafe { super::memregion_free(id2) };
    }
}
