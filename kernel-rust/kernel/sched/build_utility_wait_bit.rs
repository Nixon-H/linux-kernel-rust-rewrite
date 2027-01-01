// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/wait_bit.c`
//! as textually included by `kernel/sched/build_utility.c`.
//!
//! Bit waiting: the hashed wait-table machinery behind wait_on_bit() and
//! wait_var_event().
//!
//! Exact arithmetic preservation:
//! - `bit_waitqueue` composes `(word << 6) | bit` (shift is 6 on 64-bit) and
//!   hashes with `hash_64`: multiply by GOLDEN_RATIO_64 (0x61C8864680B583EB)
//!   and take the top WAIT_TABLE_BITS=8 bits.  All arithmetic is wrapping,
//!   exactly the upstream fixed-point composition.
//! - `__var_waitqueue` hashes the raw pointer with the same composition.
//!
//! Memory-ordering preservation:
//! - `__wait_on_bit` preserves the exact prepare/test/action loop and the
//!   `test_bit_acquire` continuation condition: on x86 the acquire test is a
//!   volatile bitstring read plus compiler fence — no LOCKed instruction, no
//!   added fence.
//! - `__wait_on_bit_lock` preserves the exact exclusive-wait, conditional
//!   finish_wait, and test_and_set_bit (LOCKed bts, which upstream notes
//!   implies the memory barrier pairing with smp_mb__after_atomic in the
//!   waker).  Return paths match upstream exactly, including the duplicated
//!   finish_wait call sites.
//!
//! CONFIG dependency edges: no scheduler-config wildcard affects this file.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};
use kernel::prelude::*;

use super::build_utility_abi as abi;
use super::build_utility_wait as wait;

unsafe extern "C" {
    fn schedule();
    fn io_schedule();
    fn schedule_timeout(timeout: c_long) -> c_long;
    static jiffies: c_ulong;
}

const _: () = assert!(core::mem::size_of::<bindings::wait_bit_key>() == 24);
const _: () = assert!(core::mem::offset_of!(bindings::wait_bit_key, flags) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::wait_bit_key, bit_nr) == 8);
const _: () = assert!(core::mem::size_of::<bindings::wait_bit_queue_entry>() == 64);
const _: () = assert!(core::mem::offset_of!(bindings::wait_bit_queue_entry, key) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::wait_bit_queue_entry, wq_entry) == 24);

const WAIT_TABLE_BITS: u32 = 8;
const WAIT_TABLE_SIZE: usize = 1 << WAIT_TABLE_BITS;
const GOLDEN_RATIO_64: u64 = 0x61C8_8646_80B5_83EB;

/// Upstream `hash_64(val, 8)`: wrapping golden-ratio multiplication, top bits.
#[inline(always)]
fn hash_long_64(val: u64, bits: u32) -> u32 {
    (val.wrapping_mul(GOLDEN_RATIO_64) >> (64 - bits)) as u32
}

/// The hashed bit wait table — 256 cacheline-aligned queue heads.
///
/// Upstream: `static wait_queue_head_t bit_wait_table[WAIT_TABLE_SIZE]
/// __cacheline_aligned;` — zero-initialized bss, initialized at boot by
/// `wait_bit_init`.  The Rust definition carries the same alignment so
/// indexing arithmetic matches exactly.  Mutation happens only through raw
/// pointers under the upstream locking contract, exactly like the C static.
#[repr(C, align(64))]
struct BitWaitTable {
    entries: [bindings::wait_queue_head; WAIT_TABLE_SIZE],
}

unsafe impl Sync for BitWaitTable {}

const EMPTY_WAIT_HEAD: bindings::wait_queue_head = bindings::wait_queue_head {
    lock: bindings::spinlock {
        _bindgen_opaque_blob: 0,
    },
    head: bindings::list_head {
        next: core::ptr::null_mut(),
        prev: core::ptr::null_mut(),
    },
};

