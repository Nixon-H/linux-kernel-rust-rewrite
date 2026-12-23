// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's `lib/devres.c` — managed (devres) I/O
//! memory and IO-port mapping resource management.
//!
//! The upstream function ordering, devres alloc/add/free/release protocol,
//! ioremap-variant dispatch matrix, error-pointer discipline, export matrix,
//! and GPL partitioning are preserved exactly. Kernel-service operations
//! that are macros, static inlines, variadic, or absent from the bindings
//! are routed through the `rust/helpers/devres.c` shim layer, which preserves
//! upstream semantics bit-exactly. There is no C fallback implementation and
//! no C export shim.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_ulong, c_void};

/// `enum devm_ioremap_type` — upstream discriminant values.
const DEVM_IOREMAP: c_int = 0;
const DEVM_IOREMAP_UC: c_int = 1;
const DEVM_IOREMAP_WC: c_int = 2;
const DEVM_IOREMAP_NP: c_int = 3;

// The device/resource/driver-model structs contain bindgen-rendered zero-sized
// members (`its_array` et al.) that trigger improper-ctypes lints; the pointers
// are opaque across the boundary, matching the iov_iter migration precedent.
#[allow(improper_ctypes)]
unsafe extern "C" {
    fn rust_helper_ioremap_np(offset: u64, size: u64) -> *mut c_void;
    fn rust_helper_dev_to_node(dev: *mut bindings::device) -> c_int;
    fn rust_helper_dev_name(dev: *const bindings::device) -> *const c_char;
    fn rust_helper_dev_err_probe_pr(
        dev: *mut bindings::device,
        err: c_int,
        fmt: *const c_char,
        res: *const bindings::resource,
    ) -> c_int;
    fn rust_helper_devm_kasprintf_2s(
        dev: *mut bindings::device,
        gfp: bindings::gfp_t,
        s1: *const c_char,
        s2: *const c_char,
    ) -> *mut c_char;
    fn rust_helper_of_address_to_resource(
        node: *mut bindings::device_node,
        index: c_int,
        res: *mut bindings::resource,
    ) -> c_int;
    fn rust_helper_arch_phys_wc_add(base: c_ulong, size: c_ulong) -> c_int;
    fn rust_helper_arch_phys_wc_del(handle: c_int);
    fn rust_helper_arch_io_reserve_memtype_wc(start: u64, size: u64) -> c_int;
    fn rust_helper_arch_io_free_memtype_wc(start: u64, size: u64);
    fn rust_helper_ERR_PTR(err: core::ffi::c_long) -> *mut c_void;
    fn rust_helper_devm_request_mem_region(
        dev: *mut bindings::device,
        start: u64,
        n: u64,
        name: *const c_char,
    ) -> *mut bindings::resource;
    fn rust_helper_devm_release_mem_region(dev: *mut bindings::device, start: u64, n: u64);
    fn rust_helper_WARN_ON(cond: bool) -> bool;
    fn rust_helper_BUG_ON(cond: bool) -> bool;
}

/// `resource_type()` — upstream static inline, `res->flags & IORESOURCE_TYPE_BITS`.
///
/// # Safety
///
/// `res` must reference a valid `struct resource`.
unsafe fn resource_type(res: *const bindings::resource) -> c_ulong {
    // SAFETY: caller guarantees validity; read-only field access.
    unsafe { (*res).flags & bindings::IORESOURCE_TYPE_BITS as c_ulong }
}

/// `resource_size()` — upstream static inline, `res->end - res->start + 1`.
///
/// # Safety
///
/// `res` must reference a valid `struct resource`.
unsafe fn resource_size(res: *const bindings::resource) -> u64 {
    // SAFETY: caller guarantees validity; read-only field access. Upstream
    // arithmetic is wrapping in the same type width.
    unsafe { (*res).end.wrapping_sub((*res).start).wrapping_add(1) }
}

/// `IOMEM_ERR_PTR(err)` — upstream error-pointer cast; the bit pattern is
/// identical to `ERR_PTR`, only the static type differs upstream.
///
/// # Safety
///
/// Same contract as `ERR_PTR`: the result is never a valid pointer.
unsafe fn iomem_err_ptr(err: c_int) -> *mut c_void {
    // SAFETY: error-pointer arithmetic, no dereference.
    unsafe { rust_helper_ERR_PTR(err as core::ffi::c_long) }
}

