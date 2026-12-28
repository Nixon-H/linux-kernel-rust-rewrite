//! Exact transcription of `kernel/irq/devres.c` — device resource management
//! aware IRQ request/free implementation — for x86-64 Linux 7.3.7.
//!
//! Composition notes (all config-verified against the validation tree):
//! - devres_alloc(release, size, gfp) expands to
//!   __devres_alloc_node(release, size, gfp, NUMA_NO_NODE=-1, #release) —
//!   the release function NAME string is passed (pristine rodata strings
//!   verified: "devm_irq_release", "devm_irq_desc_release",
//!   "devm_irq_remove_generic_chip", "devm_irq_domain_remove").
//! - dev_name(dev) inlines to `dev->init_name ? dev->init_name :
//!   kobject_name(&dev->kobj)` — init_name at dev+0x50, kobj.name at dev+0
//!   (pristine object offsets; bindgen layout carries them exactly).
//! - WARN_ON(devres_release(...)) in devm_free_irq emits no machinery in
//!   this config: the call evaluates, the result is discarded (pristine
//!   object verified — no test of eax).
//! - devm_kzalloc(dev, struct_size(gc, chip_types, num_ct), GFP_KERNEL)
//!   composes as devm_kmalloc with gfp 0xdc0 (GFP_KERNEL|__GFP_ZERO) and
//!   size = sat_mul(num_ct sign-extended u64, 352) + 120 saturating —
//!   sizeof(irq_chip_type)=0x160, irq_chip_generic pre-flex size=0x78,
//!   both pristine-object-verified.
//! - ERR_PTR/IS_ERR: IS_ERR_VALUE is unsigned x > 0xfffffffffffff000;
//!   ERR_PTR(-ENOMEM) = 0xfffffffffffffff4 (pristine immediates).
//! - struct irq_devres is {u32 irq; pad; void *dev_id} size 16;
//!   irq_desc_devres {u32 from; u32 cnt} size 8; irq_generic_chip_devres
//!   {gc@0, msk@8, clr@0xc, set@0x10} size 0x18 — all pristine-verified.
//! - irq_init_generic_chip is extern in generic-chip (migrated separately);
//!   signature transcribed exactly from include/linux/irq.h.

#![allow(improper_ctypes)] // bindgen kernel types cross the boundary exactly as upstream; lint is noise for kernel ABI types

use kernel::bindings;

use core::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
use core::ptr;

const GFP_KERNEL: c_uint = 0xcc0;
const ENOMEM: c_int = 12;
const NUMA_NO_NODE: c_int = -1;

unsafe extern "C" {
    fn free_irq(irq: c_uint, dev_id: *mut c_void) -> *const c_void;
    fn request_threaded_irq(
        irq: c_uint,
        handler: bindings::irq_handler_t,
        thread_fn: bindings::irq_handler_t,
        flags: c_ulong,
        name: *const c_char,
        dev: *mut c_void,
    ) -> c_int;
    fn request_any_context_irq(
        irq: c_uint,
        handler: bindings::irq_handler_t,
        flags: c_ulong,
        name: *const c_char,
        dev_id: *mut c_void,
    ) -> c_int;
    fn dev_err_probe(dev: *const bindings::device, err: c_int, fmt: *const c_char, ...) -> c_int;
    fn __devres_alloc_node(
        release: bindings::dr_release_t,
        size: usize,
        gfp: bindings::gfp_t,
        nid: c_int,
        name: *const c_char,
    ) -> *mut c_void;
    fn devres_free(res: *mut c_void);
    fn devres_add(dev: *mut bindings::device, res: *mut c_void);
    fn devres_release(
        dev: *mut bindings::device,
        release: bindings::dr_release_t,
        match_: bindings::dr_match_t,
        match_data: *mut c_void,
    ) -> c_int;
    fn __irq_alloc_descs(
        irq: c_int,
        from: c_uint,
        cnt: c_uint,
        node: c_int,
        owner: *mut bindings::module,
        affinity: *const bindings::irq_affinity_desc,
    ) -> c_int;
    fn irq_free_descs(irq: c_uint, cnt: c_uint);
    fn devm_kmalloc(dev: *mut bindings::device, size: usize, gfp: bindings::gfp_t)
        -> *mut c_void;
    fn irq_init_generic_chip(
        gc: *mut bindings::irq_chip_generic,
        name: *const c_char,
        num_ct: c_int,
        irq_base: c_uint,
        reg_base: *mut c_void,
        handler: bindings::irq_flow_handler_t,
    );
    fn irq_setup_generic_chip(
        gc: *mut bindings::irq_chip_generic,
        msk: u32,
        flags: bindings::irq_gc_flags,
        clr: c_uint,
        set: c_uint,
    );
    fn irq_remove_generic_chip(
        gc: *mut bindings::irq_chip_generic,
        msk: u32,
        clr: c_uint,
        set: c_uint,
    );
    fn irq_domain_instantiate(
        info: *const bindings::irq_domain_info,
    ) -> *mut bindings::irq_domain;
    fn irq_domain_remove(domain: *mut bindings::irq_domain);
}