#[export_name = "bit_wait_table"]
static mut BIT_WAIT_TABLE: BitWaitTable = BitWaitTable {
    entries: [EMPTY_WAIT_HEAD; WAIT_TABLE_SIZE],
};

/// Table base pointer helper.
#[inline(always)]
fn bit_wait_table_base() -> *mut bindings::wait_queue_head {
    // Taking the address of the static is not an access; addr_of_mut does
    // not require an unsafe block.
    core::ptr::addr_of_mut!(BIT_WAIT_TABLE).cast()
}

/// Upstream `init_waitqueue_head` — lock zero plus self-linked list head.
///
/// # Safety
///
/// Valid queue head storage not concurrently accessed.
#[inline(always)]
unsafe fn init_waitqueue_head_inline(wq_head: *mut bindings::wait_queue_head) {
    // SAFETY: initialization ownership is the caller contract.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*wq_head).lock).cast::<u32>(),
            0,
        );
        wait::init_list_head(core::ptr::addr_of_mut!((*wq_head).head));
    }
}

/// Upstream `bit_waitqueue` — see module header for the exact arithmetic.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn bit_waitqueue(
    word: *mut c_ulong,
    bit: c_int,
) -> *mut bindings::wait_queue_head {
    let shift = 6u32;
    let val = ((word as u64) << shift) | (bit as u64);
    // SAFETY: the table is static storage of exactly WAIT_TABLE_SIZE heads.
    unsafe {
        bit_wait_table_base().add(hash_long_64(val, WAIT_TABLE_BITS) as usize)
    }
}

/// Upstream `wake_bit_function` — the keyed wakeup filter.
///
/// # Safety
///
/// Upstream wake callback ABI.
#[export]
pub(crate) unsafe extern "C" fn wake_bit_function(
    wq_entry: *mut bindings::wait_queue_entry,
    mode: c_uint,
    sync: c_int,
    arg: *mut c_void,
) -> c_int {
    // SAFETY: upstream contract.  container_of(wq_entry, wait_bit_queue_entry,
    // wq_entry) — the wq_entry member is at offset 24.
    unsafe {
        let key = arg as *mut bindings::wait_bit_key;
        let wait_bit = (wq_entry as *mut u8).sub(24) as *mut bindings::wait_bit_queue_entry;

        if core::ptr::read_volatile(core::ptr::addr_of!((*wait_bit).key.flags))
            != core::ptr::read_volatile(core::ptr::addr_of!((*key).flags))
            || core::ptr::read_volatile(core::ptr::addr_of!((*wait_bit).key.bit_nr))
                != core::ptr::read_volatile(core::ptr::addr_of!((*key).bit_nr))
            || abi::test_bit(
                core::ptr::read_volatile(core::ptr::addr_of!((*key).bit_nr)) as c_long,
                core::ptr::read_volatile(core::ptr::addr_of!((*key).flags)) as *const c_ulong,
            )
        {
            return 0;
        }

        super::build_utility_wait::autoremove_wake_function(wq_entry, mode, sync, key as *mut c_void)
    }
}

/// Upstream `test_bit_acquire` — on x86 a volatile bitstring read plus a
/// compiler fence (plain loads already have acquire semantics).
///
/// # Safety
///
/// `addr` must reference a valid readable bitstring covering `bit`.
#[inline(always)]
unsafe fn test_bit_acquire(bit: c_long, addr: *const c_ulong) -> bool {
    // SAFETY: caller contract; x86 acquire composition.
    let v = unsafe { abi::test_bit(bit, addr) };
    abi::barrier();
    v
}

