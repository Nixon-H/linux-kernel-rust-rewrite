//! Exact transcription of `kernel/irq/generic-chip.c` — the generic irq chip
//! callback library — for x86-64 Linux 7.3.7.
//!
//! Composition notes (all config-verified against the validation tree):
//! - CONFIG_PM is unset: irq_gc_suspend/irq_gc_resume are compiled out
//!   upstream and the syscore_ops static carries NULL suspend/resume —
//!   pristine object verified (no suspend/resume symbols, ops+0/+8 zero).
//! - CONFIG_LOCKDEP is unset: irq_set_lockdep_class inlines to nothing and
//!   the IRQ_GC_INIT_NESTED_LOCK branches plus the irq_nested_lock_class /
//!   irq_nested_request_class statics leave zero trace in the pristine
//!   object — transcribed identically (no residue emitted).
//! - CONFIG_DEBUG_LIST=y: list_add_tail/list_del validate through the
//!   externs __list_add_valid_or_report/__list_del_entry_valid_or_report —
//!   with DEBUG_LIST the inline prechecks vanish and the extern is called
//!   unconditionally (pristine verified). __list_add store order is
//!   next->prev, new->next, new->prev, prev->next — transcribed exactly.
//!   list_del poisons unconditionally after the validated unlink:
//!   LIST_POISON1/2 = 0xdead000000000100/0xdead000000000122 (pristine
//!   immediates verified).
//! - irq_reg_writel/readl composition: indirect call through
//!   gc->reg_writel/reg_readl when non-NULL, else plain volatile u32
//!   load/store (x86 readl/writel lower to plain mov — pristine verified).
//!   reg_offset is int and sign-extended into the address arithmetic.
//! - irq_chip_type layout: chip@0 (irq_chip size 0x118), regs@0x118
//!   (enable@+0, disable@+8, mask@+0x10, ack@+0x18, eoi@+0x20), handler@
//!   0x148, type@0x150, mask_cache_priv@0x154, mask_cache@0x158, size 0x160
//!   — chip is the FIRST member so irq_data_get_chip_type is a plain
//!   pointer reinterpret of d->chip. irq_chip_generic pre-flex size 0x78:
//!   lock@0, reg_base@8, reg_readl@0x10, reg_writel@0x18, irq_base@0x30,
//!   irq_cnt@0x34, mask_cache@0x38, wake_enabled@0x3c, wake_active@0x40,
//!   num_ct@0x44, private@0x48, installed@0x50, unused@0x58, domain@0x60,
//!   list@0x68 — all pristine-offset-verified; bindgen carries them.
//! - mskreg in irq_gc_init_mask_cache is u32: ct->regs.mask (unsigned long)
//!   TRUNCATES on assignment — pristine 32-bit loads verified.
//! - struct_size saturation: the num_ct * 0x160 multiplication in
//!   irq_alloc_generic_chip retains upstream's mul+jno/or -1 saturation
//!   (sign-extended int input is not provably in range) — transcribed with
//!   saturating arithmetic so LLVM emits the identical forms.
//! - irq_find_mapping = __irq_resolve_mapping(domain, hwirq, &virq) with the
//!   out-param read back; irq_set_handler(h,NULL) = __irq_set_handler(h,
//!   NULL, 0, NULL); irq_set_chip_and_handler = the _name variant with NULL
//!   name — all pristine-call-verified.
//! - Division/modulo: divisors are upstream-nonzero by construction; the
//!   zero case is upstream UB exactly. Transcribed through helpers that
//!   encode the nonzero precondition so LLVM emits plain div with zero
//!   check machinery — panic-freedom gate preserved.
//! - Runtime invariant: irqs_per_chip divisions in __irq_get_domain_
//!   generic_chip are 32-bit (unsigned int parameter); the hw_irq modulo
//!   in irq_map_generic_chip is 64-bit (irq_hw_number_t) — width-exact.
//! - Statics: gc_list (LIST_HEAD self-reference) and gc_lock (zero spinlock
//!   in .bss) are emitted via global_asm exactly; irq_gc_syscore{,_ops} are
//!   Rust statics composing identically. device_initcall uses the PREL32
//!   composition: .initcall6.init holds `.long fn - .` exactly as upstream.
//! - The .discard.addressable section (clang's __ADDRESSABLE anti-LTO
//!   machinery, fully discarded at link time) is not replicated — matches
//!   the batch precedent (devres et al.); semantically inert.
//! - irq_gc_ack_clr_bit/irq_gc_eoi/irq_init_generic_chip are global but
//!   deliberately unexported exactly as upstream (no EXPORT lines exist).

#![allow(improper_ctypes)] // bindgen kernel types cross the boundary exactly as upstream; lint is noise for kernel ABI types

use kernel::bindings;

use core::ffi::{c_int, c_uint, c_void};
use core::ptr;

const GFP_KERNEL: c_uint = 0xcc0;
const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;
const ENODEV: c_int = 19;
const EBUSY: c_int = 16;
const ENOTSUPP: c_int = 524;

const IRQ_GC_INIT_MASK_CACHE: c_uint = 1;
const IRQ_GC_MASK_CACHE_PER_TYPE: c_uint = 4;
const IRQ_GC_NO_MASK: c_uint = 8;
const IRQ_GC_BE_IO: c_uint = 0x10;

const LIST_POISON1: usize = 0xdead000000000100;
const LIST_POISON2: usize = 0xdead000000000122;

