// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/time/clockevents.c`.
//!
//! Configuration: x86-64 SMP, NR_CPUS=2, `CONFIG_HOTPLUG_CPU=y`,
//! `CONFIG_SYSFS=n`, `CONFIG_GENERIC_CLOCKEVENTS_MIN_ADJUST=y`,
//! `CONFIG_GENERIC_CLOCKEVENTS_COUPLED=y`, and
//! `CONFIG_GENERIC_CLOCKEVENTS_COUPLED_INLINE=y`.  The coupled programming
//! path therefore writes MSR_IA32_TSC_DEADLINE inline with EX_TYPE_WRMSR
//! exception-table data; hweight uses the POPCNT alternative.  List heads,
//! locks, printk strings, GPL exports, and reverse `.discard.addressable`
//! entries are emitted explicitly because their object layout is ABI surface.

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(static_mut_refs)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

const ENOSYS: c_int = 38;
const EINVAL: c_int = 22;
const ETIME: c_int = 62;
const EBUSY: c_int = 16;
const EAGAIN: c_int = 11;
const ENODEV: c_int = 19;

const CLOCK_EVT_FEAT_ONESHOT: c_uint = 0x000002;
const CLOCK_EVT_FEAT_CLOCKSOURCE_COUPLED: c_uint = 0x000004;
const CLOCK_EVT_FEAT_DUMMY: c_uint = 0x000010;
const CLOCK_EVT_FEAT_HRTIMER: c_uint = 0x000080;

const CLOCK_EVT_STATE_DETACHED: c_int = 0;
const CLOCK_EVT_STATE_SHUTDOWN: c_int = 1;
const CLOCK_EVT_STATE_PERIODIC: c_int = 2;
const CLOCK_EVT_STATE_ONESHOT: c_int = 3;
const CLOCK_EVT_STATE_ONESHOT_STOPPED: c_int = 4;

const MODULE_STATE_GOING: c_int = 2;
const KTIME_MAX: i64 = i64::MAX;
const NSEC_PER_SEC: u32 = 1_000_000_000;
const MIN_DELTA_LIMIT: u64 = 4_000_000;
const UINT_MAX: c_ulong = 0xffff_ffff;
const LIST_POISON1: c_ulong = 0xdead000000000100;
const LIST_POISON2: c_ulong = 0xdead000000000122;
const LIST_OFFSET: usize = 0xc8;
const X86_FEATURE_POPCNT: u32 = 151;
const MSR_IA32_TSC_DEADLINE: u32 = 0x6e0;
const EX_TYPE_WRMSR: u32 = 8;

/// Exact field layout of `struct clock_event_device` in this configuration.
/// Function-pointer slots are stored as machine words so indirect calls have
/// the same unchecked-null behavior as the C object.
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

const _: () = assert!(core::mem::offset_of!(ClockEventDevice, set_next_event) == 0x08);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, set_next_ktime) == 0x10);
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
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, suspend) == 0x88);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, resume) == 0x90);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, min_delta_ticks) == 0x98);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, max_delta_ticks) == 0xa0);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, name) == 0xa8);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, cpumask) == 0xc0);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, list) == 0xc8);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, owner) == 0xd8);
const _: () = assert!(core::mem::size_of::<ClockEventDevice>() == 0x100);

/// Exact `struct tick_device` prefix used by this file: evtdev at zero.
#[repr(C)]
pub struct TickDevice {
    evtdev: *mut ClockEventDevice,
    mode: c_int,
}

const _: () = assert!(core::mem::size_of::<TickDevice>() == 16);

#[repr(C)]
struct CeUnbind {
    ce: *mut ClockEventDevice,
    res: c_int,
}

const _: () = assert!(core::mem::offset_of!(CeUnbind, res) == 8);
const _: () = assert!(core::mem::size_of::<CeUnbind>() == 16);

unsafe extern "C" {
    static mut clockevent_devices: bindings::list_head;
    static mut clockevents_released: bindings::list_head;
    static mut clockevents_mutex: bindings::mutex;
    static mut clockevents_lock: bindings::raw_spinlock_t;
    static mut tick_cpu_device: TickDevice;

    static ce_unknown_name: c_char;
    static ce_reprogramming_failure_fmt: c_char;
    static ce_increase_min_delta_fmt: c_char;

    fn clocks_calc_mult_shift(
        mult: *mut u32,
        shift: *mut u32,
        from: u32,
        to: u32,
        maxsec: u32,
    );
    fn ktime_expiry_to_cycles(id: c_uint, expires: i64, cycles: *mut u64) -> bool;
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn tick_broadcast_offline(cpu: c_uint);
    fn tick_broadcast_update_freq(dev: *mut ClockEventDevice, freq: u32) -> c_int;
    fn tick_check_new_device(dev: *mut ClockEventDevice);
    fn tick_check_replacement(
        curdev: *mut ClockEventDevice,
        newdev: *mut ClockEventDevice,
    ) -> bool;
    fn tick_install_replacement(dev: *mut ClockEventDevice);
    fn tick_is_broadcast_device(dev: *mut ClockEventDevice) -> c_int;
    fn tick_shutdown();
}