/// devres release callback for ioremap-family mappings.
///
/// Upstream: non-static external linkage (declared in `linux/io.h`), not exported.
///
/// # Safety
///
/// `res` must reference a devres allocation holding one `void __iomem *`.
#[no_mangle]
pub unsafe extern "C" fn devm_ioremap_release(
    _dev: *mut bindings::device,
    res: *mut c_void,
) {
    // SAFETY: devres contract — `res` points at the stored mapping pointer.
    unsafe {
        bindings::iounmap(*(res as *mut *mut c_void));
    }
}

/// devres match callback for ioremap-family mappings (file-local upstream).
///
/// # Safety
///
/// `res`/`match_data` follow the upstream devres match contract.
unsafe extern "C" fn devm_ioremap_match(
    _dev: *mut bindings::device,
    res: *mut c_void,
    match_data: *mut c_void,
) -> c_int {
    // SAFETY: res holds one stored pointer per the devres contract.
    unsafe { (*(res as *mut *mut c_void) == match_data) as c_int }
}

/// `__devm_ioremap()` — upstream file-local worker.
///
/// # Safety
///
/// Same contract as the upstream function: `dev` must be a live device.
unsafe fn devm_ioremap_impl(
    dev: *mut bindings::device,
    offset: u64,
    size: u64,
    type_: c_int,
) -> *mut c_void {
    // SAFETY: `dev` valid per caller; all shims preserve upstream semantics.
    unsafe {
        let nid = rust_helper_dev_to_node(dev);
        let ptr = bindings::__devres_alloc_node(
            Some(devm_ioremap_release),
            core::mem::size_of::<*mut c_void>(),
            bindings::GFP_KERNEL,
            nid,
            c"devm_ioremap_release".as_ptr().cast(),
        ) as *mut *mut c_void;
        if ptr.is_null() {
            return core::ptr::null_mut();
        }

        let addr = match type_ {
            DEVM_IOREMAP => bindings::ioremap(offset, size as c_ulong),
            DEVM_IOREMAP_UC => bindings::ioremap_uc(offset, size as c_ulong),
            DEVM_IOREMAP_WC => bindings::ioremap_wc(offset, size as c_ulong),
            DEVM_IOREMAP_NP => rust_helper_ioremap_np(offset, size),
            _ => core::ptr::null_mut(),
        };

        if !addr.is_null() {
            *ptr = addr;
            bindings::devres_add(dev, ptr as *mut c_void);
        } else {
            bindings::devres_free(ptr as *mut c_void);
        }

        addr
    }
}

/// Managed `ioremap()`. Map is automatically unmapped on driver detach.
///
/// # Safety
///
/// `dev` must be a live device; upstream calling convention preserved.
#[no_mangle]
pub unsafe extern "C" fn devm_ioremap(
    dev: *mut bindings::device,
    offset: u64,
    size: u64,
) -> *mut c_void {
    // SAFETY: forwarded contract.
    unsafe { devm_ioremap_impl(dev, offset, size, DEVM_IOREMAP) }
}
kernel::export_c_symbol!(devm_ioremap);

/// Managed `ioremap_uc()`. Map is automatically unmapped on driver detach.
///
/// # Safety
///
/// `dev` must be a live device; upstream calling convention preserved.
#[no_mangle]
pub unsafe extern "C" fn devm_ioremap_uc(
    dev: *mut bindings::device,
    offset: u64,
    size: u64,
) -> *mut c_void {
    // SAFETY: forwarded contract.
    unsafe { devm_ioremap_impl(dev, offset, size, DEVM_IOREMAP_UC) }
}
kernel::export_c_symbol_gpl!(devm_ioremap_uc);