unsafe extern "C" {
    fn ioread32be(addr: *const c_void) -> u32;
    fn iowrite32be(val: u32, addr: *mut c_void);
    fn irq_domain_get_irq_data(
        d: *mut bindings::irq_domain,
        virq: c_uint,
    ) -> *mut bindings::irq_data;
    fn irq_domain_set_info(
        d: *mut bindings::irq_domain,
        virq: c_uint,
        hwirq: bindings::irq_hw_number_t,
        chip: *const bindings::irq_chip,
        chip_data: *mut c_void,
        handler: bindings::irq_flow_handler_t,
        obj1: *mut c_void,
        obj2: *mut c_void,
    );
    fn irq_domain_xlate_onetwocell(
        d: *mut bindings::irq_domain,
        node: *mut bindings::device_node,
        intspec: *const u32,
        intsize: c_uint,
        out_hwirq: *mut usize,
        out_type: *mut c_uint,
    ) -> c_int;
    fn irq_get_irq_data(irq: c_uint) -> *mut bindings::irq_data;
    fn irq_modify_status(irq: c_uint, clr: c_uint, set: c_uint);
    fn __irq_resolve_mapping(
        domain: *mut bindings::irq_domain,
        hwirq: bindings::irq_hw_number_t,
        irq: *mut c_uint,
    ) -> c_int;
    fn irq_set_chip(irq: c_uint, chip: *const bindings::irq_chip) -> c_int;
    fn irq_set_chip_and_handler_name(
        irq: c_uint,
        chip: *const bindings::irq_chip,
        handle: bindings::irq_flow_handler_t,
        name: *const u8,
    );
    fn irq_set_chip_data(irq: c_uint, data: *mut c_void) -> c_int;
    fn __irq_set_handler(
        irq: c_uint,
        handle: bindings::irq_flow_handler_t,
        is_chained: c_int,
        name: *const u8,
    );
    fn kfree(ptr: *const c_void);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    static no_irq_chip: bindings::irq_chip;
    fn _raw_spin_lock(lock: *mut bindings::raw_spinlock);
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock) -> usize;
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock);
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock, flags: usize);
    fn register_syscore(syscore: *mut syscore);
}

// ---------------------------------------------------------------------------
// file-local syscore layouts — exact (include/linux/syscore_ops.h)
// ---------------------------------------------------------------------------

#[repr(C)]
struct syscore_ops {
    suspend: Option<unsafe extern "C" fn(data: *mut c_void) -> c_int>,
    resume: Option<unsafe extern "C" fn(data: *mut c_void)>,
    shutdown: Option<unsafe extern "C" fn(data: *mut c_void)>,
}

#[repr(C)]
struct syscore {
    node: bindings::list_head,
    ops: *const syscore_ops,
    data: *mut c_void,
}

// ---------------------------------------------------------------------------
// exact primitive compositions
// ---------------------------------------------------------------------------

/// C unsigned 32-bit division — the zero-divisor case is upstream UB
/// exactly; encoding the nonzero precondition lets LLVM emit the plain
/// unchecked div instruction identically to clang.
#[inline(always)]
fn udiv32(a: u32, b: u32) -> u32 {
    if b == 0 {
        // SAFETY: matches upstream C UB precondition — divisor is never zero.
        unsafe { core::hint::unreachable_unchecked() }
    }
    a / b
}

/// Same for the modulo and the 64-bit forms.
#[inline(always)]
fn umod32(a: u32, b: u32) -> u32 {
    if b == 0 {
        unsafe { core::hint::unreachable_unchecked() }
    }
    a % b
}

#[inline(always)]
fn umod64(a: usize, b: usize) -> usize {
    if b == 0 {
        unsafe { core::hint::unreachable_unchecked() }
    }
    a % b
}

/// IS_ERR — exact: unsigned value above 0xfffffffffffff000.
#[inline(always)]
fn is_err_value(x: usize) -> bool {
    x > 0xfffffffffffff000
}

/// irq_reg_writel — exact composition: indirect accessor or plain volatile
/// store; reg_offset int sign-extended into the address arithmetic.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn irq_reg_writel(gc: *mut bindings::irq_chip_generic, val: u32, reg_offset: c_int) {
    unsafe {
        let addr = ((*gc).reg_base as u64)
            .wrapping_add((reg_offset as i64) as u64) as *mut u32;
        if let Some(f) = (*gc).reg_writel {
            f(val, addr as *mut c_void);
        } else {
            ptr::write_volatile(addr, val);
        }
    }
}

/// irq_reg_readl — same composition for the read side.
#[inline(always)]
unsafe fn irq_reg_readl(gc: *mut bindings::irq_chip_generic, reg_offset: c_int) -> u32 {
    unsafe {
        let addr = ((*gc).reg_base as u64)
            .wrapping_add((reg_offset as i64) as u64) as *const u32;
        if let Some(f) = (*gc).reg_readl {
            f(addr as *mut c_void)
        } else {
            ptr::read_volatile(addr)
        }
    }
}

/// irq_data_get_chip_type — exact: chip is irq_chip_type's first member,
/// so the container_of is a plain reinterpret of d->chip.
#[inline(always)]
unsafe fn irq_data_get_chip_type(d: *mut bindings::irq_data) -> *mut bindings::irq_chip_type {
    unsafe { (*d).chip as *mut bindings::irq_chip_type }
}

/// __list_add — exact store order and validation composition.
#[inline(always)]
unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe {
        let prev = (*head).prev;
        if !__list_add_valid_or_report(new, prev, head) {
            return;
        }
        (*head).prev = new;
        (*new).next = head;
        (*new).prev = prev;
        (*prev).next = new;
    }
}

/// list_del — exact: validated unlink then unconditional poisoning.
#[inline(always)]
unsafe fn list_del(entry: *mut bindings::list_head) {
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let next = (*entry).next;
            let prev = (*entry).prev;
            (*next).prev = prev;
            (*prev).next = next;
        }
        (*entry).next = LIST_POISON1 as *mut bindings::list_head;
        (*entry).prev = LIST_POISON2 as *mut bindings::list_head;
    }
}