core::arch::global_asm!(
    r#"
    /* Object-verified order: released head at +0, devices head at +0x10. */
    .section .data, "aw"
    .balign 16
    .type clockevents_released, @object
clockevents_released:
    .quad clockevents_released
    .quad clockevents_released
    .size clockevents_released, 16
    .type clockevent_devices, @object
clockevent_devices:
    .quad clockevent_devices
    .quad clockevent_devices
    .size clockevent_devices, 16

    /* mutex owner/wait state at +0 (24 bytes), raw lock at +0x18. */
    .section .bss, "aw", @nobits
    .balign 16
    .type clockevents_mutex, @object
clockevents_mutex:
    .zero 24
    .size clockevents_mutex, 24
    .type clockevents_lock, @object
clockevents_lock:
    .zero 4
    .size clockevents_lock, 4

    .section .rodata.str1.1, "aMS", @progbits, 1
ce_unknown_name:
    .asciz "?"
ce_reprogramming_failure_fmt:
    .asciz "\0014CE: Reprogramming failure. Giving up\n"
ce_increase_min_delta_fmt:
    .asciz "\0014CE: %s increased min_delta_ns to %llu nsec\n"
"#,
    options(att_syntax)
);

/// x86-64 unsigned `do_div`: hardware division semantics, including the
/// upstream #DE trap for a zero divisor, with no Rust panic branch.
#[inline(always)]
unsafe fn do_div_u64(n: u64, base: u32) -> u64 {
    let quotient: u64;
    let remainder: u64;
    // SAFETY: the divisor is zero-extended exactly as the x86-64 do_div
    // composition; rdx starts at zero and rdx:rax is divided by base.
    unsafe {
        core::arch::asm!(
            "divq {base}",
            base = in(reg) base as u64,
            inout("rax") n => quotient,
            inout("rdx") 0u64 => remainder,
            options(nostack, att_syntax),
        );
    }
    let _ = remainder;
    quotient
}

#[inline(always)]
unsafe fn smp_processor_id() -> c_int {
    let out: u32;
    // SAFETY: exact read-only x86 per-cpu cpu_number composition.
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as c_int
}

/// `cpumask_of(cpu)` with NR_CPUS=2 and BITS_PER_LONG=64.
#[inline(always)]
unsafe fn cpumask_of(cpu: c_int) -> *const bindings::cpumask {
    let cpuu = cpu as u32;
    let rem = cpuu % 64;
    let word = cpuu / 64;
    let row = 1usize.wrapping_add(rem as usize).wrapping_sub(word as usize);
    let base = core::ptr::addr_of!(bindings::cpu_bit_bitmap) as usize;
    base.wrapping_add(row.wrapping_mul(8)) as *const bindings::cpumask
}

#[inline(always)]
unsafe fn cpumask_test_cpu(cpu: c_int, mask: *const bindings::cpumask) -> bool {
    let set: u8;
    // SAFETY: caller supplies a valid CPU/mask pair; this is the upstream
    // variable-bit x86 btq composition.
    unsafe {
        core::arch::asm!(
            "btq {cpu}, ({mask})",
            "setc {out}",
            cpu = in(reg) (cpu as u32) as u64,
            mask = in(reg) mask,
            out = out(reg_byte) set,
            options(att_syntax),
        );
    }
    set != 0
}

/// x86 `__arch_hweight64`, including the exact POPCNT alternative sections.
#[inline(always)]
unsafe fn arch_hweight64(w: u64) -> u64 {
    let res: u64;
    // SAFETY: exact upstream alternative_io composition. The old instruction
    // is a five-byte call to __sw_hweight64; the replacement is five-byte
    // popcntq %rdi,%rax, feature 151. Pin the ABI registers exactly as the
    // x86 header does ("D" input, "a" output).
    unsafe {
        core::arch::asm!(
            "# ALT: oldinstr\n\t",
            "771:\n\t",
            "call __sw_hweight64\n",
            "772:\n",
            "# ALT: padding\n\t",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90\n",
            "773:\n\t",
            ".pushsection .altinstructions, \"aM\", @progbits, 14\n\t",
            ".long 771b - .\n\t",
            ".long 774f - .\n\t",
            ".4byte 151\n\t",
            ".byte 773b-771b\n\t",
            ".byte 775f-774f\n\t",
            ".popsection\n\t",
            ".pushsection .altinstr_replacement, \"ax\"\n",
            "912:\n\t",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8\n\t",
            ".long 912b - ., 1\n\t",
            ".popsection\n",
            "# ALT: replacement\n",
            "774:\n\t",
            "popcntq %rdi, %rax\n",
            "775:\n\t",
            ".popsection",
            out("rax") res,
            in("rdi") w,
            options(nostack, att_syntax),
        );
    }
    res
}