/// Upstream `__wait_on_bit`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn __wait_on_bit(
    wq_head: *mut bindings::wait_queue_head,
    wbq_entry: *mut bindings::wait_bit_queue_entry,
    action: Option<
        unsafe extern "C" fn(*mut bindings::wait_bit_key, c_int) -> c_int,
    >,
    mode: c_uint,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let mut ret = 0;
        loop {
            super::build_utility_wait::prepare_to_wait(
                wq_head,
                core::ptr::addr_of_mut!((*wbq_entry).wq_entry),
                mode as c_int,
            );
            let key_bit = core::ptr::read_volatile(core::ptr::addr_of!((*wbq_entry).key.bit_nr));
            let key_flags = core::ptr::read_volatile(core::ptr::addr_of!((*wbq_entry).key.flags));
            if abi::test_bit(key_bit as c_long, key_flags as *const c_ulong) {
                if let Some(f) = action {
                    ret = f(core::ptr::addr_of_mut!((*wbq_entry).key), mode as c_int);
                }
            }
            let key_bit = core::ptr::read_volatile(core::ptr::addr_of!((*wbq_entry).key.bit_nr));
            let key_flags = core::ptr::read_volatile(core::ptr::addr_of!((*wbq_entry).key.flags));
            if !(test_bit_acquire(key_bit as c_long, key_flags as *const c_ulong) && ret == 0) {
                break;
            }
        }

        super::build_utility_wait::finish_wait(
            wq_head,
            core::ptr::addr_of_mut!((*wbq_entry).wq_entry),
        );

        ret
    }
}

/// Upstream `out_of_line_wait_on_bit`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn out_of_line_wait_on_bit(
    word: *mut c_ulong,
    bit: c_int,
    action: Option<
        unsafe extern "C" fn(*mut bindings::wait_bit_key, c_int) -> c_int,
    >,
    mode: c_uint,
) -> c_int {
    // SAFETY: upstream contract; DEFINE_WAIT_BIT is initialized stack storage.
    unsafe {
        let wq_head = bit_waitqueue(word, bit);
        let mut wq_entry: bindings::wait_bit_queue_entry = core::mem::zeroed();
        core::ptr::write_volatile(core::ptr::addr_of_mut!(wq_entry.key.flags), word);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(wq_entry.key.bit_nr), bit);
        __wait_on_bit(wq_head, &mut wq_entry, action, mode)
    }
}

/// Upstream `out_of_line_wait_on_bit_timeout`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn out_of_line_wait_on_bit_timeout(
    word: *mut c_ulong,
    bit: c_int,
    action: Option<
        unsafe extern "C" fn(*mut bindings::wait_bit_key, c_int) -> c_int,
    >,
    mode: c_uint,
    timeout: c_ulong,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let wq_head = bit_waitqueue(word, bit);
        let mut wq_entry: bindings::wait_bit_queue_entry = core::mem::zeroed();
        core::ptr::write_volatile(core::ptr::addr_of_mut!(wq_entry.key.flags), word);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(wq_entry.key.bit_nr), bit);
        let j = core::ptr::read_volatile(core::ptr::addr_of!(jiffies));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(wq_entry.key.timeout),
            j.wrapping_add(timeout),
        );
        __wait_on_bit(wq_head, &mut wq_entry, action, mode)
    }
}

/// Upstream `__wait_on_bit_lock` — see module header for the exact ordering
/// analysis.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn __wait_on_bit_lock(
    wq_head: *mut bindings::wait_queue_head,
    wbq_entry: *mut bindings::wait_bit_queue_entry,
    action: Option<
        unsafe extern "C" fn(*mut bindings::wait_bit_key, c_int) -> c_int,
    >,
    mode: c_uint,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let mut ret = 0;
        loop {
            super::build_utility_wait::prepare_to_wait_exclusive(
                wq_head,
                core::ptr::addr_of_mut!((*wbq_entry).wq_entry),
                mode as c_int,
            );
            let key_bit = core::ptr::read_volatile(core::ptr::addr_of!((*wbq_entry).key.bit_nr));
            let key_flags = core::ptr::read_volatile(core::ptr::addr_of!((*wbq_entry).key.flags));
            if abi::test_bit(key_bit as c_long, key_flags as *const c_ulong) {
                if let Some(f) = action {
                    ret = f(core::ptr::addr_of_mut!((*wbq_entry).key), mode as c_int);
                }
                // finish_wait does not necessarily take wq_head->lock, but
                // test_and_set_bit implies mb() pairing with
                // smp_mb__after_atomic in the waker — upstream commentary.
                if ret != 0 {
                    super::build_utility_wait::finish_wait(
                        wq_head,
                        core::ptr::addr_of_mut!((*wbq_entry).wq_entry),
                    );
                }
            }
            let key_bit = core::ptr::read_volatile(core::ptr::addr_of!((*wbq_entry).key.bit_nr));
            let key_flags = core::ptr::read_volatile(core::ptr::addr_of!((*wbq_entry).key.flags));
            if !abi::test_and_set_bit(key_bit as c_long, key_flags as *mut c_ulong) {
                if ret == 0 {
                    super::build_utility_wait::finish_wait(
                        wq_head,
                        core::ptr::addr_of_mut!((*wbq_entry).wq_entry),
                    );
                }
                return 0;
            } else if ret != 0 {
                return ret;
            }
        }
    }
}