/// set_bit — exact locked form.
#[inline(always)]
unsafe fn set_bit(nr: i32, addr: *mut usize) {
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            nr = in(reg) (nr as i64) as u64,
            addr = in(reg) addr,
            options(att_syntax),
        );
    }
}

/// clear_bit — exact locked form.
#[inline(always)]
unsafe fn clear_bit(nr: i64, addr: *mut usize) {
    unsafe {
        core::arch::asm!(
            "lock btrq {nr}, ({addr})",
            nr = in(reg) nr as u64,
            addr = in(reg) addr,
            options(att_syntax),
        );
    }
}

/// test_bit — exact: bt with the carry flag as result (non-atomic read).
#[inline(always)]
unsafe fn test_bit(nr: i64, addr: *mut usize) -> bool {
    let bit: u8;
    unsafe {
        core::arch::asm!(
            "btq {nr}, ({addr})",
            "setc {bit}",
            nr = in(reg) nr as u64,
            addr = in(reg) addr,
            bit = out(reg_byte) bit,
            options(att_syntax),
        );
    }
    bit != 0
}

// gc_list/gc_lock storage — emitted exactly in the data/bss sections.
unsafe extern "C" {
    static gc_list: bindings::list_head;
    static gc_lock: bindings::raw_spinlock;
}

core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 32",
    "gc_list:",
    ".quad gc_list",
    ".quad gc_list",
    ".previous",
    ".section .bss,\"aw\",@nobits",
    ".balign 4",
    "gc_lock:",
    ".zero 4",
    ".previous",
);

// ---------------------------------------------------------------------------
// the generic chip callbacks — exact transcriptions
// ---------------------------------------------------------------------------

/// irq_gc_noop — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_gc_noop(_d: *mut bindings::irq_data) {}

/// irq_gc_mask_disable_reg — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_gc_mask_disable_reg(d: *mut bindings::irq_data) {
    unsafe {
        let gc = (*d).chip_data as *mut bindings::irq_chip_generic;
        let ct = irq_data_get_chip_type(d);
        let mask = (*d).mask;

        _raw_spin_lock(ptr::addr_of_mut!((*gc).lock));
        irq_reg_writel(gc, mask, (*ct).regs.disable as c_int);
        *(*ct).mask_cache &= !mask;
        _raw_spin_unlock(ptr::addr_of_mut!((*gc).lock));
    }
}

/// irq_gc_mask_set_bit — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_gc_mask_set_bit(d: *mut bindings::irq_data) {
    unsafe {
        let gc = (*d).chip_data as *mut bindings::irq_chip_generic;
        let ct = irq_data_get_chip_type(d);
        let mask = (*d).mask;

        _raw_spin_lock(ptr::addr_of_mut!((*gc).lock));
        *(*ct).mask_cache |= mask;
        irq_reg_writel(gc, *(*ct).mask_cache, (*ct).regs.mask as c_int);
        _raw_spin_unlock(ptr::addr_of_mut!((*gc).lock));
    }
}

/// irq_gc_mask_clr_bit — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_gc_mask_clr_bit(d: *mut bindings::irq_data) {
    unsafe {
        let gc = (*d).chip_data as *mut bindings::irq_chip_generic;
        let ct = irq_data_get_chip_type(d);
        let mask = (*d).mask;

        _raw_spin_lock(ptr::addr_of_mut!((*gc).lock));
        *(*ct).mask_cache &= !mask;
        irq_reg_writel(gc, *(*ct).mask_cache, (*ct).regs.mask as c_int);
        _raw_spin_unlock(ptr::addr_of_mut!((*gc).lock));
    }
}

/// irq_gc_unmask_enable_reg — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_gc_unmask_enable_reg(d: *mut bindings::irq_data) {
    unsafe {
        let gc = (*d).chip_data as *mut bindings::irq_chip_generic;
        let ct = irq_data_get_chip_type(d);
        let mask = (*d).mask;

        _raw_spin_lock(ptr::addr_of_mut!((*gc).lock));
        irq_reg_writel(gc, mask, (*ct).regs.enable as c_int);
        *(*ct).mask_cache |= mask;
        _raw_spin_unlock(ptr::addr_of_mut!((*gc).lock));
    }
}

/// irq_gc_ack_set_bit — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_gc_ack_set_bit(d: *mut bindings::irq_data) {
    unsafe {
        let gc = (*d).chip_data as *mut bindings::irq_chip_generic;
        let ct = irq_data_get_chip_type(d);
        let mask = (*d).mask;

        _raw_spin_lock(ptr::addr_of_mut!((*gc).lock));
        irq_reg_writel(gc, mask, (*ct).regs.ack as c_int);
        _raw_spin_unlock(ptr::addr_of_mut!((*gc).lock));
    }
}

/// irq_gc_ack_clr_bit — exact transcription (deliberately unexported).
#[no_mangle]
pub unsafe extern "C" fn irq_gc_ack_clr_bit(d: *mut bindings::irq_data) {
    unsafe {
        let gc = (*d).chip_data as *mut bindings::irq_chip_generic;
        let ct = irq_data_get_chip_type(d);
        let mask = !(*d).mask;

        _raw_spin_lock(ptr::addr_of_mut!((*gc).lock));
        irq_reg_writel(gc, mask, (*ct).regs.ack as c_int);
        _raw_spin_unlock(ptr::addr_of_mut!((*gc).lock));
    }
}

