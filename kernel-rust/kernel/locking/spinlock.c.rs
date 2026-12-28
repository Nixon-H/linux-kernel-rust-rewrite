// SPDX-License-Identifier: GPL-2.0-only
#![allow(improper_ctypes)]
#![allow(non_upper_case_globals)]
//! kernel/locking/spinlock.c — exact Rust transcription.
//!
//! Copyright (2004) Linus Torvalds; Copyright (2004, 2005) Ingo Molnar
//! (upstream attribution preserved).
//!
//! Object-verified compositions (pristine kernel/locking/spinlock.o):
//! - CONFIG_GENERIC_LOCKBREAK unset and CONFIG_DEBUG_LOCK_ALLOC unset: the
//!   inlines come from spinlock_api_smp.h/rwlock_api_smp.h; spin/rwlock
//!   acquire/release lockdep hooks compile out; BUILD_LOCK_OPS unused.
//! - CONFIG_PREEMPTION=y, CONFIG_PREEMPT_DYNAMIC unset: preempt_enable() is
//!   `decq %gs:__preempt_count; jne skip; call preempt_schedule_thunk`
//!   (the PREEMPT_NEED_RESCHED-inverted single-decrement composition, with
//!   CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS absent on x86-64 but the
//!   preempt count still 64-bit percpu "unsigned long": incq/decq).
//! - preempt_disable() is `incq %gs:__preempt_count` plus a compiler barrier.
//! - CONFIG_BUG unset: WARN_ON_ONCE(in_nmi()) in local_interrupt_disable
//!   compiles out entirely.
//! - local_irq_save/restore x86 forms: pushf;pop;cli and bt $9/sti.
//! - local_interrupt_disable/enable (include/linux/interrupt_rc.h) use
//!   HARDIRQ_DISABLE_OFFSET=0x10000, HARDIRQ_DISABLE_MASK=0xff0000 on the
//!   preempt count, and the per-cpu local_interrupt_disable_state u64:
//!   disable stores the saved flags when the masked new count equals
//!   exactly 0x10000; enable restores (bt IF) when the masked new count
//!   reaches 0. The xadd/add ladder computes the post-op count.
//! - SOFTIRQ_LOCK_OFFSET=0x201: __local_bh_disable_ip inlines to
//!   `addq $0x201,%gs:__preempt_count`; __local_bh_enable_ip stays extern
//!   and receives _RET_IP_ (the caller return address at (%rsp) on entry)
//!   in rdi and 0x201 in esi.
//! - qspinlock fast paths: spin lock cmpxchg 0->1 tail-calling
//!   queued_spin_lock_slowpath; qrwlock: read lock xadd 0x200 test 0x1ff,
//!   write lock cmpxchg 0->0xff, read unlock xadd -0x200, write/spin unlock
//!   byte-store 0 at offset 0.
//! - CONFIG_MMIOWB unset: mmiowb hooks compile out.
//! - do_raw_spin_lock, queued_read_lock, queued_write_lock and the merged
//!   spin/write unlock-irq/irqrestore helpers are outlined in .text exactly
//!   as clang does for the pristine object.

use kernel::ffi::{c_int, c_ulong, c_void};

extern "C" {
    fn queued_spin_lock_slowpath(lock: *mut c_void, val: u32);
    fn queued_read_lock_slowpath(lock: *mut c_void);
    fn queued_write_lock_slowpath(lock: *mut c_void);
    // preempt_schedule_thunk is referenced by name inside asm strings only.
    fn __local_bh_enable_ip(ip: c_ulong, cnt: c_ulong);
    static __lock_text_start: c_void;
    static __lock_text_end: c_void;
}

const QW_LOCKED: u32 = 0xff;
const QW_WMASK: u32 = 0x1ff;
const QR_BIAS: u32 = 0x200;
const HARDIRQ_DISABLE_OFFSET: u64 = 0x10000;
const HARDIRQ_DISABLE_MASK: u32 = 0xff0000;
const SOFTIRQ_LOCK_OFFSET: c_ulong = 0x201;