/// `native_wrmsrq(MSR_IA32_TSC_DEADLINE, cycles)` with the exact
/// EX_TYPE_WRMSR exception-table entry used by x86 `__wrmsrq`.
#[inline(always)]
unsafe fn write_tsc_deadline_msr(cycles: u64) {
    // SAFETY: exact native_wrmsrq composition: ecx=MSR, eax=low32,
    // edx=high32, memory-affecting assembly, plus a 12-byte __ex_table entry
    // of type EX_TYPE_WRMSR (8) from the wrmsr to the next instruction.
    unsafe {
        core::arch::asm!(
            "1: wrmsr\n",
            "2:\n",
            ".pushsection __ex_table, \"aM\", @progbits, 12\n",
            ".balign 4\n",
            ".long (1b) - .\n",
            ".long (2b) - .\n",
            ".long 8\n",
            ".popsection",
            in("rcx") MSR_IA32_TSC_DEADLINE,
            in("rax") cycles as u32,
            in("rdx") (cycles >> 32) as u32,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn clockevent_state_detached(dev: *const ClockEventDevice) -> bool {
    unsafe { (*dev).state_use_accessors == CLOCK_EVT_STATE_DETACHED }
}

#[inline(always)]
unsafe fn clockevent_state_shutdown(dev: *const ClockEventDevice) -> bool {
    unsafe { (*dev).state_use_accessors == CLOCK_EVT_STATE_SHUTDOWN }
}

#[inline(always)]
unsafe fn clockevent_state_periodic(dev: *const ClockEventDevice) -> bool {
    unsafe { (*dev).state_use_accessors == CLOCK_EVT_STATE_PERIODIC }
}

#[inline(always)]
unsafe fn clockevent_state_oneshot(dev: *const ClockEventDevice) -> bool {
    unsafe { (*dev).state_use_accessors == CLOCK_EVT_STATE_ONESHOT }
}

type StateCallback = unsafe extern "C" fn(*mut ClockEventDevice) -> c_int;
type SetNextEventCallback = unsafe extern "C" fn(c_ulong, *mut ClockEventDevice) -> c_int;
type SetNextKtimeCallback = unsafe extern "C" fn(i64, *mut ClockEventDevice) -> c_int;
type DeviceCallback = unsafe extern "C" fn(*mut ClockEventDevice);

#[inline(always)]
unsafe fn call_state_callback(bits: usize, dev: *mut ClockEventDevice) -> c_int {
    unsafe { core::mem::transmute::<usize, StateCallback>(bits)(dev) }
}

#[inline(always)]
unsafe fn call_set_next_event(
    dev: *mut ClockEventDevice,
    evt: c_ulong,
) -> c_int {
    unsafe {
        core::mem::transmute::<usize, SetNextEventCallback>((*dev).set_next_event)(evt, dev)
    }
}

#[inline(always)]
unsafe fn call_set_next_ktime(
    dev: *mut ClockEventDevice,
    expires: i64,
) -> c_int {
    unsafe {
        core::mem::transmute::<usize, SetNextKtimeCallback>((*dev).set_next_ktime)(expires, dev)
    }
}

#[inline(always)]
unsafe fn call_device_callback(bits: usize, dev: *mut ClockEventDevice) {
    unsafe { core::mem::transmute::<usize, DeviceCallback>(bits)(dev) }
}

#[inline(always)]
unsafe fn list_entry_clock_event(pos: *mut bindings::list_head) -> *mut ClockEventDevice {
    unsafe { (pos as *mut u8).sub(LIST_OFFSET) as *mut ClockEventDevice }
}

#[inline(always)]
unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) == head as *mut bindings::list_head }
}

/// `__list_del_entry` under CONFIG_DEBUG_LIST: the validator gates only the
/// unlink, exactly as upstream.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __list_del_entry(entry: *mut bindings::list_head) {
    unsafe {
        if !__list_del_entry_valid_or_report(entry) {
            return;
        }
        let next = (*entry).next;
        let prev = (*entry).prev;
        (*next).prev = prev;
        (*prev).next = next;
    }
}

#[inline(always)]
unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe {
        let next = (*head).next;
        if !__list_add_valid_or_report(new, head, next) {
            return;
        }
        (*next).prev = new;
        (*new).next = next;
        (*new).prev = head;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).next), new);
    }
}

#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn list_move(list: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe {
        __list_del_entry(list);
        list_add(list, head);
    }
}

#[inline(always)]
unsafe fn list_del_init(entry: *mut bindings::list_head) {
    unsafe {
        __list_del_entry(entry);
        (*entry).next = entry;
        (*entry).prev = entry;
    }
}

#[inline(always)]
unsafe fn list_del_poison(entry: *mut bindings::list_head) {
    unsafe {
        __list_del_entry(entry);
        (*entry).next = LIST_POISON1 as *mut bindings::list_head;
        (*entry).prev = LIST_POISON2 as *mut bindings::list_head;
    }
}