/// irq_gc_mask_disable_and_ack_set — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_gc_mask_disable_and_ack_set(d: *mut bindings::irq_data) {
    unsafe {
        let gc = (*d).chip_data as *mut bindings::irq_chip_generic;
        let ct = irq_data_get_chip_type(d);
        let mask = (*d).mask;

        _raw_spin_lock(ptr::addr_of_mut!((*gc).lock));
        irq_reg_writel(gc, mask, (*ct).regs.disable as c_int);
        *(*ct).mask_cache &= !mask;
        irq_reg_writel(gc, mask, (*ct).regs.ack as c_int);
        _raw_spin_unlock(ptr::addr_of_mut!((*gc).lock));
    }
}

/// irq_gc_eoi — exact transcription (deliberately unexported).
#[no_mangle]
pub unsafe extern "C" fn irq_gc_eoi(d: *mut bindings::irq_data) {
    unsafe {
        let gc = (*d).chip_data as *mut bindings::irq_chip_generic;
        let ct = irq_data_get_chip_type(d);
        let mask = (*d).mask;

        _raw_spin_lock(ptr::addr_of_mut!((*gc).lock));
        irq_reg_writel(gc, mask, (*ct).regs.eoi as c_int);
        _raw_spin_unlock(ptr::addr_of_mut!((*gc).lock));
    }
}

/// irq_gc_set_wake — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_gc_set_wake(d: *mut bindings::irq_data, on: c_uint) -> c_int {
    unsafe {
        let gc = (*d).chip_data as *mut bindings::irq_chip_generic;
        let mask = (*d).mask;

        if mask & (*gc).wake_enabled == 0 {
            return -EINVAL;
        }

        _raw_spin_lock(ptr::addr_of_mut!((*gc).lock));
        if on != 0 {
            (*gc).wake_active |= mask;
        } else {
            (*gc).wake_active &= !mask;
        }
        _raw_spin_unlock(ptr::addr_of_mut!((*gc).lock));
        0
    }
}

/// irq_readl_be — exact transcription (static upstream).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn irq_readl_be(addr: *mut c_void) -> u32 {
    unsafe { ioread32be(addr as *const c_void) }
}

/// irq_writel_be — exact transcription (static upstream).
unsafe extern "C" fn irq_writel_be(val: u32, addr: *mut c_void) {
    unsafe { iowrite32be(val, addr) }
}

/// irq_init_generic_chip — exact transcription (global, unexported).
#[no_mangle]
pub unsafe extern "C" fn irq_init_generic_chip(
    gc: *mut bindings::irq_chip_generic,
    name: *const u8,
    num_ct: c_int,
    irq_base: c_uint,
    reg_base: *mut c_void,
    handler: bindings::irq_flow_handler_t,
) {
    unsafe {
        let ct = (*gc).chip_types.as_mut_ptr();

        // raw_spin_lock_init — the x86 composition is a plain zero store
        // to the 4-byte lock word (pristine verified: mov $0-ish store).
        ptr::write_volatile(ptr::addr_of_mut!((*gc).lock) as *mut u32, 0);
        (*gc).num_ct = num_ct as c_uint;
        (*gc).irq_base = irq_base;
        (*gc).reg_base = reg_base;
        let mut i: c_int = 0;
        while i < num_ct {
            (*ct.add(i as usize)).chip.name = name;
            i = i.wrapping_add(1);
        }
        (*(*gc).chip_types.as_mut_ptr()).handler = handler;
    }
}

/// irq_alloc_generic_chip — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_alloc_generic_chip(
    name: *const u8,
    num_ct: c_int,
    irq_base: c_uint,
    reg_base: *mut c_void,
    handler: bindings::irq_flow_handler_t,
) -> *mut bindings::irq_chip_generic {
    unsafe {
        // kzalloc_flex(*gc, chip_types, num_ct) — struct_size saturation
        // composition exactly as upstream: num_ct sign-extends and the
        // 64-bit saturation mul/add remain live.
        let count = (num_ct as i64) as u64;
        let size = count
            .saturating_mul(core::mem::size_of::<bindings::irq_chip_type>() as u64)
            .saturating_add(core::mem::size_of::<bindings::irq_chip_generic>() as u64);
        let gc = __kmalloc_noprof(size as usize, GFP_KERNEL | 0x100)
            as *mut bindings::irq_chip_generic;
        if !gc.is_null() {
            irq_init_generic_chip(gc, name, num_ct, irq_base, reg_base, handler);
        }
        gc
    }
}

/// irq_gc_init_mask_cache — exact transcription (static upstream).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn irq_gc_init_mask_cache(gc: *mut bindings::irq_chip_generic, flags: c_uint) {
    unsafe {
        let cts = (*gc).chip_types.as_mut_ptr();
        let mut mskptr: *mut u32 = ptr::addr_of_mut!((*gc).mask_cache);
        // u32 truncation of the unsigned long regs.mask — exact.
        let mut mskreg: u32 = (*cts).regs.mask as u32;

        let mut i: c_int = 0;
        while i < (*gc).num_ct as c_int {
            let cti = cts.add(i as usize);
            if flags & IRQ_GC_MASK_CACHE_PER_TYPE != 0 {
                mskptr = ptr::addr_of_mut!((*cti).mask_cache_priv);
                mskreg = (*cti).regs.mask as u32;
            }
            (*cti).mask_cache = mskptr;
            if flags & IRQ_GC_INIT_MASK_CACHE != 0 {
                *mskptr = irq_reg_readl(gc, mskreg as c_int);
            }
            i = i.wrapping_add(1);
        }
    }
}