/// Managed `ioremap_wc()`. Map is automatically unmapped on driver detach.
///
/// # Safety
///
/// `dev` must be a live device; upstream calling convention preserved.
#[no_mangle]
pub unsafe extern "C" fn devm_ioremap_wc(
    dev: *mut bindings::device,
    offset: u64,
    size: u64,
) -> *mut c_void {
    // SAFETY: forwarded contract.
    unsafe { devm_ioremap_impl(dev, offset, size, DEVM_IOREMAP_WC) }
}
kernel::export_c_symbol!(devm_ioremap_wc);

/// Managed `iounmap()`. `addr` must have been mapped using `devm_ioremap*()`.
///
/// # Safety
///
/// `dev` must be a live device; upstream calling convention preserved.
#[no_mangle]
pub unsafe extern "C" fn devm_iounmap(dev: *mut bindings::device, addr: *mut c_void) {
    // SAFETY: forwarded contract; WARN_ON evaluates its condition in all
    // configs, so devres_release is always invoked exactly as upstream.
    unsafe {
        rust_helper_WARN_ON(
            bindings::devres_release(
                dev,
                Some(devm_ioremap_release),
                Some(devm_ioremap_match),
                addr,
            ) != 0,
        );
    }
}
kernel::export_c_symbol!(devm_iounmap);

/// `__devm_ioremap_resource()` — upstream file-local worker.
///
/// # Safety
///
/// `dev` must be a live device; `res` a valid resource or NULL per upstream.
unsafe fn devm_ioremap_resource_impl(
    dev: *mut bindings::device,
    res: *const bindings::resource,
    mut type_: c_int,
) -> *mut c_void {
    // SAFETY: forwarded contract.
    unsafe {
        rust_helper_BUG_ON(dev.is_null());

        if res.is_null() || resource_type(res) != bindings::IORESOURCE_MEM as c_ulong {
            let ret = rust_helper_dev_err_probe_pr(
                dev,
                -(bindings::EINVAL as c_int),
                c"invalid resource %pR\n".as_ptr().cast(),
                res,
            );
            return iomem_err_ptr(ret);
        }

        if type_ == DEVM_IOREMAP && (*res).flags & bindings::IORESOURCE_MEM_NONPOSTED as c_ulong != 0
        {
            type_ = DEVM_IOREMAP_NP;
        }

        let size = resource_size(res);

        let pretty_name = if !(*res).name.is_null() {
            rust_helper_devm_kasprintf_2s(
                dev,
                bindings::GFP_KERNEL,
                rust_helper_dev_name(dev),
                (*res).name,
            )
        } else {
            bindings::devm_kstrdup(dev, rust_helper_dev_name(dev), bindings::GFP_KERNEL)
        };
        if pretty_name.is_null() {
            let ret = rust_helper_dev_err_probe_pr(
                dev,
                -(bindings::ENOMEM as c_int),
                c"can't generate pretty name for resource %pR\n".as_ptr().cast(),
                res,
            );
            return iomem_err_ptr(ret);
        }

        if rust_helper_devm_request_mem_region(dev, (*res).start, size, pretty_name).is_null() {
            let ret = rust_helper_dev_err_probe_pr(
                dev,
                -(bindings::EBUSY as c_int),
                c"can't request region for resource %pR\n".as_ptr().cast(),
                res,
            );
            return iomem_err_ptr(ret);
        }

        let dest_ptr = devm_ioremap_impl(dev, (*res).start, size, type_);
        if dest_ptr.is_null() {
            rust_helper_devm_release_mem_region(dev, (*res).start, size);
            let ret = rust_helper_dev_err_probe_pr(
                dev,
                -(bindings::ENOMEM as c_int),
                c"ioremap failed for resource %pR\n".as_ptr().cast(),
                res,
            );
            return iomem_err_ptr(ret);
        }

        dest_ptr
    }
}

/// `devm_ioremap_resource()` — check, request region, and ioremap resource.
///
/// # Safety
///
/// `dev` must be a live device; upstream calling convention preserved.
#[no_mangle]
pub unsafe extern "C" fn devm_ioremap_resource(
    dev: *mut bindings::device,
    res: *const bindings::resource,
) -> *mut c_void {
    // SAFETY: forwarded contract.
    unsafe { devm_ioremap_resource_impl(dev, res, DEVM_IOREMAP) }
}
kernel::export_c_symbol!(devm_ioremap_resource);