/// `cev_delta2ns` — exact scaled arithmetic and lower clamp.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cev_delta2ns(
    latch: c_ulong,
    evt: *mut ClockEventDevice,
    ismax: bool,
) -> u64 {
    unsafe {
        let shift = (*evt).shift;
        let mut clc = (latch as u64).wrapping_shl(shift);

        if (*evt).mult == 0 {
            (*evt).mult = 1;
        }
        let mult = (*evt).mult as u64;
        let rnd = mult.wrapping_sub(1);

        if clc.wrapping_shr(shift) != latch as u64 {
            clc = u64::MAX;
        }

        if u64::MAX.wrapping_sub(clc) > rnd
            && (!ismax || mult <= 1u64.wrapping_shl(shift))
        {
            clc = clc.wrapping_add(rnd);
        }

        clc = do_div_u64(clc, (*evt).mult);
        if clc > 1000 { clc } else { 1000 }
    }
}

/// `clockevent_delta2ns` — exported non-maximum conversion helper.
///
/// # Safety
///
/// `evt` must be a valid clock-event device with initialized mult/shift
/// conversion state, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn clockevent_delta2ns(
    latch: c_ulong,
    evt: *mut ClockEventDevice,
) -> u64 {
    unsafe { cev_delta2ns(latch, evt, false) }
}

/// `__clockevents_switch_state` — exact state callback selection.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __clockevents_switch_state(dev: *mut ClockEventDevice, state: c_int) -> c_int {
    unsafe {
        if (*dev).features & CLOCK_EVT_FEAT_DUMMY != 0 {
            return 0;
        }

        (*dev).next_event_forced = 0;

        match state {
            CLOCK_EVT_STATE_DETACHED | CLOCK_EVT_STATE_SHUTDOWN => {
                if (*dev).set_state_shutdown != 0 {
                    call_state_callback((*dev).set_state_shutdown, dev)
                } else {
                    0
                }
            }
            CLOCK_EVT_STATE_PERIODIC => {
                if (*dev).features & 0x1 == 0 {
                    return -ENOSYS;
                }
                if (*dev).set_state_periodic != 0 {
                    call_state_callback((*dev).set_state_periodic, dev)
                } else {
                    0
                }
            }
            CLOCK_EVT_STATE_ONESHOT => {
                if (*dev).features & CLOCK_EVT_FEAT_ONESHOT == 0 {
                    return -ENOSYS;
                }
                if (*dev).set_state_oneshot != 0 {
                    call_state_callback((*dev).set_state_oneshot, dev)
                } else {
                    0
                }
            }
            CLOCK_EVT_STATE_ONESHOT_STOPPED => {
                if !clockevent_state_oneshot(dev) {
                    return -EINVAL;
                }
                if (*dev).set_state_oneshot_stopped != 0 {
                    call_state_callback((*dev).set_state_oneshot_stopped, dev)
                } else {
                    -ENOSYS
                }
            }
            _ => -ENOSYS,
        }
    }
}

/// `clockevents_switch_state` — set device state if a transition succeeds.
///
/// # Safety
///
/// Must be called with interrupts disabled and a valid device, exactly as
/// upstream.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn clockevents_switch_state(
    dev: *mut ClockEventDevice,
    state: c_int,
) {
    unsafe {
        if (*dev).state_use_accessors == state {
            return;
        }
        if __clockevents_switch_state(dev, state) != 0 {
            return;
        }
        (*dev).state_use_accessors = state;
        if state == CLOCK_EVT_STATE_ONESHOT && (*dev).mult == 0 {
            (*dev).mult = 1;
        }
    }
}

/// `clockevents_shutdown` — shutdown and clear the next-event state.
///
/// # Safety
///
/// `dev` must be a valid clock-event device in the upstream locking context.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn clockevents_shutdown(dev: *mut ClockEventDevice) {
    unsafe {
        clockevents_switch_state(dev, CLOCK_EVT_STATE_SHUTDOWN);
        (*dev).next_event = KTIME_MAX;
        (*dev).next_event_forced = 0;
    }
}

/// `clockevents_tick_resume` — invoke the device resume callback if present.
///
/// # Safety
///
/// `dev` must be a valid clock-event device in the upstream resume context.
#[no_mangle]
pub unsafe extern "C" fn clockevents_tick_resume(dev: *mut ClockEventDevice) -> c_int {
    unsafe {
        if (*dev).tick_resume != 0 {
            call_state_callback((*dev).tick_resume, dev)
        } else {
            0
        }
    }
}