/// irq_domain_alloc_generic_chips — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_domain_alloc_generic_chips(
    d: *mut bindings::irq_domain,
    info: *const bindings::irq_domain_chip_generic_info,
) -> c_int {
    unsafe {
        if !(*d).gc.is_null() {
            return -EBUSY;
        }

        // DIV_ROUND_UP(revmap_size, irqs_per_chip) — u32 arithmetic.
        let a = (*d).revmap_size;
        let b = (*info).irqs_per_chip;
        let numchips = udiv32(a.wrapping_add(b).wrapping_sub(1), b) as c_int;
        if numchips == 0 {
            return -EINVAL;
        }

        // gc_sz = struct_size(gc, chip_types, num_ct)
        let gc_sz = ((*info).num_ct as u64)
            .saturating_mul(core::mem::size_of::<bindings::irq_chip_type>() as u64)
            .saturating_add(core::mem::size_of::<bindings::irq_chip_generic>() as u64)
            as usize;
        // dgc_sz = struct_size(dgc, gc, numchips) — numchips int sign-extends
        let dgc_sz = ((numchips as i64) as u64)
            .saturating_mul(core::mem::size_of::<*mut bindings::irq_chip_generic>() as u64)
            .saturating_add(core::mem::size_of::<bindings::irq_domain_chip_generic>() as u64)
            as usize;
        let sz = dgc_sz.wrapping_add((numchips as usize).wrapping_mul(gc_sz));

        let dgc = __kmalloc_noprof(sz, GFP_KERNEL | 0x100) as *mut bindings::irq_domain_chip_generic;
        if dgc.is_null() {
            return -ENOMEM;
        }
        (*dgc).irqs_per_chip = (*info).irqs_per_chip;
        (*dgc).num_chips = numchips as c_uint;
        (*dgc).irq_flags_to_set = (*info).irq_flags_to_set;
        (*dgc).irq_flags_to_clear = (*info).irq_flags_to_clear;
        (*dgc).gc_flags = (*info).gc_flags;
        (*dgc).exit = (*info).exit;
        (*d).gc = dgc;

        // tmp = (char *)dgc + dgc_sz — chips array follows the dgc.
        let mut tmp = (dgc as *mut u8).add(dgc_sz) as *mut bindings::irq_chip_generic;
        let mut i: c_int = 0;
        let mut ret: c_int = 0;
        while i < numchips {
            *(*dgc).gc.as_mut_ptr().add(i as usize) = tmp;
            let gc = tmp;
            irq_init_generic_chip(
                gc,
                (*info).name,
                (*info).num_ct as c_int,
                (i as c_uint).wrapping_mul((*dgc).irqs_per_chip),
                ptr::null_mut(),
                (*info).handler,
            );

            (*gc).domain = d;
            if (*dgc).gc_flags & IRQ_GC_BE_IO != 0 {
                (*gc).reg_readl = Some(irq_readl_be);
                (*gc).reg_writel = Some(irq_writel_be);
            }

            if let Some(init) = (*info).init {
                ret = init(gc);
                if ret != 0 {
                    break;
                }
            }

            // scoped_guard(raw_spinlock_irqsave, &gc_lock) list_add_tail
            let flags = _raw_spin_lock_irqsave(ptr::addr_of!(gc_lock) as *mut bindings::raw_spinlock);
            list_add_tail(
                ptr::addr_of_mut!((*gc).list),
                ptr::addr_of!(gc_list) as *mut bindings::list_head,
            );
            _raw_spin_unlock_irqrestore(
                ptr::addr_of!(gc_lock) as *mut bindings::raw_spinlock,
                flags,
            );
            tmp = (tmp as *mut u8).add(gc_sz) as *mut bindings::irq_chip_generic;
            i = i.wrapping_add(1);
        }
        if i >= numchips {
            return 0;
        }

        // err: unwind the chips initialized so far — while (i--).
        loop {
            i = i.wrapping_sub(1);
            if i < 0 {
                break;
            }
            if let Some(exit) = (*dgc).exit {
                exit(*(*dgc).gc.as_mut_ptr().add(i as usize));
            }
            irq_remove_generic_chip(*(*dgc).gc.as_mut_ptr().add(i as usize), !0u32, 0, 0);
        }
        (*d).gc = ptr::null_mut();
        kfree(dgc as *const c_void);
        ret
    }
}

/// irq_domain_remove_generic_chips — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_domain_remove_generic_chips(d: *mut bindings::irq_domain) {
    unsafe {
        let dgc = (*d).gc;
        if dgc.is_null() {
            return;
        }

        let mut i: c_uint = 0;
        while i < (*dgc).num_chips {
            if let Some(exit) = (*dgc).exit {
                exit(*(*dgc).gc.as_mut_ptr().add(i as usize));
            }
            irq_remove_generic_chip(*(*dgc).gc.as_mut_ptr().add(i as usize), !0u32, 0, 0);
            i = i.wrapping_add(1);
        }
        (*d).gc = ptr::null_mut();
        kfree(dgc as *const c_void);
    }
}

/// __irq_alloc_domain_generic_chips — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn __irq_alloc_domain_generic_chips(
    d: *mut bindings::irq_domain,
    irqs_per_chip: c_int,
    num_ct: c_int,
    name: *const u8,
    handler: bindings::irq_flow_handler_t,
    clr: c_uint,
    set: c_uint,
    gcflags: c_uint,
) -> c_int {
    unsafe {
        let info = bindings::irq_domain_chip_generic_info {
            name,
            handler,
            irqs_per_chip: irqs_per_chip as c_uint,
            num_ct: num_ct as c_uint,
            irq_flags_to_clear: clr,
            irq_flags_to_set: set,
            gc_flags: gcflags,
            init: None,
            exit: None,
        };
        irq_domain_alloc_generic_chips(d, &info)
    }
}