/// dev_name — exact device.h inline:
/// if (dev->init_name) return dev->init_name; return kobject_name(&dev->kobj);
/// kobject_name is kobj.name.
#[inline]
unsafe fn dev_name(dev: *mut bindings::device) -> *const c_char {
    unsafe {
        if !(*dev).init_name.is_null() {
            (*dev).init_name as *const c_char
        } else {
            (*dev).kobj.name as *const c_char
        }
    }
}

/// IS_ERR_VALUE — exact: unsigned x >= (unsigned long)-MAX_ERRNO, i.e.
/// x > 0xfffffffffffff000 (pristine cmp/ja verified).
#[inline]
fn is_err_value(x: c_ulong) -> bool {
    x > 0xfffffffffffff000 as c_ulong
}

// ---------------------------------------------------------------------------
// irq devres
// ---------------------------------------------------------------------------

/// struct irq_devres — exact layout (size 16).
#[repr(C)]
struct irq_devres {
    irq: c_uint,
    dev_id: *mut c_void,
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn devm_irq_release(_dev: *mut bindings::device, res: *mut c_void) {
    unsafe {
        let this = res as *mut irq_devres;
        free_irq((*this).irq, (*this).dev_id);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn devm_irq_match(
    _dev: *mut bindings::device,
    res: *mut c_void,
    data: *mut c_void,
) -> c_int {
    unsafe {
        let this = res as *mut irq_devres;
        let match_ = data as *mut irq_devres;
        ((*this).irq == (*match_).irq && (*this).dev_id == (*match_).dev_id) as c_int
    }
}

/// devm_request_result — exact transcription (static upstream, inlined).
#[inline]
unsafe fn devm_request_result(
    dev: *mut bindings::device,
    rc: c_int,
    irq: c_uint,
    handler: bindings::irq_handler_t,
    thread_fn: bindings::irq_handler_t,
    devname: *const c_char,
) -> c_int {
    unsafe {
        if rc >= 0 {
            return rc;
        }
        let empty = c"".as_ptr();
        let name = if devname.is_null() { empty } else { devname };
        dev_err_probe(
            dev,
            rc,
            c"request_irq(%u) %ps %ps %s\n".as_ptr(),
            irq,
            handler,
            thread_fn,
            name,
        )
    }
}

/// __devm_request_threaded_irq — exact transcription (static upstream).
unsafe fn devm_request_threaded_irq_impl(
    dev: *mut bindings::device,
    irq: c_uint,
    handler: bindings::irq_handler_t,
    thread_fn: bindings::irq_handler_t,
    irqflags: c_ulong,
    devname: *const c_char,
    dev_id: *mut c_void,
) -> c_int {
    unsafe {
        let dr = __devres_alloc_node(
            Some(devm_irq_release),
            core::mem::size_of::<irq_devres>(),
            GFP_KERNEL,
            NUMA_NO_NODE,
            c"devm_irq_release".as_ptr(),
        ) as *mut irq_devres;
        if dr.is_null() {
            return -ENOMEM;
        }

        let devname = if devname.is_null() { dev_name(dev) } else { devname };

        let rc = request_threaded_irq(irq, handler, thread_fn, irqflags, devname, dev_id);
        if rc != 0 {
            devres_free(dr as *mut c_void);
            return rc;
        }

        (*dr).irq = irq;
        (*dr).dev_id = dev_id;
        devres_add(dev, dr as *mut c_void);

        0
    }
}

/// devm_request_threaded_irq — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn devm_request_threaded_irq(
    dev: *mut bindings::device,
    irq: c_uint,
    handler: bindings::irq_handler_t,
    thread_fn: bindings::irq_handler_t,
    irqflags: c_ulong,
    devname: *const c_char,
    dev_id: *mut c_void,
) -> c_int {
    unsafe {
        let rc = devm_request_threaded_irq_impl(
            dev, irq, handler, thread_fn, irqflags, devname, dev_id,
        );
        devm_request_result(dev, rc, irq, handler, thread_fn, devname)
    }
}

/// __devm_request_any_context_irq — exact transcription (static upstream).
unsafe fn devm_request_any_context_irq_impl(
    dev: *mut bindings::device,
    irq: c_uint,
    handler: bindings::irq_handler_t,
    irqflags: c_ulong,
    devname: *const c_char,
    dev_id: *mut c_void,
) -> c_int {
    unsafe {
        let dr = __devres_alloc_node(
            Some(devm_irq_release),
            core::mem::size_of::<irq_devres>(),
            GFP_KERNEL,
            NUMA_NO_NODE,
            c"devm_irq_release".as_ptr(),
        ) as *mut irq_devres;
        if dr.is_null() {
            return -ENOMEM;
        }

        let devname = if devname.is_null() { dev_name(dev) } else { devname };

        let rc = request_any_context_irq(irq, handler, irqflags, devname, dev_id);
        if rc < 0 {
            devres_free(dr as *mut c_void);
            return rc;
        }

        (*dr).irq = irq;
        (*dr).dev_id = dev_id;
        devres_add(dev, dr as *mut c_void);

        rc
    }
}

/// devm_request_any_context_irq — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn devm_request_any_context_irq(
    dev: *mut bindings::device,
    irq: c_uint,
    handler: bindings::irq_handler_t,
    irqflags: c_ulong,
    devname: *const c_char,
    dev_id: *mut c_void,
) -> c_int {
    unsafe {
        let rc = devm_request_any_context_irq_impl(dev, irq, handler, irqflags, devname, dev_id);
        devm_request_result(dev, rc, irq, handler, None, devname)
    }
}

/// devm_free_irq — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn devm_free_irq(
    dev: *mut bindings::device,
    irq: c_uint,
    dev_id: *mut c_void,
) {
    unsafe {
        let mut match_data = irq_devres { irq, dev_id };
        // WARN_ON compiles to the bare evaluation in this config.
        let _ = devres_release(
            dev,
            Some(devm_irq_release),
            Some(devm_irq_match),
            ptr::addr_of_mut!(match_data) as *mut c_void,
        );
    }
}