/// `clockevents_increase_min_delta` — exact retry-limit escalation policy.
#[inline(always)]
unsafe fn clockevents_increase_min_delta(dev: *mut ClockEventDevice) -> c_int {
    unsafe {
        if (*dev).min_delta_ns >= MIN_DELTA_LIMIT {
            bindings::_printk_deferred(core::ptr::addr_of!(ce_reprogramming_failure_fmt));
            (*dev).next_event = KTIME_MAX;
            return -ETIME;
        }

        if (*dev).min_delta_ns < 5000 {
            (*dev).min_delta_ns = 5000;
        } else {
            (*dev).min_delta_ns = (*dev)
                .min_delta_ns
                .wrapping_add((*dev).min_delta_ns >> 1);
        }

        if (*dev).min_delta_ns > MIN_DELTA_LIMIT {
            (*dev).min_delta_ns = MIN_DELTA_LIMIT;
        }

        let mut name = (*dev).name;
        if name.is_null() {
            name = core::ptr::addr_of!(ce_unknown_name);
        }
        bindings::_printk_deferred(
            core::ptr::addr_of!(ce_increase_min_delta_fmt),
            name,
            (*dev).min_delta_ns,
        );
        0
    }
}

/// `clockevents_program_min_delta` — exact three-attempt escalation loop.
#[inline(always)]
unsafe fn clockevents_program_min_delta(dev: *mut ClockEventDevice) -> c_int {
    unsafe {
        let mut i: c_int = 0;
        loop {
            let delta = (*dev).min_delta_ns as i64;
            (*dev).next_event = bindings::ktime_get().wrapping_add(delta);

            if clockevent_state_shutdown(dev) {
                return 0;
            }

            (*dev).retries = (*dev).retries.wrapping_add(1);
            let clc = (delta as u64)
                .wrapping_mul((*dev).mult as u64)
                .wrapping_shr((*dev).shift);
            if call_set_next_event(dev, clc as c_ulong) == 0 {
                return 0;
            }

            i = i.wrapping_add(1);
            if i > 2 {
                if clockevents_increase_min_delta(dev) != 0 {
                    return -ETIME;
                }
                i = 0;
            }
        }
    }
}

/// CONFIG_GENERIC_CLOCKEVENTS_COUPLED_INLINE fast path.
#[inline(always)]
unsafe fn clockevent_set_next_coupled(
    dev: *mut ClockEventDevice,
    expires: i64,
) -> bool {
    unsafe {
        if (*dev).features & CLOCK_EVT_FEAT_CLOCKSOURCE_COUPLED == 0 {
            return false;
        }

        let mut cycles: u64 = 0;
        if !ktime_expiry_to_cycles((*dev).cs_id, expires, core::ptr::addr_of_mut!(cycles)) {
            return false;
        }

        write_tsc_deadline_msr(cycles);
        true
    }
}

/// `clockevents_program_event` — exact reprogramming state machine.
///
/// # Safety
///
/// `dev` must be a valid oneshot-capable clock-event device in the upstream
/// interrupt-disabled programming context.
#[no_mangle]
pub unsafe extern "C" fn clockevents_program_event(
    dev: *mut ClockEventDevice,
    expires: i64,
    force: bool,
) -> c_int {
    unsafe {
        if expires < 0 {
            return -ETIME;
        }

        (*dev).next_event = expires;

        if clockevent_state_shutdown(dev) {
            return 0;
        }

        if (*dev).features & CLOCK_EVT_FEAT_HRTIMER != 0 {
            return call_set_next_ktime(dev, expires);
        }

        if clockevent_set_next_coupled(dev, expires) {
            return 0;
        }

        let mut delta = expires.wrapping_sub(bindings::ktime_get());

        if delta <= 0 && !force {
            return -ETIME;
        }

        if delta > (*dev).min_delta_ns as i64 {
            let max = (*dev).max_delta_ns as i64;
            if delta > max {
                delta = max;
            }
            let cycles = (delta as u64)
                .wrapping_mul((*dev).mult as u64)
                .wrapping_shr((*dev).shift);
            if call_set_next_event(dev, cycles as c_ulong) == 0 {
                (*dev).next_event_forced = 0;
                return 0;
            }
        }

        if (*dev).next_event_forced != 0 {
            return 0;
        }

        if call_set_next_event(dev, (*dev).min_delta_ticks) != 0
            && (!force || clockevents_program_min_delta(dev) != 0)
        {
            return -ETIME;
        }
        (*dev).next_event_forced = 1;
        0
    }
}

/// Move every released device back to the active list and offer it to the
/// tick core, exactly as `clockevents_notify_released`.
#[inline(always)]
unsafe fn clockevents_notify_released() {
    unsafe {
        let released = core::ptr::addr_of!(clockevents_released) as *mut bindings::list_head;
        let devices = core::ptr::addr_of!(clockevent_devices) as *mut bindings::list_head;
        while !list_empty(released) {
            let pos = core::ptr::read_volatile(core::ptr::addr_of!((*released).next));
            let dev = list_entry_clock_event(pos);
            list_move(core::ptr::addr_of_mut!((*dev).list), devices);
            tick_check_new_device(dev);
        }
    }
}