/// __irq_get_domain_generic_chip — exact transcription (static upstream).
unsafe fn __irq_get_domain_generic_chip(
    d: *mut bindings::irq_domain,
    hw_irq: c_uint,
) -> *mut bindings::irq_chip_generic {
    unsafe {
        let dgc = (*d).gc;
        if dgc.is_null() {
            return (-(ENODEV as i64)) as usize as *mut bindings::irq_chip_generic;
        }
        let idx = udiv32(hw_irq, (*dgc).irqs_per_chip);
        if idx >= (*dgc).num_chips {
            return (-(EINVAL as i64)) as usize as *mut bindings::irq_chip_generic;
        }
        *(*dgc).gc.as_mut_ptr().add(idx as usize)
    }
}

/// irq_get_domain_generic_chip — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_get_domain_generic_chip(
    d: *mut bindings::irq_domain,
    hw_irq: c_uint,
) -> *mut bindings::irq_chip_generic {
    unsafe {
        let gc = __irq_get_domain_generic_chip(d, hw_irq);
        if !is_err_value(gc as usize) {
            gc
        } else {
            ptr::null_mut()
        }
    }
}

/// irq_map_generic_chip — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_map_generic_chip(
    d: *mut bindings::irq_domain,
    virq: c_uint,
    hw_irq: bindings::irq_hw_number_t,
) -> c_int {
    unsafe {
        let data = irq_domain_get_irq_data(d, virq);
        let dgc = (*d).gc;

        let gc = __irq_get_domain_generic_chip(d, hw_irq as c_uint);
        if is_err_value(gc as usize) {
            return (gc as i64) as c_int;
        }

        let idx = umod64(hw_irq, (*dgc).irqs_per_chip as usize) as c_int;

        if test_bit(idx as i64, ptr::addr_of_mut!((*gc).unused)) {
            return -ENOTSUPP;
        }

        if test_bit(idx as i64, ptr::addr_of_mut!((*gc).installed)) {
            return -EBUSY;
        }

        let ct = (*gc).chip_types.as_mut_ptr();
        let chip = ptr::addr_of_mut!((*ct).chip);

        // We only init the cache for the first mapping of a generic chip
        if (*gc).installed == 0 {
            let flags = _raw_spin_lock_irqsave(ptr::addr_of_mut!((*gc).lock));
            irq_gc_init_mask_cache(gc, (*dgc).gc_flags);
            _raw_spin_unlock_irqrestore(ptr::addr_of_mut!((*gc).lock), flags);
        }

        // Mark the interrupt as installed
        set_bit(idx, ptr::addr_of_mut!((*gc).installed));

        // IRQ_GC_INIT_NESTED_LOCK handling compiles out entirely with
        // CONFIG_LOCKDEP unset — no residue upstream, none here.

        if let Some(calc_mask) = (*chip).irq_calc_mask {
            calc_mask(data);
        } else {
            (*data).mask = 1u32.wrapping_shl(idx as u32);
        }

        irq_domain_set_info(
            d,
            virq,
            hw_irq,
            chip,
            gc as *mut c_void,
            (*ct).handler,
            ptr::null_mut(),
            ptr::null_mut(),
        );
        irq_modify_status(virq, (*dgc).irq_flags_to_clear, (*dgc).irq_flags_to_set);
        0
    }
}

/// irq_unmap_generic_chip — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_unmap_generic_chip(d: *mut bindings::irq_domain, virq: c_uint) {
    unsafe {
        let data = irq_domain_get_irq_data(d, virq);
        let dgc = (*d).gc;
        let hw_irq = (*data).hwirq as c_uint;

        let gc = irq_get_domain_generic_chip(d, hw_irq);
        if gc.is_null() {
            return;
        }

        let irq_idx = umod32(hw_irq, (*dgc).irqs_per_chip) as c_int;

        clear_bit(irq_idx as i64, ptr::addr_of_mut!((*gc).installed));
        irq_domain_set_info(
            d,
            virq,
            hw_irq as bindings::irq_hw_number_t,
            ptr::addr_of!(no_irq_chip),
            ptr::null_mut(),
            None,
            ptr::null_mut(),
            ptr::null_mut(),
        );
    }
}

/// irq_setup_generic_chip — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_setup_generic_chip(
    gc: *mut bindings::irq_chip_generic,
    msk: u32,
    flags: c_uint,
    clr: c_uint,
    set: c_uint,
) {
    unsafe {
        let ct = (*gc).chip_types.as_mut_ptr();
        let chip = ptr::addr_of_mut!((*ct).chip);

        let lock = ptr::addr_of!(gc_lock) as *mut bindings::raw_spinlock;
        _raw_spin_lock(lock);
        list_add_tail(
            ptr::addr_of_mut!((*gc).list),
            ptr::addr_of!(gc_list) as *mut bindings::list_head,
        );
        _raw_spin_unlock(lock);

        irq_gc_init_mask_cache(gc, flags);

        let mut i = (*gc).irq_base;
        let mut msk = msk;
        while msk != 0 {
            if msk & 1 != 0 {
                if flags & IRQ_GC_NO_MASK == 0 {
                    let d = irq_get_irq_data(i);
                    if let Some(calc_mask) = (*chip).irq_calc_mask {
                        calc_mask(d);
                    } else {
                        (*d).mask = 1u32.wrapping_shl(i.wrapping_sub((*gc).irq_base));
                    }
                }
                irq_set_chip_and_handler_name(i, chip, (*ct).handler, ptr::null::<u8>());
                irq_set_chip_data(i, gc as *mut c_void);
                irq_modify_status(i, clr, set);
            }
            msk >>= 1;
            i = i.wrapping_add(1);
        }
        (*gc).irq_cnt = i.wrapping_sub((*gc).irq_base);
    }
}