/// Write-combined variant of `devm_ioremap_resource()`.
///
/// # Safety
///
/// `dev` must be a live device; upstream calling convention preserved.
#[no_mangle]
pub unsafe extern "C" fn devm_ioremap_resource_wc(
    dev: *mut bindings::device,
    res: *const bindings::resource,
) -> *mut c_void {
    // SAFETY: forwarded contract.
    unsafe { devm_ioremap_resource_impl(dev, res, DEVM_IOREMAP_WC) }
}
kernel::export_c_symbol!(devm_ioremap_resource_wc);

/// `devm_of_iomap` — managed resource+map for a device-tree node.
///
/// # Safety
///
/// `dev`/`node` must be live objects; upstream calling convention preserved.
#[no_mangle]
pub unsafe extern "C" fn devm_of_iomap(
    dev: *mut bindings::device,
    node: *mut bindings::device_node,
    index: c_int,
    size: *mut u64,
) -> *mut c_void {
    // SAFETY: forwarded contract.
    unsafe {
        let mut res: bindings::resource = Default::default();

        if rust_helper_of_address_to_resource(node, index, &mut res) != 0 {
            return iomem_err_ptr(-(bindings::EINVAL as c_int));
        }
        if !size.is_null() {
            *size = resource_size(&res);
        }
        devm_ioremap_resource(dev, &res)
    }
}
kernel::export_c_symbol!(devm_of_iomap);

#[cfg(CONFIG_HAS_IOPORT_MAP = "y")]
mod ioport {
    use super::*;

    /// devres release callback for ioport mappings (file-local upstream).
    ///
    /// # Safety
    ///
    /// `res` must reference a devres allocation holding one `void __iomem *`.
    pub(super) unsafe extern "C" fn devm_ioport_map_release(
        _dev: *mut bindings::device,
        res: *mut c_void,
    ) {
        // SAFETY: devres contract.
        unsafe {
            bindings::ioport_unmap(*(res as *mut *mut c_void));
        }
    }

    /// devres match callback for ioport mappings (file-local upstream).
    ///
    /// # Safety
    ///
    /// `res`/`match_data` follow the upstream devres match contract.
    pub(super) unsafe extern "C" fn devm_ioport_map_match(
        _dev: *mut bindings::device,
        res: *mut c_void,
        match_data: *mut c_void,
    ) -> c_int {
        // SAFETY: devres contract.
        unsafe { (*(res as *mut *mut c_void) == match_data) as c_int }
    }
}

/// Managed `ioport_map()`. Map is automatically unmapped on driver detach.
///
/// # Safety
///
/// `dev` must be a live device; upstream calling convention preserved.
#[cfg(CONFIG_HAS_IOPORT_MAP = "y")]
#[no_mangle]
pub unsafe extern "C" fn devm_ioport_map(
    dev: *mut bindings::device,
    port: c_ulong,
    nr: u32,
) -> *mut c_void {
    // SAFETY: forwarded contract.
    unsafe {
        let nid = rust_helper_dev_to_node(dev);
        let ptr = bindings::__devres_alloc_node(
            Some(ioport::devm_ioport_map_release),
            core::mem::size_of::<*mut c_void>(),
            bindings::GFP_KERNEL,
            nid,
            c"devm_ioport_map_release".as_ptr().cast(),
        ) as *mut *mut c_void;
        if ptr.is_null() {
            return core::ptr::null_mut();
        }

        let addr = bindings::ioport_map(port, nr);
        if !addr.is_null() {
            *ptr = addr;
            bindings::devres_add(dev, ptr as *mut c_void);
        } else {
            bindings::devres_free(ptr as *mut c_void);
        }

        addr
    }
}
#[cfg(CONFIG_HAS_IOPORT_MAP = "y")]
kernel::export_c_symbol!(devm_ioport_map);