#[inline(always)]
unsafe fn try_module_get_no_unload(owner: *mut c_void) -> bool {
    owner.is_null() || unsafe { *(owner.cast::<c_int>()) } != MODULE_STATE_GOING
}

/// `clockevents_replace` — select the last suitable detached replacement.
#[inline(always)]
unsafe fn clockevents_replace(ced: *mut ClockEventDevice) -> c_int {
    unsafe {
        let mut newdev: *mut ClockEventDevice = core::ptr::null_mut();
        let head = core::ptr::addr_of!(clockevent_devices) as *mut bindings::list_head;
        let mut pos = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));

        while pos != head {
            let dev = list_entry_clock_event(pos);
            pos = core::ptr::read_volatile(core::ptr::addr_of!((*pos).next));

            if dev == ced || !clockevent_state_detached(dev) {
                continue;
            }
            if !tick_check_replacement(newdev, dev) {
                continue;
            }
            if !try_module_get_no_unload((*dev).owner) {
                continue;
            }
            /* module_put() is compiled out with CONFIG_MODULE_UNLOAD=n. */
            newdev = dev;
        }

        if !newdev.is_null() {
            tick_install_replacement(newdev);
            list_del_init(core::ptr::addr_of_mut!((*ced).list));
        }
        if newdev.is_null() { -EBUSY } else { 0 }
    }
}

#[inline(always)]
unsafe fn per_cpu_tick_evtdev(cpu: c_int) -> *mut ClockEventDevice {
    unsafe {
        let idx = cpu as isize as usize;
        let offsets = core::ptr::addr_of!(bindings::__per_cpu_offset) as *const c_ulong;
        let off = core::ptr::read_volatile(offsets.add(idx));
        let td = (core::ptr::addr_of!(tick_cpu_device) as usize).wrapping_add(off) as *mut TickDevice;
        (*td).evtdev
    }
}

/// `__clockevents_try_unbind` — exact detached/fast-track test.
#[inline(always)]
unsafe fn clockevents_try_unbind(ced: *mut ClockEventDevice, cpu: c_int) -> c_int {
    unsafe {
        if clockevent_state_detached(ced) {
            list_del_init(core::ptr::addr_of_mut!((*ced).list));
            return 0;
        }
        if ced == per_cpu_tick_evtdev(cpu) { -EAGAIN } else { -EBUSY }
    }
}

/// SMP callback `__clockevents_unbind`.
unsafe extern "C" fn clockevents_unbind_smp(arg: *mut c_void) {
    unsafe {
        let cu = arg as *mut CeUnbind;
        bindings::_raw_spin_lock(core::ptr::addr_of!(clockevents_lock).cast_mut());
        let mut res = clockevents_try_unbind((*cu).ce, smp_processor_id());
        if res == -EAGAIN {
            res = clockevents_replace((*cu).ce);
        }
        (*cu).res = res;
        bindings::_raw_spin_unlock(core::ptr::addr_of!(clockevents_lock).cast_mut());
    }
}

/// `clockevents_unbind` — issue the single-CPU unbind call.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __clockevents_unbind(ced: *mut ClockEventDevice, cpu: c_int) -> c_int {
    unsafe {
        let mut cu = CeUnbind {
            ce: ced,
            res: -ENODEV,
        };
        bindings::smp_call_function_single(
            cpu,
            Some(clockevents_unbind_smp),
            core::ptr::addr_of_mut!(cu).cast::<c_void>(),
            true,
        );
        cu.res
    }
}

/// `clockevents_unbind_device` — mutex-serialized public unbind operation.
///
/// # Safety
///
/// `ced` must be a registered clock-event device; `cpu` must be valid as in
/// the upstream SMP call contract.
#[no_mangle]
pub unsafe extern "C" fn clockevents_unbind_device(
    ced: *mut ClockEventDevice,
    cpu: c_int,
) -> c_int {
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of!(clockevents_mutex).cast_mut());
        let ret = __clockevents_unbind(ced, cpu);
        bindings::mutex_unlock(core::ptr::addr_of!(clockevents_mutex).cast_mut());
        ret
    }
}

/// `clockevents_register_device` — initialize, link, and offer a device.
///
/// # Safety
///
/// `dev` must point to a valid clock-event device whose list/cpumask fields
/// obey the upstream registration contract.
#[no_mangle]
pub unsafe extern "C" fn clockevents_register_device(dev: *mut ClockEventDevice) {
    unsafe {
        (*dev).state_use_accessors = CLOCK_EVT_STATE_DETACHED;

        if (*dev).cpumask.is_null() {
            (*dev).cpumask = cpumask_of(smp_processor_id());
        }

        if (*dev).cpumask == core::ptr::addr_of!(bindings::cpu_all_bits) as *const bindings::cpumask {
            (*dev).cpumask = core::ptr::addr_of!(bindings::__cpu_possible_mask);
        }

        let lock = core::ptr::addr_of!(clockevents_lock).cast_mut();
        let flags = bindings::_raw_spin_lock_irqsave(lock);

        let devices = core::ptr::addr_of!(clockevent_devices) as *mut bindings::list_head;
        list_add(core::ptr::addr_of_mut!((*dev).list), devices);
        tick_check_new_device(dev);
        clockevents_notify_released();

        bindings::_raw_spin_unlock_irqrestore(lock, flags);
    }
}