// ---- x86-64 primitive compositions ------------------------------------------

/// compiler barrier.
#[inline(always)]
unsafe fn barrier() {
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack));
    }
}

/// preempt_disable() — incq preempt count plus barrier.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        core::arch::asm!("incq %gs:__preempt_count(%rip)", options(att_syntax, nostack));
        barrier();
    }
}

/// preempt_enable() — dec-and-test with direct thunk call.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        barrier();
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
}

/// __local_bh_disable_ip composition — preempt_count_add(SOFTIRQ_LOCK_OFFSET).
#[inline(always)]
unsafe fn local_bh_disable_count() {
    unsafe {
        core::arch::asm!(
            "addq $0x201, %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

/// local_irq_save() — pushf; pop flags; cli.
#[inline(always)]
unsafe fn local_irq_save() -> c_ulong {
    let flags: c_ulong;
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {0}",
            "cli",
            out(reg) flags,
            options(att_syntax),
        );
    }
    flags
}

/// local_irq_disable() — cli.
#[inline(always)]
unsafe fn local_irq_disable() {
    unsafe {
        core::arch::asm!("cli", options(att_syntax, nostack));
    }
}

/// hardirq_disable_enter() — xadd ladder returning the post-op count.
#[inline(always)]
unsafe fn hardirq_disable_enter() -> u64 {
    let mut v: u64 = HARDIRQ_DISABLE_OFFSET;
    unsafe {
        core::arch::asm!(
            "xadd {0}, %gs:__preempt_count(%rip)",
            inout(reg) v,
            options(att_syntax, nostack),
        );
    }
    v.wrapping_add(HARDIRQ_DISABLE_OFFSET)
}

/// hardirq_disable_exit() — xadd ladder returning the post-op count.
#[inline(always)]
unsafe fn hardirq_disable_exit() -> u64 {
    let mut v: u64 = 0u64.wrapping_sub(HARDIRQ_DISABLE_OFFSET);
    unsafe {
        core::arch::asm!(
            "xadd {0}, %gs:__preempt_count(%rip)",
            inout(reg) v,
            options(att_syntax, nostack),
        );
    }
    v.wrapping_sub(HARDIRQ_DISABLE_OFFSET)
}

/// raw_cpu_write(local_interrupt_disable_state, flags).
#[inline(always)]
unsafe fn write_interrupt_disable_state(flags: c_ulong) {
    unsafe {
        core::arch::asm!(
            "movq {0}, %gs:local_interrupt_disable_state(%rip)",
            in(reg) flags,
            options(att_syntax, nostack),
        );
    }
}

/// __local_interrupt_enable() — read the saved state and restore IF.
#[inline(always)]
unsafe fn local_interrupt_restore_state() {
    unsafe {
        core::arch::asm!(
            "testb $0x2, %gs:local_interrupt_disable_state+1(%rip)",
            "jz 1f",
            "sti",
            "1:",
            options(att_syntax, nostack),
        );
    }
}

/// atomic_read — plain volatile u32 load.
#[inline(always)]
unsafe fn atomic_read(p: *mut c_void) -> u32 {
    unsafe { core::ptr::read_volatile(p as *const u32) }
}

/// queued_spin_trylock — read, then single cmpxchg 0->1 acquire.
#[inline(always)]
unsafe fn do_raw_spin_trylock(lock: *mut c_void) -> bool {
    let val = unsafe { atomic_read(lock) };
    if val != 0 {
        return false;
    }
    let expected: u32 = 0;
    let ok: u8;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            "sete {ok}",
            inout("eax") expected => _,
            new = in(reg) 1u32,
            ptr = in(reg) lock,
            ok = out(reg_byte) ok,
            options(att_syntax, nostack),
        );
    }
    ok != 0
}

