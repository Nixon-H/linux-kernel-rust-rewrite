// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/time/timer_list.c`.
//!
//! Configuration: x86-64 SMP, `CONFIG_NR_CPUS=2`, `CONFIG_HIGH_RES_TIMERS=n`,
//! `CONFIG_TICK_ONESHOT=n`, `CONFIG_PROC_FS=n`, `CONFIG_MAGIC_SYSRQ` absent.
//! With procfs disabled the only live caller is the SysRq path, so the C
//! compiler specializes `SEQ_printf` for `m == NULL`; the transcription keeps
//! exactly that vprintk-only undefined-call surface.  The full procfs iterator
//! implementation is compile-time-disabled upstream and is therefore absent.

#![allow(dead_code)]
#![allow(missing_docs)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

const HRTIMER_MAX_CLOCK_BASES: u32 = 8;
const HRTIMER_RES_LOW_RES: u32 = 4_000_000;
const NR_CPUS_SMALL_BITS: u32 = 2;

/// Exact field layout of `struct clock_event_device` in this configuration.
#[repr(C, align(64))]
pub struct ClockEventDevice {
    event_handler: usize,
    set_next_event: usize,
    set_next_ktime: usize,
    set_next_coupled: usize,
    next_event: i64,
    max_delta_ns: u64,
    min_delta_ns: u64,
    mult: u32,
    shift: u32,
    state_use_accessors: c_int,
    features: c_uint,
    cs_id: c_uint,
    next_event_forced: c_uint,
    retries: c_ulong,
    set_state_periodic: usize,
    set_state_oneshot: usize,
    set_state_oneshot_stopped: usize,
    set_state_shutdown: usize,
    tick_resume: usize,
    broadcast: usize,
    suspend: usize,
    resume: usize,
    min_delta_ticks: c_ulong,
    max_delta_ticks: c_ulong,
    name: *const c_char,
    rating: c_int,
    irq: c_int,
    bound_on: c_int,
    cpumask: *const bindings::cpumask,
    list: bindings::list_head,
    owner: *mut c_void,
}

const _: () = assert!(core::mem::size_of::<ClockEventDevice>() == 0x100);
const _: () = assert!(core::mem::align_of::<ClockEventDevice>() == 0x40);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, event_handler) == 0x00);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, set_next_event) == 0x08);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, set_next_ktime) == 0x10);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, set_next_coupled) == 0x18);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, next_event) == 0x20);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, max_delta_ns) == 0x28);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, min_delta_ns) == 0x30);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, mult) == 0x38);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, shift) == 0x3c);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, state_use_accessors) == 0x40);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, features) == 0x44);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, cs_id) == 0x48);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, next_event_forced) == 0x4c);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, retries) == 0x50);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, set_state_periodic) == 0x58);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, set_state_oneshot) == 0x60);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, set_state_oneshot_stopped) == 0x68);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, set_state_shutdown) == 0x70);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, tick_resume) == 0x78);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, broadcast) == 0x80);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, suspend) == 0x88);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, resume) == 0x90);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, min_delta_ticks) == 0x98);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, max_delta_ticks) == 0xa0);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, name) == 0xa8);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, rating) == 0xb0);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, irq) == 0xb4);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, bound_on) == 0xb8);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, cpumask) == 0xc0);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, list) == 0xc8);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, owner) == 0xd8);

/// Exact `struct tick_device` layout.
#[repr(C)]
pub struct TickDevice {
    evtdev: *mut ClockEventDevice,
    mode: c_int,
}

const _: () = assert!(core::mem::size_of::<TickDevice>() == 16);
const _: () = assert!(core::mem::align_of::<TickDevice>() == 8);
const _: () = assert!(core::mem::offset_of!(TickDevice, evtdev) == 0);
const _: () = assert!(core::mem::offset_of!(TickDevice, mode) == 8);

/// Flattened exact `struct rb_node_linked` layout.
#[repr(C)]
pub struct RbNodeLinked {
    rb_parent_color: c_ulong,
    rb_right: *mut c_void,
    rb_left: *mut c_void,
    prev: *mut RbNodeLinked,
    next: *mut RbNodeLinked,
}