// ---------------------------------------------------------------------------
// irq descriptor devres
// ---------------------------------------------------------------------------

/// struct irq_desc_devres — exact layout (size 8).
#[repr(C)]
struct irq_desc_devres {
    from: c_uint,
    cnt: c_uint,
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn devm_irq_desc_release(_dev: *mut bindings::device, res: *mut c_void) {
    unsafe {
        let this = res as *mut irq_desc_devres;
        irq_free_descs((*this).from, (*this).cnt);
    }
}

/// __devm_irq_alloc_descs — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn __devm_irq_alloc_descs(
    dev: *mut bindings::device,
    irq: c_int,
    from: c_uint,
    cnt: c_uint,
    node: c_int,
    owner: *mut bindings::module,
    affinity: *const bindings::irq_affinity_desc,
) -> c_int {
    unsafe {
        let dr = __devres_alloc_node(
            Some(devm_irq_desc_release),
            core::mem::size_of::<irq_desc_devres>(),
            GFP_KERNEL,
            NUMA_NO_NODE,
            c"devm_irq_desc_release".as_ptr(),
        ) as *mut irq_desc_devres;
        if dr.is_null() {
            return -ENOMEM;
        }

        let base = __irq_alloc_descs(irq, from, cnt, node, owner, affinity);
        if base < 0 {
            devres_free(dr as *mut c_void);
            return base;
        }

        (*dr).from = base as c_uint;
        (*dr).cnt = cnt;
        devres_add(dev, dr as *mut c_void);

        base
    }
}

// ---------------------------------------------------------------------------
// generic chip devres — CONFIG_GENERIC_IRQ_CHIP=y in this config
// ---------------------------------------------------------------------------

/// devm_irq_alloc_generic_chip — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn devm_irq_alloc_generic_chip(
    dev: *mut bindings::device,
    name: *const c_char,
    num_ct: c_int,
    irq_base: c_uint,
    reg_base: *mut c_void,
    handler: bindings::irq_flow_handler_t,
) -> *mut bindings::irq_chip_generic {
    unsafe {
        // struct_size(gc, chip_types, num_ct): size_add(sizeof(*gc),
        // size_mul(num_ct, sizeof(*gc->chip_types))) — both saturating,
        // num_ct sign-extended to u64 exactly as the pristine movslq.
        // sizeof(*gc) excludes the flexible array (0x78), chip_type is 0x160.
        let size = (num_ct as i64 as u64)
            .saturating_mul(core::mem::size_of::<bindings::irq_chip_type>() as u64)
            .saturating_add(core::mem::size_of::<bindings::irq_chip_generic>() as u64);
        let gc = devm_kmalloc(dev, size as usize, GFP_KERNEL | 0x100)
            as *mut bindings::irq_chip_generic;
        if !gc.is_null() {
            irq_init_generic_chip(gc, name, num_ct, irq_base, reg_base, handler);
        }
        gc
    }
}