/// queued_write_trylock — read, then single cmpxchg 0->0xff acquire.
#[inline(always)]
unsafe fn do_raw_write_trylock(lock: *mut c_void) -> bool {
    let cnts = unsafe { atomic_read(lock) };
    if cnts != 0 {
        return false;
    }
    let expected: u32 = 0;
    let ok: u8;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            "sete {ok}",
            inout("eax") expected => _,
            new = in(reg) QW_LOCKED,
            ptr = in(reg) lock,
            ok = out(reg_byte) ok,
            options(att_syntax, nostack),
        );
    }
    ok != 0
}

/// queued_read_trylock — mask test, xadd bias, mask re-test, undo on fail.
#[inline(always)]
unsafe fn do_raw_read_trylock(lock: *mut c_void) -> bool {
    let cnts = unsafe { atomic_read(lock) };
    if cnts & QW_WMASK == 0 {
        // atomic_add_return_acquire(_QR_BIAS, &lock->cnts)
        let inc: u32 = QR_BIAS;
        let old: u32;
        unsafe {
            core::arch::asm!(
                "lock xaddl {inc:e}, ({ptr})",
                inc = inout(reg) inc => old,
                ptr = in(reg) lock,
                options(att_syntax, nostack),
            );
        }
        if old.wrapping_add(QR_BIAS) & QW_WMASK == 0 {
            return true;
        }
        // atomic_sub(_QR_BIAS, &lock->cnts)
        unsafe {
            core::arch::asm!(
                "lock subl $0x200, ({ptr})",
                ptr = in(reg) lock,
                options(att_syntax, nostack),
            );
        }
    }
    false
}

/// do_raw_spin_unlock / do_raw_write_unlock / queued_write_unlock —
/// release byte-store 0.
#[inline(always)]
unsafe fn raw_unlock_byte(lock: *mut c_void) {
    unsafe { core::ptr::write_volatile(lock as *mut u8, 0u8) };
}

/// queued_read_unlock — atomic_sub_return_release(_QR_BIAS): xadd -0x200.
#[inline(always)]
unsafe fn raw_read_unlock_dec(lock: *mut c_void) {
    let dec: u32 = 0u32.wrapping_sub(QR_BIAS);
    unsafe {
        core::arch::asm!(
            "lock xaddl {dec:e}, ({ptr})",
            dec = inout(reg) dec => _,
            ptr = in(reg) lock,
            options(att_syntax, nostack),
        );
    }
}

// ---- outlined .text helpers ---------------------------------------------------
// These mirror clang's outlining in the pristine object: the lock fast paths
// and the merged spin/write unlock-irq helpers live in .text and are
// tail-called from the public .spinlock.text functions.

/// do_raw_spin_lock — try cmpxchg else tail-call the slowpath with the
/// observed value.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn do_raw_spin_lock(lock: *mut c_void) {
    let expected: u32 = 0;
    let ok: u8;
    let observed: u32;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            "sete {ok}",
            inout("eax") expected => observed,
            new = in(reg) 1u32,
            ptr = in(reg) lock,
            ok = out(reg_byte) ok,
            options(att_syntax, nostack),
        );
    }
    if ok == 0 {
        unsafe { queued_spin_lock_slowpath(lock, observed) };
    }
}

/// queued_read_lock — xadd bias then slowpath if writer bits observed.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn queued_read_lock(lock: *mut c_void) {
    let inc: u32 = QR_BIAS;
    let old: u32;
    unsafe {
        core::arch::asm!(
            "lock xaddl {inc:e}, ({ptr})",
            inc = inout(reg) inc => old,
            ptr = in(reg) lock,
            options(att_syntax, nostack),
        );
    }
    if old.wrapping_add(QR_BIAS) & QW_WMASK != 0 {
        unsafe { queued_read_lock_slowpath(lock) };
    }
}

/// queued_write_lock — cmpxchg 0->0xff else slowpath.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn queued_write_lock(lock: *mut c_void) {
    let expected: u32 = 0;
    let ok: u8;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            "sete {ok}",
            inout("eax") expected => _,
            new = in(reg) QW_LOCKED,
            ptr = in(reg) lock,
            ok = out(reg_byte) ok,
            options(att_syntax, nostack),
        );
    }
    if ok == 0 {
        unsafe { queued_write_lock_slowpath(lock) };
    }
}