const _: () = assert!(core::mem::size_of::<RbNodeLinked>() == 0x28);
const _: () = assert!(core::mem::align_of::<RbNodeLinked>() == 8);
const _: () = assert!(core::mem::offset_of!(RbNodeLinked, rb_parent_color) == 0);
const _: () = assert!(core::mem::offset_of!(RbNodeLinked, rb_right) == 8);
const _: () = assert!(core::mem::offset_of!(RbNodeLinked, rb_left) == 0x10);
const _: () = assert!(core::mem::offset_of!(RbNodeLinked, prev) == 0x18);
const _: () = assert!(core::mem::offset_of!(RbNodeLinked, next) == 0x20);

/// Exact `struct timerqueue_linked_node` layout.
#[repr(C)]
pub struct TimerqueueLinkedNode {
    node: RbNodeLinked,
    expires: i64,
}

const _: () = assert!(core::mem::size_of::<TimerqueueLinkedNode>() == 0x30);
const _: () = assert!(core::mem::align_of::<TimerqueueLinkedNode>() == 8);
const _: () = assert!(core::mem::offset_of!(TimerqueueLinkedNode, node) == 0);
const _: () = assert!(core::mem::offset_of!(TimerqueueLinkedNode, expires) == 0x28);

/// Exact `struct hrtimer` layout.
#[repr(C)]
pub struct Hrtimer {
    node: TimerqueueLinkedNode,
    base: *mut HrtimerClockBase,
    is_queued: bool,
    is_rel: bool,
    is_soft: bool,
    is_hard: bool,
    is_lazy: bool,
    _softexpires: i64,
    function: usize,
}

const _: () = assert!(core::mem::size_of::<Hrtimer>() == 0x50);
const _: () = assert!(core::mem::align_of::<Hrtimer>() == 8);
const _: () = assert!(core::mem::offset_of!(Hrtimer, node) == 0);
const _: () = assert!(core::mem::offset_of!(Hrtimer, base) == 0x30);
const _: () = assert!(core::mem::offset_of!(Hrtimer, is_queued) == 0x38);
const _: () = assert!(core::mem::offset_of!(Hrtimer, is_rel) == 0x39);
const _: () = assert!(core::mem::offset_of!(Hrtimer, is_soft) == 0x3a);
const _: () = assert!(core::mem::offset_of!(Hrtimer, is_hard) == 0x3b);
const _: () = assert!(core::mem::offset_of!(Hrtimer, is_lazy) == 0x3c);
const _: () = assert!(core::mem::offset_of!(Hrtimer, _softexpires) == 0x40);
const _: () = assert!(core::mem::offset_of!(Hrtimer, function) == 0x48);

/// Exact `struct timerqueue_linked_head` layout.
#[repr(C)]
pub struct TimerqueueLinkedHead {
    rb_node: *mut c_void,
    rb_leftmost: *mut TimerqueueLinkedNode,
}

const _: () = assert!(core::mem::size_of::<TimerqueueLinkedHead>() == 0x10);
const _: () = assert!(core::mem::align_of::<TimerqueueLinkedHead>() == 8);
const _: () = assert!(core::mem::offset_of!(TimerqueueLinkedHead, rb_node) == 0);
const _: () = assert!(core::mem::offset_of!(TimerqueueLinkedHead, rb_leftmost) == 8);

/// Exact `struct hrtimer_clock_base` layout, cacheline aligned on x86-64.
#[repr(C, align(64))]
pub struct HrtimerClockBase {
    cpu_base: *mut HrtimerCpuBase,
    index: c_uint,
    clockid: c_int,
    seq: u32,
    expires_next: i64,
    running: *mut Hrtimer,
    active: TimerqueueLinkedHead,
    offset: i64,
}

const _: () = assert!(core::mem::size_of::<HrtimerClockBase>() == 0x40);
const _: () = assert!(core::mem::align_of::<HrtimerClockBase>() == 0x40);
const _: () = assert!(core::mem::offset_of!(HrtimerClockBase, cpu_base) == 0);
const _: () = assert!(core::mem::offset_of!(HrtimerClockBase, index) == 8);
const _: () = assert!(core::mem::offset_of!(HrtimerClockBase, clockid) == 0xc);
const _: () = assert!(core::mem::offset_of!(HrtimerClockBase, seq) == 0x10);
const _: () = assert!(core::mem::offset_of!(HrtimerClockBase, expires_next) == 0x18);
const _: () = assert!(core::mem::offset_of!(HrtimerClockBase, running) == 0x20);
const _: () = assert!(core::mem::offset_of!(HrtimerClockBase, active) == 0x28);
const _: () = assert!(core::mem::offset_of!(HrtimerClockBase, offset) == 0x38);