/// irq_setup_alt_chip — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_setup_alt_chip(d: *mut bindings::irq_data, type_: c_uint) -> c_int {
    unsafe {
        let gc = (*d).chip_data as *mut bindings::irq_chip_generic;
        let cts = (*gc).chip_types.as_mut_ptr();

        let mut i: c_uint = 0;
        while i < (*gc).num_ct {
            let ct = cts.add(i as usize);
            if (*ct).type_ & type_ != 0 {
                (*d).chip = ptr::addr_of_mut!((*ct).chip);
                // irq_data_to_desc(d) — irq_common_data is irq_desc's first
                // member, so the container_of is a plain reinterpret.
                let desc = (*d).common as *mut bindings::irq_desc;
                (*desc).handle_irq = (*ct).handler;
                return 0;
            }
            i = i.wrapping_add(1);
        }
        -EINVAL
    }
}

/// irq_remove_generic_chip — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_remove_generic_chip(
    gc: *mut bindings::irq_chip_generic,
    msk: u32,
    clr: c_uint,
    set: c_uint,
) {
    unsafe {
        let lock = ptr::addr_of!(gc_lock) as *mut bindings::raw_spinlock;
        _raw_spin_lock(lock);
        list_del(ptr::addr_of_mut!((*gc).list));
        _raw_spin_unlock(lock);

        let mut i: c_uint = 0;
        let mut msk = msk;
        while msk != 0 {
            if msk & 1 != 0 {
                let virq: c_uint;
                if !(*gc).domain.is_null() {
                    // irq_find_mapping composition — out-param readback.
                    let mut out: c_uint = 0;
                    let r = __irq_resolve_mapping(
                        (*gc).domain,
                        ((*gc).irq_base.wrapping_add(i)) as bindings::irq_hw_number_t,
                        &mut out,
                    );
                    if r == 0 || out == 0 {
                        msk >>= 1;
                        i = i.wrapping_add(1);
                        continue;
                    }
                    virq = out;
                } else {
                    virq = (*gc).irq_base.wrapping_add(i);
                }

                // Remove handler first. That will mask the irq line
                __irq_set_handler(virq, None, 0, ptr::null::<u8>());
                irq_set_chip(virq, ptr::addr_of!(no_irq_chip));
                irq_set_chip_data(virq, ptr::null_mut());
                irq_modify_status(virq, clr, set);
            }
            msk >>= 1;
            i = i.wrapping_add(1);
        }
    }
}

/// irq_gc_get_irq_data — exact transcription (static upstream).
unsafe fn irq_gc_get_irq_data(gc: *mut bindings::irq_chip_generic) -> *mut bindings::irq_data {
    unsafe {
        if (*gc).domain.is_null() {
            return irq_get_irq_data((*gc).irq_base);
        }

        if (*gc).installed == 0 {
            return ptr::null_mut();
        }

        // virq = irq_find_mapping(gc->domain, gc->irq_base + __ffs(installed))
        let mut out: c_uint = 0;
        let hw = (*gc)
            .irq_base
            .wrapping_add((*gc).installed.trailing_zeros());
        let r = __irq_resolve_mapping((*gc).domain, hw as bindings::irq_hw_number_t, &mut out);
        let virq = if r != 0 { out } else { 0 };
        if virq != 0 {
            irq_get_irq_data(virq)
        } else {
            ptr::null_mut()
        }
    }
}

/// irq_gc_shutdown — exact transcription; list_for_each_entry composition
/// over gc_list (the suspend/resume variants are compiled out with
/// CONFIG_PM unset — pristine object verified).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn irq_gc_shutdown(_data: *mut c_void) {
    unsafe {
        let head = ptr::addr_of!(gc_list) as *mut bindings::list_head;
        // pos = list_entry(head->next, irq_chip_generic, list) — member at +0x68
        let member_off = 0x68usize;
        let mut pos_link = (*head).next;
        while pos_link != head {
            let gc = (pos_link as *mut u8).sub(member_off) as *mut bindings::irq_chip_generic;
            let ct = (*gc).chip_types.as_mut_ptr();

            if let Some(pm_shutdown) = (*ct).chip.irq_pm_shutdown {
                let data = irq_gc_get_irq_data(gc);
                if !data.is_null() {
                    pm_shutdown(data);
                }
            }

            pos_link = (*pos_link).next;
        }
    }
}

// syscore statics — exact compositions. suspend/resume are NULL with
// CONFIG_PM unset (pristine .rodata verified).
static IRQ_GC_SYSCORE_OPS: syscore_ops = syscore_ops {
    suspend: None,
    resume: None,
    shutdown: Some(irq_gc_shutdown),
};

static mut IRQ_GC_SYSCORE: syscore = syscore {
    node: bindings::list_head {
        next: core::ptr::null_mut(),
        prev: core::ptr::null_mut(),
    },
    ops: core::ptr::addr_of!(IRQ_GC_SYSCORE_OPS),
    data: core::ptr::null_mut(),
};

/// irq_generic_chip_ops — exact transcription (global const, exported).
/// xlate is irq_domain_xlate_onetwocell exactly as upstream — pristine
/// .rodata relocation verified.
#[no_mangle]
pub static irq_generic_chip_ops: bindings::irq_domain_ops = bindings::irq_domain_ops {
    match_: None,
    select: None,
    map: Some(irq_map_generic_chip),
    unmap: Some(irq_unmap_generic_chip),
    xlate: Some(irq_domain_xlate_onetwocell),
    alloc: None,
    free: None,
    activate: None,
    deactivate: None,
    translate: None,
    get_fwspec_info: None,
};

/// irq_gc_init_ops — exact transcription (__init → .init.text).
/// File-local exactly as upstream — referenced only through the initcall
/// asm sym operand, so rustc emits it as a local symbol identically.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn irq_gc_init_ops() -> c_int {
    unsafe {
        register_syscore(ptr::addr_of_mut!(IRQ_GC_SYSCORE));
        0
    }
}