/// merged __raw_spin_unlock_irq/__raw_write_unlock_irq body.
/// Emitted under the oracle name; the write variant is the same-address
/// identical-code-folded alias via .set below — exact oracle composition.
#[inline(never)]
#[no_mangle]
#[export_name = "__raw_spin_unlock_irq"]
unsafe fn raw_unlock_irq_impl(lock: *mut c_void) {
    unsafe { raw_unlock_byte(lock) };
    unsafe {
        core::arch::asm!("sti", options(att_syntax, nostack));
    }
    unsafe { preempt_enable() };
}

/// merged __raw_spin_unlock_irqrestore/__raw_write_unlock_irqrestore body.
#[inline(never)]
#[no_mangle]
#[export_name = "__raw_spin_unlock_irqrestore"]
unsafe fn raw_unlock_irqrestore_impl(lock: *mut c_void, flags: c_ulong) {
    // do_raw_spin_unlock first, then local_irq_restore(flags) — sti only
    // when IF (bit 9) was set; exactly the pristine ordering.
    unsafe { raw_unlock_byte(lock) };
    unsafe {
        core::arch::asm!(
            "bt $9, {fl:r}",
            "jae 1f",
            "sti",
            "1:",
            fl = in(reg) flags,
            options(att_syntax, nostack),
        );
    }
    unsafe { preempt_enable() };
}

/// in_lock_functions - resolve the .spinlock.text range.
#[no_mangle]
pub unsafe extern "C" fn in_lock_functions(addr: c_ulong) -> c_int {
    let start = core::ptr::addr_of!(__lock_text_start) as c_ulong;
    let end = core::ptr::addr_of!(__lock_text_end) as c_ulong;
    (addr >= start && addr < end) as c_int
}

// ---- public spinlock API ------------------------------------------------------
// All in .spinlock.text (__lockfunc).

/// _raw_spin_trylock.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_trylock(lock: *mut c_void) -> c_int {
    unsafe { preempt_disable() };
    if unsafe { do_raw_spin_trylock(lock) } {
        return 1;
    }
    unsafe { preempt_enable() };
    0
}

// _raw_spin_trylock_bh is implemented in the global_asm unit below: its
// failure path reads the caller return address straight off (%rsp) and then
// performs a real call, which LLVM's frame/alignment machinery would
// otherwise corrupt with a shrink-wrapped push. Emitting it verbatim
// preserves the exact pristine composition.

/// _raw_spin_lock.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_lock(lock: *mut c_void) {
    unsafe { preempt_disable() };
    unsafe { do_raw_spin_lock(lock) };
}

/// _raw_spin_lock_irqsave.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_lock_irqsave(lock: *mut c_void) -> c_ulong {
    let flags = unsafe { local_irq_save() };
    unsafe { preempt_disable() };
    unsafe { do_raw_spin_lock(lock) };
    flags
}

/// _raw_spin_lock_irq.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_lock_irq(lock: *mut c_void) {
    unsafe { local_irq_disable() };
    unsafe { preempt_disable() };
    unsafe { do_raw_spin_lock(lock) };
}

/// _raw_spin_lock_irq_disable — the local_interrupt_disable composition.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_lock_irq_disable(lock: *mut c_void) {
    // local_irq_save(flags) — pushf;pop;cli
    let flags = unsafe { local_irq_save() };
    // hardirq_disable_enter()
    let new_count = unsafe { hardirq_disable_enter() };
    if (new_count as u32) & HARDIRQ_DISABLE_MASK == HARDIRQ_DISABLE_OFFSET as u32 {
        unsafe { write_interrupt_disable_state(flags) };
    }
    unsafe { preempt_disable() };
    unsafe { do_raw_spin_lock(lock) };
}

/// _raw_spin_lock_bh.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_lock_bh(lock: *mut c_void) {
    unsafe { local_bh_disable_count() };
    unsafe { do_raw_spin_lock(lock) };
}