/// Exact `struct __call_single_node` layout in this 64-bit configuration.
#[repr(C)]
pub struct CallSingleNode {
    llist: bindings::llist_node,
    flags: CallSingleNodeFlags,
    src: u16,
    dst: u16,
}

#[repr(C)]
union CallSingleNodeFlags {
    u_flags: u32,
    a_flags: bindings::atomic_t,
}

const _: () = assert!(core::mem::size_of::<CallSingleNode>() == 0x10);
const _: () = assert!(core::mem::align_of::<CallSingleNode>() == 8);
const _: () = assert!(core::mem::offset_of!(CallSingleNode, llist) == 0);
const _: () = assert!(core::mem::offset_of!(CallSingleNode, flags) == 8);
const _: () = assert!(core::mem::offset_of!(CallSingleNode, src) == 0xc);
const _: () = assert!(core::mem::offset_of!(CallSingleNode, dst) == 0xe);
const _: () = assert!(core::mem::size_of::<CallSingleNodeFlags>() == 4);
const _: () = assert!(core::mem::align_of::<CallSingleNodeFlags>() == 4);

/// Exact `call_single_data_t` layout.  The upstream typedef applies
/// `__aligned(sizeof(struct __call_single_data))`, raising the natural
/// alignment of the underlying 32-byte struct from 8 to 32.
#[repr(C, align(32))]
pub struct CallSingleData {
    node: CallSingleNode,
    func: Option<unsafe extern "C" fn(*mut c_void)>,
    info: *mut c_void,
}

const _: () = assert!(core::mem::size_of::<CallSingleData>() == 0x20);
const _: () = assert!(core::mem::align_of::<CallSingleData>() == 0x20);
const _: () = assert!(core::mem::offset_of!(CallSingleData, node) == 0);
const _: () = assert!(core::mem::offset_of!(CallSingleData, func) == 0x10);
const _: () = assert!(core::mem::offset_of!(CallSingleData, info) == 0x18);

/// Exact complete `struct hrtimer_cpu_base` layout with high-res timers off.
#[repr(C, align(64))]
pub struct HrtimerCpuBase {
    lock: u32,
    cpu: c_uint,
    active_bases: c_uint,
    clock_was_set_seq: u32,
    hres_active: bool,
    deferred_rearm: bool,
    deferred_needs_update: bool,
    hang_detected: bool,
    softirq_activated: bool,
    online: bool,
    expires_next: i64,
    next_timer: *mut Hrtimer,
    softirq_expires_next: i64,
    softirq_next_timer: *mut Hrtimer,
    deferred_expires_next: i64,
    clock_base: [HrtimerClockBase; HRTIMER_MAX_CLOCK_BASES as usize],
    csd: CallSingleData,
}

const _: () = assert!(core::mem::size_of::<HrtimerCpuBase>() == 0x280);
const _: () = assert!(core::mem::align_of::<HrtimerCpuBase>() == 0x40);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, lock) == 0);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, cpu) == 4);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, active_bases) == 8);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, clock_was_set_seq) == 0xc);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, hres_active) == 0x10);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, deferred_rearm) == 0x11);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, deferred_needs_update) == 0x12);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, hang_detected) == 0x13);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, softirq_activated) == 0x14);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, online) == 0x15);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, expires_next) == 0x18);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, next_timer) == 0x20);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, softirq_expires_next) == 0x28);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, softirq_next_timer) == 0x30);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, deferred_expires_next) == 0x38);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, clock_base) == 0x40);
const _: () = assert!(core::mem::offset_of!(HrtimerCpuBase, csd) == 0x240);

