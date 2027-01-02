// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/ratelimit.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::arch::asm;
use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong};
use core::sync::atomic::{AtomicI32, Ordering};

const RATELIMIT_MSG_ON_RELEASE: c_uint = 1;
const RATELIMIT_INITIALIZED: c_uint = 2;

#[repr(C)]
#[allow(missing_docs)]
pub struct RatelimitState {
    pub lock: u32,
    pub interval: c_int,
    pub burst: c_int,
    pub rs_n_left: i32,
    pub missed: i32,
    pub flags: c_uint,
    pub begin: c_ulong,
}

extern "C" {
    static jiffies: c_ulong;
    fn _raw_spin_trylock(lock: *mut u32) -> c_int;
    fn _raw_spin_unlock_irqrestore(lock: *mut u32, flags: c_ulong);
    fn _printk_deferred(fmt: *const c_char, ...);
}

#[inline]
unsafe fn read_once_i32(p: *const c_int) -> c_int {
    core::ptr::read_volatile(p)
}

#[inline]
unsafe fn read_once_u32(p: *const c_uint) -> c_uint {
    core::ptr::read_volatile(p)
}

#[inline]
unsafe fn read_jiffies() -> c_ulong {
    core::ptr::read_volatile(&jiffies)
}

#[inline]
unsafe fn atomic_read(p: *const i32) -> c_int {
    AtomicI32::from_ptr(p as *mut i32).load(Ordering::Relaxed)
}

#[inline]
unsafe fn atomic_set(p: *mut i32, v: c_int) {
    AtomicI32::from_ptr(p).store(v, Ordering::Relaxed);
}

#[inline]
unsafe fn atomic_inc(p: *mut i32) {
    let _ = AtomicI32::from_ptr(p).fetch_add(1, Ordering::Relaxed);
}

#[inline]
unsafe fn atomic_dec_return(p: *mut i32) -> c_int {
    AtomicI32::from_ptr(p)
        .fetch_sub(1, Ordering::SeqCst)
        .wrapping_sub(1)
}

#[inline]
unsafe fn atomic_xchg_relaxed(p: *mut i32, v: c_int) -> c_int {
    AtomicI32::from_ptr(p).swap(v, Ordering::Relaxed)
}

#[inline]
unsafe fn raw_spin_trylock_irqsave(lock: *mut u32, flags: &mut c_ulong) -> bool {
    let f: c_ulong;
    asm!("pushfq; pop {}", out(reg) f);
    *flags = f;
    asm!("cli");
    if _raw_spin_trylock(lock) != 0 {
        true
    } else {
        if (f & (1 << 9)) != 0 {
            asm!("sti");
        }
        false
    }
}

#[inline]
unsafe fn time_is_before_jiffies(a: c_ulong) -> bool {
    let now = read_jiffies();
    ((a.wrapping_sub(now)) as c_long) < 0
}

#[no_mangle]
pub unsafe extern "C" fn ___ratelimit(
    rs: *mut RatelimitState,
    func: *const c_char,
) -> c_int {
    let interval = read_once_i32(&(*rs).interval);
    let burst = read_once_i32(&(*rs).burst);
    let mut flags: c_ulong = 0;
    let mut ret: c_int = 0;

    if interval <= 0 || burst <= 0 {
        ret = if interval == 0 || burst > 0 { 1 } else { 0 };
        if (read_once_u32(&(*rs).flags) & RATELIMIT_INITIALIZED) == 0
            || (interval == 0 && burst == 0)
            || !raw_spin_trylock_irqsave(&mut (*rs).lock, &mut flags)
        {
            if ret == 0 {
                atomic_inc(&mut (*rs).missed);
            }
            return ret;
        }
        (*rs).flags &= !RATELIMIT_INITIALIZED;
        _raw_spin_unlock_irqrestore(&mut (*rs).lock, flags);
        if ret == 0 {
            atomic_inc(&mut (*rs).missed);
        }
        return ret;
    }

    if !raw_spin_trylock_irqsave(&mut (*rs).lock, &mut flags) {
        if (read_once_u32(&(*rs).flags) & RATELIMIT_INITIALIZED) != 0
            && atomic_read(&(*rs).rs_n_left) > 0
            && atomic_dec_return(&mut (*rs).rs_n_left) >= 0
        {
            ret = 1;
        }
        if ret == 0 {
            atomic_inc(&mut (*rs).missed);
        }
        return ret;
    }

    if ((*rs).flags & RATELIMIT_INITIALIZED) == 0 {
        (*rs).begin = read_jiffies();
        (*rs).flags |= RATELIMIT_INITIALIZED;
        atomic_set(&mut (*rs).rs_n_left, (*rs).burst);
    }

    let deadline = (*rs).begin.wrapping_add(interval as c_ulong);
    if time_is_before_jiffies(deadline) {
        atomic_set(&mut (*rs).rs_n_left, (*rs).burst);
        (*rs).begin = read_jiffies();
        if ((*rs).flags & RATELIMIT_MSG_ON_RELEASE) == 0 {
            let m = atomic_xchg_relaxed(&mut (*rs).missed, 0);
            if m != 0 {
                _printk_deferred(
                    b"\x014%s: %d callbacks suppressed\n\0".as_ptr() as *const c_char,
                    func,
                    m,
                );
            }
        }
    }

    if atomic_read(&(*rs).rs_n_left) > 0 && atomic_dec_return(&mut (*rs).rs_n_left) >= 0 {
        ret = 1;
    }

    _raw_spin_unlock_irqrestore(&mut (*rs).lock, flags);
    if ret == 0 {
        atomic_inc(&mut (*rs).missed);
    }
    ret
}

kernel::export_c_symbol!(___ratelimit);