/// Upstream `out_of_line_wait_on_bit_lock`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn out_of_line_wait_on_bit_lock(
    word: *mut c_ulong,
    bit: c_int,
    action: Option<
        unsafe extern "C" fn(*mut bindings::wait_bit_key, c_int) -> c_int,
    >,
    mode: c_uint,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let wq_head = bit_waitqueue(word, bit);
        let mut wq_entry: bindings::wait_bit_queue_entry = core::mem::zeroed();
        core::ptr::write_volatile(core::ptr::addr_of_mut!(wq_entry.key.flags), word);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(wq_entry.key.bit_nr), bit);
        __wait_on_bit_lock(wq_head, &mut wq_entry, action, mode)
    }
}

/// Upstream `__wake_up_bit`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn __wake_up_bit(
    wq_head: *mut bindings::wait_queue_head,
    word: *mut c_ulong,
    bit: c_int,
) {
    // SAFETY: upstream contract.
    unsafe {
        let mut key: bindings::wait_bit_key = core::mem::zeroed();
        core::ptr::write_volatile(core::ptr::addr_of_mut!(key.flags), word);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(key.bit_nr), bit);

        if !wait::list_empty(core::ptr::addr_of_mut!((*wq_head).head)) {
            super::build_utility_wait::__wake_up(
                wq_head,
                abi::TASK_NORMAL,
                1,
                core::ptr::addr_of_mut!(key) as *mut c_void,
            );
        }
    }
}

/// Upstream `wake_up_bit`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wake_up_bit(word: *mut c_ulong, bit: c_int) {
    // SAFETY: upstream contract.
    unsafe {
        __wake_up_bit(bit_waitqueue(word, bit), word, bit);
    }
}

/// Upstream `__var_waitqueue` — pointer-hash table selection.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn __var_waitqueue(p: *mut c_void) -> *mut bindings::wait_queue_head {
    // SAFETY: the table is static storage of exactly WAIT_TABLE_SIZE heads.
    unsafe { bit_wait_table_base().add(hash_long_64(p as u64, WAIT_TABLE_BITS) as usize) }
}

/// Upstream `__var_wake_key` — the keyed-match helper for var waiters.
///
/// # Safety
///
/// Upstream internal contract.
#[export]
pub(crate) unsafe extern "C" fn __var_wake_key(
    wq_entry: *mut bindings::wait_queue_entry,
    arg: *mut c_void,
) -> *mut bindings::wait_bit_key {
    // SAFETY: upstream contract.
    unsafe {
        let key = arg as *mut bindings::wait_bit_key;
        let wbq_entry = (wq_entry as *mut u8).sub(24) as *mut bindings::wait_bit_queue_entry;

        if core::ptr::read_volatile(core::ptr::addr_of!((*wbq_entry).key.flags))
            != core::ptr::read_volatile(core::ptr::addr_of!((*key).flags))
            || core::ptr::read_volatile(core::ptr::addr_of!((*wbq_entry).key.bit_nr))
                != core::ptr::read_volatile(core::ptr::addr_of!((*key).bit_nr))
        {
            return core::ptr::null_mut();
        }

        key
    }
}