unsafe extern "C" {
    static hrtimer_bases: HrtimerCpuBase;
    static __cpu_online_mask: u64;
    static nr_cpu_ids: c_uint;

    static tl_null_str: c_char;
    static tl_tick_mode_fmt: c_char;
    static tl_broadcast_device_fmt: c_char;
    static tl_per_cpu_device_fmt: c_char;
    static tl_clock_event_device_fmt: c_char;
    static tl_null_line_fmt: c_char;
    static tl_name_fmt: c_char;
    static tl_max_delta_fmt: c_char;
    static tl_min_delta_fmt: c_char;
    static tl_mult_fmt: c_char;
    static tl_shift_fmt: c_char;
    static tl_mode_fmt: c_char;
    static tl_next_event_fmt: c_char;
    static tl_set_next_event_fmt: c_char;
    static tl_shutdown_fmt: c_char;
    static tl_periodic_fmt: c_char;
    static tl_oneshot_fmt: c_char;
    static tl_oneshot_stopped_fmt: c_char;
    static tl_resume_fmt: c_char;
    static tl_event_handler_fmt: c_char;
    static tl_newline_fmt: c_char;
    static tl_retries_fmt: c_char;
    static tl_wakeup_device_fmt: c_char;
    static tl_timer_version_fmt: c_char;
    static tl_clock_bases_fmt: c_char;
    static tl_now_fmt: c_char;
    static tl_cpu_fmt: c_char;
    static tl_clock_fmt: c_char;
    static tl_base_fmt: c_char;
    static tl_index_fmt: c_char;
    static tl_resolution_fmt: c_char;
    static tl_active_timers_fmt: c_char;
    static tl_timer_fmt: c_char;
    static tl_queued_fmt: c_char;
    static tl_expires_fmt: c_char;
    static tl_broadcast_mask_fmt: c_char;

    fn ktime_get() -> i64;
    fn _raw_spin_lock_irqsave(lock: *mut c_void) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: c_ulong);
    fn tick_get_broadcast_device() -> *mut TickDevice;
    fn tick_get_broadcast_mask() -> *mut c_void;
    fn tick_get_device(cpu: c_int) -> *mut TickDevice;
    fn tick_get_wakeup_device(cpu: c_int) -> *const ClockEventDevice;
    fn vprintk(fmt: *const c_char, args: *mut bindings::__va_list_tag) -> c_int;
}

core::arch::global_asm!(
    r#"
    .section .rodata.str1.1, "aMS", @progbits, 1
tl_null_str:
    .asciz "<NULL>"
tl_tick_mode_fmt:
    .asciz "Tick Device: mode:     %d\n"
tl_broadcast_device_fmt:
    .asciz "Broadcast device\n"
tl_per_cpu_device_fmt:
    .asciz "Per CPU device: %d\n"
tl_clock_event_device_fmt:
    .asciz "Clock Event Device: "
tl_null_line_fmt:
    .asciz "<NULL>\n"
tl_name_fmt:
    .asciz "%s\n"
tl_max_delta_fmt:
    .asciz " max_delta_ns:   %llu\n"
tl_min_delta_fmt:
    .asciz " min_delta_ns:   %llu\n"
tl_mult_fmt:
    .asciz " mult:           %u\n"
tl_shift_fmt:
    .asciz " shift:          %u\n"
tl_mode_fmt:
    .asciz " mode:           %d\n"
tl_next_event_fmt:
    .asciz " next_event:     %lld nsecs\n"
tl_set_next_event_fmt:
    .asciz " set_next_event: %ps\n"
tl_shutdown_fmt:
    .asciz " shutdown:       %ps\n"
tl_periodic_fmt:
    .asciz " periodic:       %ps\n"
tl_oneshot_fmt:
    .asciz " oneshot:        %ps\n"
tl_oneshot_stopped_fmt:
    .asciz " oneshot stopped: %ps\n"
tl_resume_fmt:
    .asciz " resume:         %ps\n"
tl_event_handler_fmt:
    .asciz " event_handler:  %ps\n"
tl_newline_fmt:
    .asciz "\n"
tl_retries_fmt:
    .asciz " retries:        %lu\n"
tl_wakeup_device_fmt:
    .asciz "Wakeup Device: %s\n"
tl_timer_version_fmt:
    .asciz "Timer List Version: v0.11\n"
tl_clock_bases_fmt:
    .asciz "HRTIMER_MAX_CLOCK_BASES: %d\n"
tl_now_fmt:
    .asciz "now at %lld nsecs\n"
tl_cpu_fmt:
    .asciz "cpu: %d\n"
tl_clock_fmt:
    .asciz " clock %d:\n"
tl_base_fmt:
    .asciz "  .base:       %p\n"
tl_index_fmt:
    .asciz "  .index:      %d\n"
tl_resolution_fmt:
    .asciz "  .resolution: %u nsecs\n"
tl_active_timers_fmt:
    .asciz "active timers:\n"
tl_timer_fmt:
    .asciz " #%d: <%p>, %ps"
tl_queued_fmt:
    .asciz ", S:%02x"
tl_expires_fmt:
    .asciz " # expires at %lld-%lld nsecs [in %lld to %lld nsecs]\n"
tl_broadcast_mask_fmt:
    .asciz "tick_broadcast_mask: %*pb\n"
"#,
    options(att_syntax),
);