/// Managed `ioport_unmap()`. `addr` must have been mapped using `devm_ioport_map()`.
///
/// # Safety
///
/// `dev` must be a live device; upstream calling convention preserved.
#[cfg(CONFIG_HAS_IOPORT_MAP = "y")]
#[no_mangle]
pub unsafe extern "C" fn devm_ioport_unmap(dev: *mut bindings::device, addr: *mut c_void) {
    // SAFETY: forwarded contract; WARN_ON condition always evaluated.
    unsafe {
        rust_helper_WARN_ON(
            bindings::devres_release(
                dev,
                Some(ioport::devm_ioport_map_release),
                Some(ioport::devm_ioport_map_match),
                addr,
            ) != 0,
        );
    }
}
#[cfg(CONFIG_HAS_IOPORT_MAP = "y")]
kernel::export_c_symbol!(devm_ioport_unmap);

/// devres release callback for WC memtype handles (file-local upstream).
///
/// # Safety
///
/// `res` must reference a devres allocation holding one `int` handle.
unsafe extern "C" fn devm_arch_phys_ac_add_release(
    _dev: *mut bindings::device,
    res: *mut c_void,
) {
    // SAFETY: devres contract.
    unsafe {
        rust_helper_arch_phys_wc_del(*(res as *mut c_int));
    }
}

/// Managed `arch_phys_wc_add()` — adds a WC MTRR with devres release.
///
/// # Safety
///
/// `dev` must be a live device; upstream calling convention preserved.
#[no_mangle]
pub unsafe extern "C" fn devm_arch_phys_wc_add(
    dev: *mut bindings::device,
    base: c_ulong,
    size: c_ulong,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe {
        let nid = rust_helper_dev_to_node(dev);
        let mtrr = bindings::__devres_alloc_node(
            Some(devm_arch_phys_ac_add_release),
            core::mem::size_of::<c_int>(),
            bindings::GFP_KERNEL,
            nid,
            c"devm_arch_phys_ac_add_release".as_ptr().cast(),
        ) as *mut c_int;
        if mtrr.is_null() {
            return -(bindings::ENOMEM as c_int);
        }

        let ret = rust_helper_arch_phys_wc_add(base, size);
        if ret < 0 {
            bindings::devres_free(mtrr as *mut c_void);
            return ret;
        }

        *mtrr = ret;
        bindings::devres_add(dev, mtrr as *mut c_void);

        ret
    }
}
kernel::export_c_symbol!(devm_arch_phys_wc_add);

/// `struct arch_io_reserve_memtype_wc_devres` — upstream devres payload.
#[repr(C)]
struct ArchIoReserveMemtypeWcDevres {
    start: u64,
    size: u64,
}

/// devres release callback for WC memtype reservations (file-local upstream).
///
/// # Safety
///
/// `res` must reference a devres allocation holding the payload struct.
unsafe extern "C" fn devm_arch_io_free_memtype_wc_release(
    _dev: *mut bindings::device,
    res: *mut c_void,
) {
    // SAFETY: devres contract.
    unsafe {
        let this = res as *const ArchIoReserveMemtypeWcDevres;
        rust_helper_arch_io_free_memtype_wc((*this).start, (*this).size);
    }
}

/// Managed `arch_io_reserve_memtype_wc()` — reserves WC memtype with devres release.
///
/// # Safety
///
/// `dev` must be a live device; upstream calling convention preserved.
#[no_mangle]
pub unsafe extern "C" fn devm_arch_io_reserve_memtype_wc(
    dev: *mut bindings::device,
    start: u64,
    size: u64,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe {
        let nid = rust_helper_dev_to_node(dev);
        let dr = bindings::__devres_alloc_node(
            Some(devm_arch_io_free_memtype_wc_release),
            core::mem::size_of::<ArchIoReserveMemtypeWcDevres>(),
            bindings::GFP_KERNEL,
            nid,
            c"devm_arch_io_free_memtype_wc_release".as_ptr().cast(),
        ) as *mut ArchIoReserveMemtypeWcDevres;
        if dr.is_null() {
            return -(bindings::ENOMEM as c_int);
        }

        let ret = rust_helper_arch_io_reserve_memtype_wc(start, size);
        if ret < 0 {
            bindings::devres_free(dr as *mut c_void);
            return ret;
        }

        (*dr).start = start;
        (*dr).size = size;
        bindings::devres_add(dev, dr as *mut c_void);

        ret
    }
}
kernel::export_c_symbol!(devm_arch_io_reserve_memtype_wc);