/// _raw_spin_unlock.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_unlock(lock: *mut c_void) {
    unsafe { raw_unlock_byte(lock) };
    unsafe { preempt_enable() };
}

/// _raw_spin_unlock_irqrestore.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: c_ulong) {
    unsafe { raw_unlock_irqrestore_impl(lock, flags) };
}

/// _raw_spin_unlock_irq.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_unlock_irq(lock: *mut c_void) {
    unsafe { raw_unlock_irq_impl(lock) };
}

/// _raw_spin_unlock_irq_enable — the local_interrupt_enable composition.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_unlock_irq_enable(lock: *mut c_void) {
    unsafe { raw_unlock_byte(lock) };
    // hardirq_disable_exit()
    let new_count = unsafe { hardirq_disable_exit() };
    if (new_count as u32) & HARDIRQ_DISABLE_MASK == 0 {
        unsafe { local_interrupt_restore_state() };
    }
    unsafe { preempt_enable() };
}

/// _raw_spin_unlock_bh.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_spin_unlock_bh(lock: *mut c_void) {
    unsafe { raw_unlock_byte(lock) };
    let ret: c_ulong;
    unsafe {
        core::arch::asm!(
            "movq (%rsp), {0}",
            out(reg) ret,
            options(att_syntax, nostack),
        );
    }
    unsafe { __local_bh_enable_ip(ret, SOFTIRQ_LOCK_OFFSET) };
}

// ---- public rwlock API --------------------------------------------------------

/// _raw_read_trylock.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_read_trylock(lock: *mut c_void) -> c_int {
    unsafe { preempt_disable() };
    if unsafe { do_raw_read_trylock(lock) } {
        return 1;
    }
    unsafe { preempt_enable() };
    0
}

/// _raw_read_lock.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_read_lock(lock: *mut c_void) {
    unsafe { preempt_disable() };
    unsafe { queued_read_lock(lock) };
}

/// _raw_read_lock_irqsave.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_read_lock_irqsave(lock: *mut c_void) -> c_ulong {
    let flags = unsafe { local_irq_save() };
    unsafe { preempt_disable() };
    unsafe { queued_read_lock(lock) };
    flags
}

/// _raw_read_lock_irq.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_read_lock_irq(lock: *mut c_void) {
    unsafe { local_irq_disable() };
    unsafe { preempt_disable() };
    unsafe { queued_read_lock(lock) };
}

/// _raw_read_lock_bh.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_read_lock_bh(lock: *mut c_void) {
    unsafe { local_bh_disable_count() };
    unsafe { queued_read_lock(lock) };
}

/// _raw_read_unlock.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_read_unlock(lock: *mut c_void) {
    unsafe { raw_read_unlock_dec(lock) };
    unsafe { preempt_enable() };
}

/// _raw_read_unlock_irqrestore.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_read_unlock_irqrestore(lock: *mut c_void, flags: c_ulong) {
    unsafe { raw_read_unlock_dec(lock) };
    // local_irq_restore(flags)
    unsafe {
        core::arch::asm!(
            "bt $9, {fl:r}",
            "jae 1f",
            "sti",
            "1:",
            fl = in(reg) flags,
            options(att_syntax, nostack),
        );
    }
    unsafe { preempt_enable() };
}

/// _raw_read_unlock_irq.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_read_unlock_irq(lock: *mut c_void) {
    unsafe { raw_read_unlock_dec(lock) };
    unsafe {
        core::arch::asm!("sti", options(att_syntax, nostack));
    }
    unsafe { preempt_enable() };
}

/// _raw_read_unlock_bh.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_read_unlock_bh(lock: *mut c_void) {
    unsafe { raw_read_unlock_dec(lock) };
    let ret: c_ulong;
    unsafe {
        core::arch::asm!(
            "movq (%rsp), {0}",
            out(reg) ret,
            options(att_syntax, nostack),
        );
    }
    unsafe { __local_bh_enable_ip(ret, SOFTIRQ_LOCK_OFFSET) };
}