/// `SEQ_printf` after upstream constant propagation of `m == NULL`.
///
/// Rust's `VaList` is ABI-compatible with the x86-64 C `va_list` storage; the
/// generated kernel C ABI passes its address as `__va_list_tag *` to vprintk.
unsafe extern "C" fn seq_printf_null(fmt: *const c_char, mut args: ...) {
    unsafe {
        vprintk(fmt, core::ptr::addr_of_mut!(args) as *mut bindings::__va_list_tag);
    }
}

#[inline(always)]
unsafe fn fmt_ptr(sym: *const c_char) -> *const c_char {
    sym
}

/// `print_timer` with the object-preserving scalar snapshot of `tmp`.
///
/// The pristine compiler copies only the fields consumed from the temporary
/// hrtimer; all other copied fields are unobservable and are elided there too.
#[inline(always)]
unsafe fn print_timer(
    taddr: *const Hrtimer,
    function: usize,
    is_queued: bool,
    softexpires: i64,
    expires: i64,
    idx: c_int,
    now: i64,
) {
    unsafe {
        seq_printf_null(
            fmt_ptr(core::ptr::addr_of!(tl_timer_fmt)),
            idx,
            taddr,
            function,
        );
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_queued_fmt)), is_queued as c_int);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_newline_fmt)));
        seq_printf_null(
            fmt_ptr(core::ptr::addr_of!(tl_expires_fmt)),
            softexpires,
            expires,
            softexpires.wrapping_sub(now),
            expires.wrapping_sub(now),
        );
    }
}

/// `print_active_timers` — O(N²) unlock-and-print traversal.
#[inline(always)]
unsafe fn print_active_timers(base: *mut HrtimerClockBase, now: i64) {
    unsafe {
        let mut next = 0usize;
        loop {
            let lock = core::ptr::addr_of_mut!((*(*base).cpu_base).lock) as *mut c_void;
            let flags = _raw_spin_lock_irqsave(lock);
            let mut curr = (*base).active.rb_leftmost;
            let mut i = 0usize;
            while !curr.is_null() && i < next {
                curr = (*curr).node.next as *mut TimerqueueLinkedNode;
                i = i.wrapping_add(1);
            }

            if curr.is_null() {
                _raw_spin_unlock_irqrestore(lock, flags);
                break;
            }

            /* container_of(curr, struct hrtimer, node) has zero offset. */
            let timer = curr as *mut Hrtimer;
            let softexpires = (*timer)._softexpires;
            let expires = (*timer).node.expires;
            let is_queued = (*timer).is_queued;
            let function = (*timer).function;
            _raw_spin_unlock_irqrestore(lock, flags);

            print_timer(timer, function, is_queued, softexpires, expires, i as c_int, now);
            next = next.wrapping_add(1);
        }
    }
}

/// `print_base` — high-resolution-only offset print compiles out.
#[inline(always)]
unsafe fn print_base(base: *mut HrtimerClockBase, now: i64) {
    unsafe {
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_base_fmt)), base);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_index_fmt)), (*base).index);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_resolution_fmt)), HRTIMER_RES_LOW_RES);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_active_timers_fmt)));
        print_active_timers(base, now.wrapping_add((*base).offset));
    }
}

/// `print_cpu` — all high-resolution and tick-sched diagnostics compile out.
#[inline(always)]
unsafe fn print_cpu(cpu: c_int, now: i64) {
    unsafe {
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_cpu_fmt)), cpu);
        let idx = cpu as isize as usize;
        let offsets = core::ptr::addr_of!(bindings::__per_cpu_offset) as *const c_ulong;
        let off = core::ptr::read_volatile(offsets.add(idx));
        let cpu_base = (core::ptr::addr_of!(hrtimer_bases) as usize).wrapping_add(off as usize)
            as *mut HrtimerCpuBase;

        let mut i = 0u32;
        while i < HRTIMER_MAX_CLOCK_BASES {
            seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_clock_fmt)), i as c_int);
            let base = core::ptr::addr_of_mut!((*cpu_base).clock_base)
                .cast::<HrtimerClockBase>()
                .add(i as usize);
            print_base(base, now);
            i = i.wrapping_add(1);
        }
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_newline_fmt)));
    }
}