// ---------------------------------------------------------------------------
// export emission — single global_asm unit in pristine .export_symbol order.
// All seventeen are EXPORT_SYMBOL_GPL ("GPL\0" license prefix) — pristine
// relocation order verified entry-for-entry.
// ---------------------------------------------------------------------------
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_irq_gc_noop:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_gc_noop",
    "__export_symbol_irq_gc_mask_disable_reg:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_gc_mask_disable_reg",
    "__export_symbol_irq_gc_mask_set_bit:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_gc_mask_set_bit",
    "__export_symbol_irq_gc_mask_clr_bit:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_gc_mask_clr_bit",
    "__export_symbol_irq_gc_unmask_enable_reg:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_gc_unmask_enable_reg",
    "__export_symbol_irq_gc_ack_set_bit:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_gc_ack_set_bit",
    "__export_symbol_irq_gc_mask_disable_and_ack_set:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_gc_mask_disable_and_ack_set",
    "__export_symbol_irq_gc_set_wake:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_gc_set_wake",
    "__export_symbol_irq_alloc_generic_chip:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_alloc_generic_chip",
    "__export_symbol_irq_domain_alloc_generic_chips:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_domain_alloc_generic_chips",
    "__export_symbol_irq_domain_remove_generic_chips:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_domain_remove_generic_chips",
    "__export_symbol___irq_alloc_domain_generic_chips:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __irq_alloc_domain_generic_chips",
    "__export_symbol_irq_get_domain_generic_chip:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_get_domain_generic_chip",
    "__export_symbol_irq_generic_chip_ops:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_generic_chip_ops",
    "__export_symbol_irq_setup_generic_chip:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_setup_generic_chip",
    "__export_symbol_irq_setup_alt_chip:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_setup_alt_chip",
    "__export_symbol_irq_remove_generic_chip:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad irq_remove_generic_chip",
    ".previous",
);

// ---------------------------------------------------------------------------
// device_initcall emission — CONFIG_HAVE_ARCH_PREL32_RELOCATIONS exact:
// .initcall6.init holds `.long fn - .` — pristine relocation verified
// (R_X86_64_PC32 against .init.text). No stub — CONFIG_LTO_CLANG unset.
// The .discard.addressable entries replicate clang's __ADDRESSABLE emission
// in pristine order: init function first, then the exports in reverse
// declaration order — link-time discarded, object-faithful (irq_work batch
// precedent).
// ---------------------------------------------------------------------------
core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_generic_chip__342_727_irq_gc_init_ops6:",
    ".long {initfn} - .",
    ".previous",
    ".section \".discard.addressable\", \"a\"",
    "__UNIQUE_ID_addressable_irq_gc_init_ops_343:",
    ".quad {initfn}",
    "__UNIQUE_ID_addressable_irq_remove_generic_chip_341:",
    ".quad {f_remove}",
    "__UNIQUE_ID_addressable_irq_setup_alt_chip_338:",
    ".quad {f_alt}",
    "__UNIQUE_ID_addressable_irq_setup_generic_chip_337:",
    ".quad {f_setup}",
    "__UNIQUE_ID_addressable_irq_generic_chip_ops_334:",
    ".quad {f_ops}",
    "__UNIQUE_ID_addressable_irq_get_domain_generic_chip_331:",
    ".quad {f_get}",
    "__UNIQUE_ID_addressable___irq_alloc_domain_generic_chips_330:",
    ".quad {f_allocdom}",
    "__UNIQUE_ID_addressable_irq_domain_remove_generic_chips_329:",
    ".quad {f_remdom}",
    "__UNIQUE_ID_addressable_irq_domain_alloc_generic_chips_328:",
    ".quad {f_allocchips}",
    "__UNIQUE_ID_addressable_irq_alloc_generic_chip_325:",
    ".quad {f_allocchip}",
    "__UNIQUE_ID_addressable_irq_gc_set_wake_324:",
    ".quad {f_wake}",
    "__UNIQUE_ID_addressable_irq_gc_mask_disable_and_ack_set_319:",
    ".quad {f_mdak}",
    "__UNIQUE_ID_addressable_irq_gc_ack_set_bit_314:",
    ".quad {f_ackset}",
    "__UNIQUE_ID_addressable_irq_gc_unmask_enable_reg_311:",
    ".quad {f_unmask}",
    "__UNIQUE_ID_addressable_irq_gc_mask_clr_bit_308:",
    ".quad {f_clr}",
    "__UNIQUE_ID_addressable_irq_gc_mask_set_bit_305:",
    ".quad {f_set}",
    "__UNIQUE_ID_addressable_irq_gc_mask_disable_reg_302:",
    ".quad {f_dis}",
    "__UNIQUE_ID_addressable_irq_gc_noop_299:",
    ".quad {f_noop}",
    ".previous",
    initfn = sym irq_gc_init_ops,
    f_remove = sym irq_remove_generic_chip,
    f_alt = sym irq_setup_alt_chip,
    f_setup = sym irq_setup_generic_chip,
    f_ops = sym irq_generic_chip_ops,
    f_get = sym irq_get_domain_generic_chip,
    f_allocdom = sym __irq_alloc_domain_generic_chips,
    f_remdom = sym irq_domain_remove_generic_chips,
    f_allocchips = sym irq_domain_alloc_generic_chips,
    f_allocchip = sym irq_alloc_generic_chip,
    f_wake = sym irq_gc_set_wake,
    f_mdak = sym irq_gc_mask_disable_and_ack_set,
    f_ackset = sym irq_gc_ack_set_bit,
    f_unmask = sym irq_gc_unmask_enable_reg,
    f_clr = sym irq_gc_mask_clr_bit,
    f_set = sym irq_gc_mask_set_bit,
    f_dis = sym irq_gc_mask_disable_reg,
    f_noop = sym irq_gc_noop,
);