/// Upstream `var_wake_function` — oracle-local exact-name wake filter.
///
/// # Safety
///
/// Upstream wake callback ABI.
#[export_name = "var_wake_function"]
unsafe extern "C" fn var_wake_function_impl(
    wq_entry: *mut bindings::wait_queue_entry,
    mode: c_uint,
    sync: c_int,
    arg: *mut c_void,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let key = __var_wake_key(wq_entry, arg);
        if key.is_null() {
            return 0;
        }
        super::build_utility_wait::autoremove_wake_function(wq_entry, mode, sync, key as *mut c_void)
    }
}

/// Upstream `init_wait_var_entry`.
///
/// # Safety
///
/// Valid uninitialized wait-bit-queue-entry storage.
#[export]
pub(crate) unsafe extern "C" fn init_wait_var_entry(
    wbq_entry: *mut bindings::wait_bit_queue_entry,
    var: *mut c_void,
    flags: c_int,
) {
    // SAFETY: upstream contract.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*wbq_entry).key.flags),
            var as *mut c_ulong,
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*wbq_entry).key.bit_nr), -1);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*wbq_entry).key.timeout), 0);
        (*wbq_entry).wq_entry.flags = flags as c_uint;
        (*wbq_entry).wq_entry.private = abi::current_task() as *mut c_void;
        (*wbq_entry).wq_entry.func = Some(var_wake_function_impl);
        wait::init_list_head(core::ptr::addr_of_mut!((*wbq_entry).wq_entry.entry));
    }
}

/// Upstream `wake_up_var`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wake_up_var(var: *mut c_void) {
    // SAFETY: upstream contract.
    unsafe {
        __wake_up_bit(__var_waitqueue(var), var as *mut c_ulong, -1);
    }
}

/// Upstream `bit_wait`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn bit_wait(
    _word: *mut bindings::wait_bit_key,
    mode: c_int,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        schedule();
        if abi::signal_pending_state(mode as c_long, abi::current_task()) {
            return -abi::EINTR;
        }
        0
    }
}

/// Upstream `bit_wait_io`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn bit_wait_io(
    _word: *mut bindings::wait_bit_key,
    mode: c_int,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        io_schedule();
        if abi::signal_pending_state(mode as c_long, abi::current_task()) {
            return -abi::EINTR;
        }
        0
    }
}

/// Upstream `time_after_eq` — wrapping tick comparison: (a - b) >= 0 in
/// signed long arithmetic.
#[inline(always)]
fn time_after_eq(a: c_ulong, b: c_ulong) -> bool {
    (a as c_long).wrapping_sub(b as c_long) >= 0
}

/// Upstream `bit_wait_timeout`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn bit_wait_timeout(
    word: *mut bindings::wait_bit_key,
    mode: c_int,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let now = core::ptr::read_volatile(core::ptr::addr_of!(jiffies));
        let timeout = core::ptr::read_volatile(core::ptr::addr_of!((*word).timeout));
        if time_after_eq(now, timeout) {
            return -abi::EAGAIN;
        }
        schedule_timeout(timeout.wrapping_sub(now) as c_long);
        if abi::signal_pending_state(mode as c_long, abi::current_task()) {
            return -abi::EINTR;
        }
        0
    }
}


unsafe extern "C" {
    fn io_schedule_timeout(timeout: c_long) -> c_long;
}

/// Upstream `wait_bit_init` — boot-time table initialization.
///
/// # Safety
///
/// Early-boot single-threaded init context.
#[export]
pub(crate) unsafe extern "C" fn wait_bit_init() {
    // SAFETY: upstream initcall context.
    unsafe {
        for i in 0..WAIT_TABLE_SIZE {
            init_waitqueue_head_inline(bit_wait_table_base().add(i));
        }
    }
}