/// `print_tickdevice` — exact null-device and optional-callback behavior.
#[inline(never)]
unsafe fn print_tickdevice(td: *mut TickDevice, cpu: c_int) {
    unsafe {
        let dev = (*td).evtdev;

        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_tick_mode_fmt)), (*td).mode);
        if cpu < 0 {
            seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_broadcast_device_fmt)));
        } else {
            seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_per_cpu_device_fmt)), cpu);
        }

        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_clock_event_device_fmt)));
        if dev.is_null() {
            seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_null_line_fmt)));
            return;
        }

        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_name_fmt)), (*dev).name);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_max_delta_fmt)), (*dev).max_delta_ns);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_min_delta_fmt)), (*dev).min_delta_ns);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_mult_fmt)), (*dev).mult);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_shift_fmt)), (*dev).shift);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_mode_fmt)), (*dev).state_use_accessors);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_next_event_fmt)), (*dev).next_event);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_set_next_event_fmt)), (*dev).set_next_event);

        if (*dev).set_state_shutdown != 0 {
            seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_shutdown_fmt)), (*dev).set_state_shutdown);
        }
        if (*dev).set_state_periodic != 0 {
            seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_periodic_fmt)), (*dev).set_state_periodic);
        }
        if (*dev).set_state_oneshot != 0 {
            seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_oneshot_fmt)), (*dev).set_state_oneshot);
        }
        if (*dev).set_state_oneshot_stopped != 0 {
            seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_oneshot_stopped_fmt)), (*dev).set_state_oneshot_stopped);
        }
        if (*dev).tick_resume != 0 {
            seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_resume_fmt)), (*dev).tick_resume);
        }

        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_event_handler_fmt)), (*dev).event_handler);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_newline_fmt)));
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_retries_fmt)), (*dev).retries);

        if cpu >= 0 {
            let wd = tick_get_wakeup_device(cpu);
            let mut name = core::ptr::addr_of!(tl_null_str);
            if !wd.is_null() {
                name = (*wd).name;
            }
            seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_wakeup_device_fmt)), name);
        }
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_newline_fmt)));
    }
}

/// `timer_list_show_tickdevices_header` with the broadcast-clockevents branch enabled.
#[inline(always)]
unsafe fn timer_list_show_tickdevices_header() {
    unsafe {
        print_tickdevice(tick_get_broadcast_device(), -1);
        seq_printf_null(
            fmt_ptr(core::ptr::addr_of!(tl_broadcast_mask_fmt)),
            nr_cpu_ids as c_int,
            tick_get_broadcast_mask(),
        );
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_newline_fmt)));
    }
}

/// `timer_list_header` — first four lines of the timer-list report.
#[inline(always)]
unsafe fn timer_list_header(now: i64) {
    unsafe {
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_timer_version_fmt)));
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_clock_bases_fmt)), HRTIMER_MAX_CLOCK_BASES as c_int);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_now_fmt)), now);
        seq_printf_null(fmt_ptr(core::ptr::addr_of!(tl_newline_fmt)));
    }
}

/// Small-mask `for_each_online_cpu` body for NR_CPUS=2.
///
/// Returns the next online CPU at or after `start`, or `None` at `nr_cpu_ids`.
#[inline(always)]
unsafe fn next_online_cpu(start: c_int) -> Option<c_int> {
    unsafe {
        let online = core::ptr::read_volatile(core::ptr::addr_of!(__cpu_online_mask));
        let limit = core::cmp::min(nr_cpu_ids, NR_CPUS_SMALL_BITS) as c_int;
        let mut cpu = start;
        while cpu < limit {
            if cpu >= 0 && (online & (1u64 << (cpu as u32))) != 0 {
                return Some(cpu);
            }
            cpu = cpu.wrapping_add(1);
        }
        None
    }
}

/// `sysrq_timer_list_show` — print hrtimer bases, then clockevent devices.
///
/// # Safety
///
/// Uses the upstream console/sysrq printing context and lockless cpumask
/// snapshot semantics exactly as in C.
#[no_mangle]
pub unsafe extern "C" fn sysrq_timer_list_show() {
    unsafe {
        let now = ktime_get();
        timer_list_header(now);

        let mut cpu = next_online_cpu(0);
        while let Some(this_cpu) = cpu {
            print_cpu(this_cpu, now);
            cpu = next_online_cpu(this_cpu.wrapping_add(1));
        }

        timer_list_show_tickdevices_header();

        let mut cpu = next_online_cpu(0);
        while let Some(this_cpu) = cpu {
            print_tickdevice(tick_get_device(this_cpu), this_cpu);
            cpu = next_online_cpu(this_cpu.wrapping_add(1));
        }
    }
}