/// `clockevents_config` — exact mult/shift and min/max ns recomputation.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn clockevents_config(dev: *mut ClockEventDevice, freq: u32) {
    unsafe {
        if (*dev).features & CLOCK_EVT_FEAT_ONESHOT == 0 {
            return;
        }

        let mut sec = do_div_u64((*dev).max_delta_ticks as u64, freq);
        if sec == 0 {
            sec = 1;
        } else if sec > 600 && (*dev).max_delta_ticks > UINT_MAX {
            sec = 600;
        }

        clocks_calc_mult_shift(
            core::ptr::addr_of_mut!((*dev).mult),
            core::ptr::addr_of_mut!((*dev).shift),
            NSEC_PER_SEC,
            freq,
            sec as u32,
        );
        (*dev).min_delta_ns = cev_delta2ns((*dev).min_delta_ticks, dev, false);
        (*dev).max_delta_ns = cev_delta2ns((*dev).max_delta_ticks, dev, true);
    }
}

/// `clockevents_config_and_register` — store tick limits, configure, register.
///
/// # Safety
///
/// `dev` must satisfy the upstream registration contract; tick ranges must
/// match the device frequency/mode capabilities.
#[no_mangle]
pub unsafe extern "C" fn clockevents_config_and_register(
    dev: *mut ClockEventDevice,
    freq: u32,
    min_delta: c_ulong,
    max_delta: c_ulong,
) {
    unsafe {
        (*dev).min_delta_ticks = min_delta;
        (*dev).max_delta_ticks = max_delta;
        clockevents_config(dev, freq);
        clockevents_register_device(dev);
    }
}

/// `__clockevents_update_freq` — unserialized frequency update worker.
///
/// # Safety
///
/// Must be called in the upstream IRQ-disabled serialization context.
#[no_mangle]
pub unsafe extern "C" fn __clockevents_update_freq(
    dev: *mut ClockEventDevice,
    freq: u32,
) -> c_int {
    unsafe {
        clockevents_config(dev, freq);

        if clockevent_state_oneshot(dev) {
            return clockevents_program_event(dev, (*dev).next_event, false);
        }
        if clockevent_state_periodic(dev) {
            return __clockevents_switch_state(dev, CLOCK_EVT_STATE_PERIODIC);
        }
        0
    }
}

/// x86 native `local_irq_save()` — pushf/pop flags then cli, inlined.
#[inline(always)]
unsafe fn local_irq_save() -> c_ulong {
    let flags: c_ulong;
    // SAFETY: exact x86 native irq-save composition; full compiler barrier.
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {}",
            "cli",
            out(reg) flags,
        );
    }
    flags
}

/// x86 native `local_irq_restore()` — sti iff IF (bit 9) was set.
#[inline(always)]
unsafe fn local_irq_restore(flags: c_ulong) {
    if flags & 0x200 != 0 {
        // SAFETY: exact x86 native irq-restore composition.
        unsafe { core::arch::asm!("sti") };
    }
}

/// `clockevents_update_freq` — IRQ-serialized broadcast/local update.
///
/// # Safety
///
/// Must be called on the CPU for which the device delivers events, or under
/// the broadcast-core serialization described upstream.
#[no_mangle]
pub unsafe extern "C" fn clockevents_update_freq(
    dev: *mut ClockEventDevice,
    freq: u32,
) -> c_int {
    unsafe {
        let flags = local_irq_save();
        let mut ret = tick_broadcast_update_freq(dev, freq);
        if ret == -ENODEV {
            ret = __clockevents_update_freq(dev, freq);
        }
        local_irq_restore(flags);
        ret
    }
}

/// `clockevents_handle_noop` — intentionally empty event handler.
///
/// # Safety
///
/// Any valid device pointer is accepted and ignored exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn clockevents_handle_noop(_dev: *mut ClockEventDevice) {}

/// `__clockevents_exchange_device` — queue old device and shutdown new one.
///
/// # Safety
///
/// Called with `clockevents_lock` held and interrupts disabled exactly as
/// upstream; either pointer may be null.
#[no_mangle]
pub unsafe extern "C" fn __clockevents_exchange_device(
    old: *mut ClockEventDevice,
    new: *mut ClockEventDevice,
) {
    unsafe {
        if !old.is_null() {
            clockevents_switch_state(old, CLOCK_EVT_STATE_DETACHED);
            let released = core::ptr::addr_of!(clockevents_released) as *mut bindings::list_head;
            list_move(core::ptr::addr_of_mut!((*old).list), released);
        }
        if !new.is_null() {
            clockevents_shutdown(new);
        }
    }
}