/// struct irq_generic_chip_devres — exact layout (size 0x18).
#[repr(C)]
struct irq_generic_chip_devres {
    gc: *mut bindings::irq_chip_generic,
    msk: u32,
    clr: c_uint,
    set: c_uint,
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn devm_irq_remove_generic_chip(_dev: *mut bindings::device, res: *mut c_void) {
    unsafe {
        let this = res as *mut irq_generic_chip_devres;
        irq_remove_generic_chip((*this).gc, (*this).msk, (*this).clr, (*this).set);
    }
}

/// devm_irq_setup_generic_chip — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn devm_irq_setup_generic_chip(
    dev: *mut bindings::device,
    gc: *mut bindings::irq_chip_generic,
    msk: u32,
    flags: bindings::irq_gc_flags,
    clr: c_uint,
    set: c_uint,
) -> c_int {
    unsafe {
        let dr = __devres_alloc_node(
            Some(devm_irq_remove_generic_chip),
            core::mem::size_of::<irq_generic_chip_devres>(),
            GFP_KERNEL,
            NUMA_NO_NODE,
            c"devm_irq_remove_generic_chip".as_ptr(),
        ) as *mut irq_generic_chip_devres;
        if dr.is_null() {
            return -ENOMEM;
        }

        irq_setup_generic_chip(gc, msk, flags, clr, set);

        (*dr).gc = gc;
        (*dr).msk = msk;
        (*dr).clr = clr;
        (*dr).set = set;
        devres_add(dev, dr as *mut c_void);

        0
    }
}

// ---------------------------------------------------------------------------
// irq domain devres — CONFIG_IRQ_DOMAIN=y in this config
// ---------------------------------------------------------------------------

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn devm_irq_domain_remove(_dev: *mut bindings::device, res: *mut c_void) {
    unsafe {
        let domain = res as *mut *mut bindings::irq_domain;
        irq_domain_remove(*domain);
    }
}

/// devm_irq_domain_instantiate — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn devm_irq_domain_instantiate(
    dev: *mut bindings::device,
    info: *const bindings::irq_domain_info,
) -> *mut bindings::irq_domain {
    unsafe {
        let dr = __devres_alloc_node(
            Some(devm_irq_domain_remove),
            core::mem::size_of::<*mut bindings::irq_domain>(),
            GFP_KERNEL,
            NUMA_NO_NODE,
            c"devm_irq_domain_remove".as_ptr(),
        ) as *mut *mut bindings::irq_domain;
        if dr.is_null() {
            // ERR_PTR(-ENOMEM) — sign-extended -12 as a pointer.
            return (-(ENOMEM as i64)) as usize as *mut bindings::irq_domain;
        }

        let domain = irq_domain_instantiate(info);
        if !is_err_value(domain as c_ulong) {
            *dr = domain;
            devres_add(dev, dr as *mut c_void);
        } else {
            devres_free(dr as *mut c_void);
        }

        domain
    }
}

// ---------------------------------------------------------------------------
// export emission — single global_asm unit in pristine .export_symbol order.
// First three are plain EXPORT_SYMBOL (zero license quad), the remaining
// four are EXPORT_SYMBOL_GPL ("GPL\0" license prefix) — pristine byte
// layout verified: 3×16 zero entries then 4×16 GPL entries.
// ---------------------------------------------------------------------------
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_devm_request_threaded_irq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad devm_request_threaded_irq",
    "__export_symbol_devm_request_any_context_irq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad devm_request_any_context_irq",
    "__export_symbol_devm_free_irq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad devm_free_irq",
    "__export_symbol___devm_irq_alloc_descs:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __devm_irq_alloc_descs",
    "__export_symbol_devm_irq_alloc_generic_chip:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad devm_irq_alloc_generic_chip",
    "__export_symbol_devm_irq_setup_generic_chip:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad devm_irq_setup_generic_chip",
    "__export_symbol_devm_irq_domain_instantiate:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad devm_irq_domain_instantiate",
    ".previous",
);