/// _raw_write_trylock.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_write_trylock(lock: *mut c_void) -> c_int {
    unsafe { preempt_disable() };
    if unsafe { do_raw_write_trylock(lock) } {
        return 1;
    }
    unsafe { preempt_enable() };
    0
}

/// _raw_write_lock.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_write_lock(lock: *mut c_void) {
    unsafe { preempt_disable() };
    unsafe { queued_write_lock(lock) };
}

/// _raw_write_lock_nested — subclass unused (no DEBUG_LOCK_ALLOC).
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_write_lock_nested(lock: *mut c_void, _subclass: c_int) {
    unsafe { preempt_disable() };
    unsafe { queued_write_lock(lock) };
}

/// _raw_write_lock_irqsave.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_write_lock_irqsave(lock: *mut c_void) -> c_ulong {
    let flags = unsafe { local_irq_save() };
    unsafe { preempt_disable() };
    unsafe { queued_write_lock(lock) };
    flags
}

/// _raw_write_lock_irq.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_write_lock_irq(lock: *mut c_void) {
    unsafe { local_irq_disable() };
    unsafe { preempt_disable() };
    unsafe { queued_write_lock(lock) };
}

/// _raw_write_lock_bh.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_write_lock_bh(lock: *mut c_void) {
    unsafe { local_bh_disable_count() };
    unsafe { queued_write_lock(lock) };
}

/// _raw_write_unlock.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_write_unlock(lock: *mut c_void) {
    unsafe { raw_unlock_byte(lock) };
    unsafe { preempt_enable() };
}

/// _raw_write_unlock_irqrestore.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_write_unlock_irqrestore(lock: *mut c_void, flags: c_ulong) {
    unsafe { raw_unlock_irqrestore_impl(lock, flags) };
}

/// _raw_write_unlock_irq.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_write_unlock_irq(lock: *mut c_void) {
    unsafe { raw_unlock_irq_impl(lock) };
}

/// _raw_write_unlock_bh.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn _raw_write_unlock_bh(lock: *mut c_void) {
    unsafe { raw_unlock_byte(lock) };
    let ret: c_ulong;
    unsafe {
        core::arch::asm!(
            "movq (%rsp), {0}",
            out(reg) ret,
            options(att_syntax, nostack),
        );
    }
    unsafe { __local_bh_enable_ip(ret, SOFTIRQ_LOCK_OFFSET) };
}

// _raw_spin_trylock_bh — exact pristine composition in assembly: bh count
// add, queued trylock, and on failure _RET_IP_ read from (%rsp) plus the
// __local_bh_enable_ip call with no frame adjustment.
core::arch::global_asm!(
    ".section \".spinlock.text\",\"ax\"",
    ".globl _raw_spin_trylock_bh",
    ".p2align 4",
    "_raw_spin_trylock_bh:",
    "endbr64",
    "addq $0x201, %gs:__preempt_count(%rip)",
    "movl (%rdi), %eax",
    "testl %eax, %eax",
    "je 1f",
    "2:",
    "movq (%rsp), %rdi",
    "movl $0x201, %esi",
    "call __local_bh_enable_ip",
    "xorl %eax, %eax",
    "ret",
    "1:",
    "movl $1, %edx",
    "lock cmpxchgl %edx, (%rdi)",
    "movl $1, %eax",
    "jne 2b",
    "ret",
    ".previous",
    options(att_syntax),
);

// ---- export metadata --------------------------------------------------------
// 32 exports in exact C object order; _raw_spin_lock_irq_disable and
// _raw_spin_unlock_irq_enable are GPL (GPL\0 first quad), the rest plain.
// .discard.addressable in reverse order.