/// `clockevents_exchange_device` — public exchange wrapper.
///
/// # Safety
///
/// Same upstream locking contract as `__clockevents_exchange_device`.
#[no_mangle]
pub unsafe extern "C" fn clockevents_exchange_device(
    old: *mut ClockEventDevice,
    new: *mut ClockEventDevice,
) {
    unsafe {
        __clockevents_exchange_device(old, new);
        /* module_put() is empty with CONFIG_MODULE_UNLOAD=n. */
    }
}

/// `clockevents_suspend` — reverse-list suspend callback walk.
///
/// # Safety
///
/// Called under the upstream suspend serialization.
#[no_mangle]
pub unsafe extern "C" fn clockevents_suspend() {
    unsafe {
        let head = core::ptr::addr_of!(clockevent_devices) as *mut bindings::list_head;
        let mut pos = core::ptr::read_volatile(core::ptr::addr_of!((*head).prev));
        while pos != head {
            let dev = list_entry_clock_event(pos);
            if (*dev).suspend != 0 && !clockevent_state_detached(dev) {
                call_device_callback((*dev).suspend, dev);
            }
            pos = core::ptr::read_volatile(core::ptr::addr_of!((*pos).prev));
        }
    }
}

/// `clockevents_resume` — forward-list resume callback walk.
///
/// # Safety
///
/// Called under the upstream resume serialization.
#[no_mangle]
pub unsafe extern "C" fn clockevents_resume() {
    unsafe {
        let head = core::ptr::addr_of!(clockevent_devices) as *mut bindings::list_head;
        let mut pos = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        while pos != head {
            let dev = list_entry_clock_event(pos);
            if (*dev).resume != 0 && !clockevent_state_detached(dev) {
                call_device_callback((*dev).resume, dev);
            }
            pos = core::ptr::read_volatile(core::ptr::addr_of!((*pos).next));
        }
    }
}

/// `tick_offline_cpu` — shutdown and remove devices unique to a dying CPU.
///
/// # Safety
///
/// Called by the dying CPU during teardown with upstream hotplug serialization.
#[no_mangle]
pub unsafe extern "C" fn tick_offline_cpu(cpu: c_uint) {
    unsafe {
        let lock = core::ptr::addr_of!(clockevents_lock).cast_mut();
        bindings::_raw_spin_lock(lock);

        tick_broadcast_offline(cpu);
        tick_shutdown();

        let released = core::ptr::addr_of!(clockevents_released) as *mut bindings::list_head;
        let mut pos = core::ptr::read_volatile(core::ptr::addr_of!((*released).next));
        while pos != released {
            let next = core::ptr::read_volatile(core::ptr::addr_of!((*pos).next));
            list_del_poison(pos);
            pos = next;
        }

        let devices = core::ptr::addr_of!(clockevent_devices) as *mut bindings::list_head;
        let mut pos = core::ptr::read_volatile(core::ptr::addr_of!((*devices).next));
        while pos != devices {
            let next = core::ptr::read_volatile(core::ptr::addr_of!((*pos).next));
            let dev = list_entry_clock_event(pos);
            if cpumask_test_cpu(cpu as c_int, (*dev).cpumask)
                && arch_hweight64(((*(*dev).cpumask).bits[0] & 0x3) as u64) == 1
                && tick_is_broadcast_device(dev) == 0
            {
                list_del_poison(pos);
            }
            pos = next;
        }

        bindings::_raw_spin_unlock(lock);
    }
}

/* GPL export entries in pristine order followed by reverse UNIQUE_ID
 * addressable entries. */
core::arch::global_asm!(
    r#"
    .section ".export_symbol", "a"
__export_symbol_clockevent_delta2ns:
    .asciz "GPL"
    .ascii "\0"
    .balign 8
    .quad clockevent_delta2ns
__export_symbol_clockevents_unbind_device:
    .asciz "GPL"
    .ascii "\0"
    .balign 8
    .quad clockevents_unbind_device
__export_symbol_clockevents_register_device:
    .asciz "GPL"
    .ascii "\0"
    .balign 8
    .quad clockevents_register_device
__export_symbol_clockevents_config_and_register:
    .asciz "GPL"
    .ascii "\0"
    .balign 8
    .quad clockevents_config_and_register
    .previous

    .section ".discard.addressable", "aw"
    .balign 8
__UNIQUE_ID_addressable_clockevents_config_and_register_241:
    .quad clockevents_config_and_register
__UNIQUE_ID_addressable_clockevents_register_device_240:
    .quad clockevents_register_device
__UNIQUE_ID_addressable_clockevents_unbind_device_239:
    .quad clockevents_unbind_device
__UNIQUE_ID_addressable_clockevent_delta2ns_235:
    .quad clockevent_delta2ns
    .previous
"#
);