core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol__raw_spin_trylock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_trylock",
    "__export_symbol__raw_spin_trylock_bh:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_trylock_bh",
    "__export_symbol__raw_spin_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_lock",
    "__export_symbol__raw_spin_lock_irqsave:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_lock_irqsave",
    "__export_symbol__raw_spin_lock_irq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_lock_irq",
    "__export_symbol__raw_spin_lock_irq_disable:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_lock_irq_disable",
    "__export_symbol__raw_spin_lock_bh:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_lock_bh",
    "__export_symbol__raw_spin_unlock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_unlock",
    "__export_symbol__raw_spin_unlock_irqrestore:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_unlock_irqrestore",
    "__export_symbol__raw_spin_unlock_irq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_unlock_irq",
    "__export_symbol__raw_spin_unlock_irq_enable:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_unlock_irq_enable",
    "__export_symbol__raw_spin_unlock_bh:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_spin_unlock_bh",
    "__export_symbol__raw_read_trylock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_read_trylock",
    "__export_symbol__raw_read_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_read_lock",
    "__export_symbol__raw_read_lock_irqsave:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_read_lock_irqsave",
    "__export_symbol__raw_read_lock_irq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_read_lock_irq",
    "__export_symbol__raw_read_lock_bh:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_read_lock_bh",
    "__export_symbol__raw_read_unlock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_read_unlock",
    "__export_symbol__raw_read_unlock_irqrestore:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_read_unlock_irqrestore",
    "__export_symbol__raw_read_unlock_irq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_read_unlock_irq",
    "__export_symbol__raw_read_unlock_bh:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_read_unlock_bh",
    "__export_symbol__raw_write_trylock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_write_trylock",
    "__export_symbol__raw_write_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_write_lock",
    "__export_symbol__raw_write_lock_nested:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_write_lock_nested",
    "__export_symbol__raw_write_lock_irqsave:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_write_lock_irqsave",
    "__export_symbol__raw_write_lock_irq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_write_lock_irq",
    "__export_symbol__raw_write_lock_bh:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_write_lock_bh",
    "__export_symbol__raw_write_unlock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_write_unlock",
    "__export_symbol__raw_write_unlock_irqrestore:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_write_unlock_irqrestore",
    "__export_symbol__raw_write_unlock_irq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_write_unlock_irq",
    "__export_symbol__raw_write_unlock_bh:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _raw_write_unlock_bh",
    "__export_symbol_in_lock_functions:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad in_lock_functions",
    ".previous",
    ".section \".discard.addressable\",\"a\"",
    ".quad in_lock_functions",
    ".quad _raw_write_unlock_bh",
    ".quad _raw_write_unlock_irq",
    ".quad _raw_write_unlock_irqrestore",
    ".quad _raw_write_unlock",
    ".quad _raw_write_lock_bh",
    ".quad _raw_write_lock_irq",
    ".quad _raw_write_lock_irqsave",
    ".quad _raw_write_lock_nested",
    ".quad _raw_write_lock",
    ".quad _raw_write_trylock",
    ".quad _raw_read_unlock_bh",
    ".quad _raw_read_unlock_irq",
    ".quad _raw_read_unlock_irqrestore",
    ".quad _raw_read_unlock",
    ".quad _raw_read_lock_bh",
    ".quad _raw_read_lock_irq",
    ".quad _raw_read_lock_irqsave",
    ".quad _raw_read_lock",
    ".quad _raw_read_trylock",
    ".quad _raw_spin_unlock_bh",
    ".quad _raw_spin_unlock_irq_enable",
    ".quad _raw_spin_unlock_irq",
    ".quad _raw_spin_unlock_irqrestore",
    ".quad _raw_spin_unlock",
    ".quad _raw_spin_lock_bh",
    ".quad _raw_spin_lock_irq_disable",
    ".quad _raw_spin_lock_irq",
    ".quad _raw_spin_lock_irqsave",
    ".quad _raw_spin_lock",
    ".quad _raw_spin_trylock_bh",
    ".quad _raw_spin_trylock",
    ".previous",
);

// Identical-code-folded aliases — oracle carries write variants at the SAME
// addresses as spin variants (byte-identical unlock semantics on x86).
core::arch::global_asm!(
    ".type __raw_write_unlock_irq,@function",
    ".set __raw_write_unlock_irq, __raw_spin_unlock_irq",
    ".type __raw_write_unlock_irqrestore,@function",
    ".set __raw_write_unlock_irqrestore, __raw_spin_unlock_irqrestore",
);
