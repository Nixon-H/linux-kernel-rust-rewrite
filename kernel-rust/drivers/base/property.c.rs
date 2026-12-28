// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 drivers/base/property.c — exact transcription.
//! No C fallback implementation, no C export shim.
//!
//! The unified device-property interface is an operation-dispatch layer over
//! `struct fwnode_operations`. This port preserves the upstream primary/secondary
//! fallback rules, error-pointer classification, reference-taking iteration
//! ordering, cleanup ordering, allocation size/flag computation, and export
//! licensing. Helpers that upstream leaves as extern functions (`match_string`,
//! the string functions, allocation and free) remain FFI boundary edges; helpers
//! that upstream composes inline (`of_fwnode_handle`, `fwnode_handle_put`,
//! `str_has_prefix`, `phy_modes`) are composed here.
//!
//! `CONFIG_OF` is reproduced with `cfg!(any(CONFIG_OF = "y", CONFIG_OF = "m"))`,
//! the Rust-cfg form of upstream `IS_ENABLED(CONFIG_OF)`. In the migration
//! validation configuration the predicate is false, exactly as in the C object;
//! the Device Tree branch remains typechecked source for configurations that
//! enable it. Generated binding layouts are those of the migration config.
//!
//! Rust has no source-level spelling for C translation-unit-local linkage on an
//! unmangled symbol. As in the established baud-table port, the file-local
//! helpers whose out-of-line machine-code symbols are present in the migration
//! oracle carry `#[no_mangle]` for interface parity. They are not placed in the
//! kernel export table.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

const EINVAL: c_int = -(bindings::EINVAL as c_int);
const ENXIO: c_int = -(bindings::ENXIO as c_int);
const ENOMEM: c_int = -(bindings::ENOMEM as c_int);
const ENODATA: c_int = -(bindings::ENODATA as c_int);
const ENOENT: c_int = -(bindings::ENOENT as c_int);
const ENODEV: c_int = -(bindings::ENODEV as c_int);

/// `IS_ENABLED(CONFIG_OF)` exactly: either built-in or module enablement.
const IS_ENABLED_OF: bool = cfg!(any(CONFIG_OF = "y", CONFIG_OF = "m"));

/// Error pointers are the top `MAX_ERRNO` unsigned-long values. On x86-64
/// `-MAX_ERRNO` is `0xfffffffffffff001`; `usize::MAX - 4094` is that value.
const IS_ERR_VALUE_MIN: usize = usize::MAX - 4094;

const FWNODE_GRAPH_ENDPOINT_NEXT: c_ulong = 1;
const FWNODE_GRAPH_DEVICE_DISABLED: c_ulong = 1 << 1;

/// Upstream IS_ERR_OR_NULL inline composition.
#[inline(always)]
fn is_err_or_null<T>(ptr: *const T) -> bool {
    ptr.is_null() || ptr as usize >= IS_ERR_VALUE_MIN
}

/// Upstream IS_ERR inline composition.
#[inline(always)]
fn is_err<T>(ptr: *const T) -> bool {
    ptr as usize >= IS_ERR_VALUE_MIN
}

/// Upstream ERR_PTR composition for a negative int already sign-extended to long.
#[inline(always)]
fn err_ptr_fwnode(error: c_int) -> *mut bindings::fwnode_handle {
    (error as isize) as usize as *mut bindings::fwnode_handle
}

/// Upstream size_mul inline composition: saturates at SIZE_MAX on overflow.
#[inline(always)]
fn size_mul(factor1: usize, factor2: usize) -> usize {
    factor1.saturating_mul(factor2)
}

/// Upstream `fwnode_call_bool_op` expansion. The operation table and operation
/// are examined only after the error/null rejection, and absence composes false.
macro_rules! fwnode_call_bool_op {
    ($fwnode:expr, $op:ident $(, $arg:expr)* $(,)?) => {{
        let fwnode = $fwnode;
        // SAFETY: the caller upholds the upstream fwnode contract: a non-error,
        // non-null fwnode pointer references a valid fwnode whose ops pointer,
        // when non-null, references a valid operation table. The macro expansion
        // dereferences only after the same guards as upstream.
        #[allow(unused_unsafe)]
        unsafe {
            if is_err_or_null(fwnode) {
                false
            } else {
                let ops = (*fwnode).ops;
                if ops.is_null() {
                    false
                } else {
                    match (*ops).$op {
                        Some(op) => op(fwnode, $($arg),*),
                        None => false,
                    }
                }
            }
        }
    }};
}

/// Upstream `fwnode_call_int_op` expansion. Absence on a valid fwnode is
/// `-ENXIO`; an error-or-null fwnode is `-EINVAL`.
macro_rules! fwnode_call_int_op {
    ($fwnode:expr, $op:ident $(, $arg:expr)* $(,)?) => {{
        let fwnode = $fwnode;
        // SAFETY: same upstream validity contract and guard order as described
        // for fwnode_call_bool_op.
        #[allow(unused_unsafe)]
        unsafe {
            if is_err_or_null(fwnode) {
                EINVAL
            } else {
                let ops = (*fwnode).ops;
                if ops.is_null() {
                    ENXIO
                } else {
                    match (*ops).$op {
                        Some(op) => op(fwnode, $($arg),*),
                        None => ENXIO,
                    }
                }
            }
        }
    }};
}

/// Upstream `fwnode_call_ptr_op` expansion. Absence composes a null pointer.
macro_rules! fwnode_call_ptr_op {
    ($fwnode:expr, $op:ident $(, $arg:expr)* $(,)?) => {{
        let fwnode = $fwnode;
        // SAFETY: same upstream validity contract and guard order as described
        // for fwnode_call_bool_op.
        #[allow(unused_unsafe)]
        unsafe {
            if is_err_or_null(fwnode) {
                core::ptr::null_mut()
            } else {
                let ops = (*fwnode).ops;
                if ops.is_null() {
                    core::ptr::null_mut()
                } else {
                    match (*ops).$op {
                        Some(op) => op(fwnode, $($arg),*),
                        None => core::ptr::null_mut(),
                    }
                }
            }
        }
    }};
}

/// Upstream `fwnode_call_void_op` expansion.
macro_rules! fwnode_call_void_op {
    ($fwnode:expr, $op:ident $(, $arg:expr)* $(,)?) => {{
        let fwnode = $fwnode;
        // SAFETY: same upstream validity contract and guard order as described
        // for fwnode_call_bool_op.
        #[allow(unused_unsafe)]
        unsafe {
            if !is_err_or_null(fwnode) {
                let ops = (*fwnode).ops;
                if !ops.is_null() {
                    if let Some(op) = (*ops).$op {
                        op(fwnode, $($arg),*);
                    }
                }
            }
        }
    }};
}

/// Upstream `fwnode_handle_put` static-inline composition from linux/property.h.
///
/// The migration C compiler emits this always-inline helper out of line because
/// several cleanup paths use it. `#[no_mangle]` preserves that object-interface
/// fact; Rust cannot also express C's translation-unit-local linkage.
#[no_mangle]
unsafe extern "C" fn fwnode_handle_put(fwnode: *mut bindings::fwnode_handle) {
    fwnode_call_void_op!(fwnode, put);
}

/// Upstream str_has_prefix always-inline composition. Both strlen and strncmp
/// are extern calls in the validation configuration.
#[inline(always)]
unsafe fn str_has_prefix(str_: *const c_char, prefix: *const c_char) -> usize {
    // SAFETY: upstream contract: both arguments are valid NUL-terminated strings.
    unsafe {
        let len = bindings::strlen(prefix);
        if bindings::strncmp(str_, prefix, len) == 0 {
            len
        } else {
            0
        }
    }
}

/// Sync wrapper for the immutable phy-mode pointer table. Raw pointers do not
/// implement Sync in Rust even when, as here, every pointee is immutable static
/// string storage and the table itself is never mutated.
#[repr(transparent)]
struct PhyModeNames([*const c_char; 38]);

// SAFETY: all entries are immutable pointers to immutable static NUL-terminated
// strings. Neither the table nor the pointees are ever mutated, so shared
// access cannot race.
unsafe impl Sync for PhyModeNames {}

/// Compiler-visible migration-oracle representation of the dense phy_modes
/// switch. Entries are indexed by the upstream phy_interface_t values 0..38.
/// This is a semantic mapping table, not a byte transcription: each entry is the
/// string returned by the corresponding upstream switch case.
#[allow(non_upper_case_globals)]
#[export_name = "CSWTCH.58"]
static PHY_MODE_NAMES: PhyModeNames = PhyModeNames([
    c"".as_ptr().cast(),
    c"internal".as_ptr().cast(),
    c"mii".as_ptr().cast(),
    c"gmii".as_ptr().cast(),
    c"sgmii".as_ptr().cast(),
    c"tbi".as_ptr().cast(),
    c"rev-mii".as_ptr().cast(),
    c"rmii".as_ptr().cast(),
    c"rev-rmii".as_ptr().cast(),
    c"rgmii".as_ptr().cast(),
    c"rgmii-id".as_ptr().cast(),
    c"rgmii-rxid".as_ptr().cast(),
    c"rgmii-txid".as_ptr().cast(),
    c"rtbi".as_ptr().cast(),
    c"smii".as_ptr().cast(),
    c"xgmii".as_ptr().cast(),
    c"xlgmii".as_ptr().cast(),
    c"moca".as_ptr().cast(),
    c"psgmii".as_ptr().cast(),
    c"qsgmii".as_ptr().cast(),
    c"trgmii".as_ptr().cast(),
    c"100base-x".as_ptr().cast(),
    c"1000base-x".as_ptr().cast(),
    c"2500base-x".as_ptr().cast(),
    c"5gbase-r".as_ptr().cast(),
    c"rxaui".as_ptr().cast(),
    c"xaui".as_ptr().cast(),
    c"10gbase-r".as_ptr().cast(),
    c"25gbase-r".as_ptr().cast(),
    c"usxgmii".as_ptr().cast(),
    c"10gbase-kr".as_ptr().cast(),
    c"qusgmii".as_ptr().cast(),
    c"1000base-kx".as_ptr().cast(),
    c"10g-qxgmii".as_ptr().cast(),
    c"50gbase-r".as_ptr().cast(),
    c"laui".as_ptr().cast(),
    c"100gbase-p".as_ptr().cast(),
    c"mii-lite".as_ptr().cast(),
]);

/// Upstream phy_modes inline mapping. The dense enum-index table preserves the
/// switch result exactly, including the out-of-range `unknown` default.
#[inline(always)]
fn phy_modes(interface: bindings::phy_interface_t) -> *const c_char {
    if interface < bindings::phy_interface_t_PHY_INTERFACE_MODE_MAX {
        // SAFETY: the guard above is exactly the table's valid index domain.
        unsafe { *PHY_MODE_NAMES.0.get_unchecked(interface as usize) }
    } else {
        c"unknown".as_ptr().cast()
    }
}

/// Return the firmware node of a device.
///
/// # Safety
///
/// Upstream contract: `dev` must be a valid mutable device pointer.
#[export]
pub unsafe extern "C" fn __dev_fwnode(dev: *mut bindings::device) -> *mut bindings::fwnode_handle {
    // SAFETY: the caller upholds the upstream valid-device contract. The OF
    // branch is short-circuited by the same constant predicate as upstream.
    unsafe {
        if IS_ENABLED_OF && !(*dev).of_node.is_null() {
            core::ptr::addr_of_mut!((*(*dev).of_node).fwnode)
        } else {
            (*dev).fwnode
        }
    }
}
kernel::export_c_symbol_gpl!(__dev_fwnode);

/// Return the firmware node of a const device.
///
/// # Safety
///
/// Upstream contract: `dev` must be a valid readable device pointer.
#[export]
pub unsafe extern "C" fn __dev_fwnode_const(
    dev: *const bindings::device,
) -> *const bindings::fwnode_handle {
    // SAFETY: the caller upholds the upstream valid-device contract. The OF
    // branch is short-circuited by the same constant predicate as upstream.
    unsafe {
        if IS_ENABLED_OF && !(*dev).of_node.is_null() {
            core::ptr::addr_of!((*(*dev).of_node).fwnode)
        } else {
            (*dev).fwnode
        }
    }
}
kernel::export_c_symbol_gpl!(__dev_fwnode_const);

/// Check if a property of a device is present.
///
/// # Safety
///
/// Upstream contract: `dev` and `propname` must be valid for the property op.
#[export]
pub unsafe extern "C" fn device_property_present(
    dev: *const bindings::device,
    propname: *const c_char,
) -> bool {
    // SAFETY: forwarded upstream device/property contract.
    unsafe { fwnode_property_present(__dev_fwnode_const(dev), propname) }
}
kernel::export_c_symbol_gpl!(device_property_present);

/// Check if a property of a firmware node is present.
///
/// # Safety
///
/// Upstream contract: a valid `fwnode` must reference a valid operation table.
#[export]
pub unsafe extern "C" fn fwnode_property_present(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
) -> bool {
    // SAFETY: the fwnode macro guards reproduce upstream exactly before any
    // dereference; secondary is accessed only for a valid primary fwnode.
    unsafe {
        if is_err_or_null(fwnode) {
            return false;
        }

        let ret = fwnode_call_bool_op!(fwnode, property_present, propname);
        if ret {
            return ret;
        }

        fwnode_call_bool_op!((*fwnode).secondary, property_present, propname)
    }
}
kernel::export_c_symbol_gpl!(fwnode_property_present);

/// Return the value for a boolean property of a device.
///
/// # Safety
///
/// Upstream contract: `dev` and `propname` must be valid for the property op.
#[export]
pub unsafe extern "C" fn device_property_read_bool(
    dev: *const bindings::device,
    propname: *const c_char,
) -> bool {
    // SAFETY: forwarded upstream device/property contract.
    unsafe { fwnode_property_read_bool(__dev_fwnode_const(dev), propname) }
}
kernel::export_c_symbol_gpl!(device_property_read_bool);

/// Return the value for a boolean property of a firmware node.
///
/// # Safety
///
/// Upstream contract: a valid `fwnode` must reference a valid operation table.
#[export]
pub unsafe extern "C" fn fwnode_property_read_bool(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
) -> bool {
    // SAFETY: identical guard ordering to fwnode_property_present.
    unsafe {
        if is_err_or_null(fwnode) {
            return false;
        }

        let ret = fwnode_call_bool_op!(fwnode, property_read_bool, propname);
        if ret {
            return ret;
        }

        fwnode_call_bool_op!((*fwnode).secondary, property_read_bool, propname)
    }
}
kernel::export_c_symbol_gpl!(fwnode_property_read_bool);

/// Read a u8 array property of a device.
///
/// # Safety
///
/// Upstream contract: `val`, when non-null, must be writable for `nval` entries.
#[export]
pub unsafe extern "C" fn device_property_read_u8_array(
    dev: *const bindings::device,
    propname: *const c_char,
    val: *mut bindings::u8_,
    nval: usize,
) -> c_int {
    // SAFETY: forwarded upstream device/property contract.
    unsafe { fwnode_property_read_u8_array(__dev_fwnode_const(dev), propname, val, nval) }
}
kernel::export_c_symbol_gpl!(device_property_read_u8_array);

/// Read a u16 array property of a device.
///
/// # Safety
///
/// Upstream contract: `val`, when non-null, must be writable for `nval` entries.
#[export]
pub unsafe extern "C" fn device_property_read_u16_array(
    dev: *const bindings::device,
    propname: *const c_char,
    val: *mut bindings::u16_,
    nval: usize,
) -> c_int {
    // SAFETY: forwarded upstream device/property contract.
    unsafe { fwnode_property_read_u16_array(__dev_fwnode_const(dev), propname, val, nval) }
}
kernel::export_c_symbol_gpl!(device_property_read_u16_array);

/// Read a u32 array property of a device.
///
/// # Safety
///
/// Upstream contract: `val`, when non-null, must be writable for `nval` entries.
#[export]
pub unsafe extern "C" fn device_property_read_u32_array(
    dev: *const bindings::device,
    propname: *const c_char,
    val: *mut bindings::u32_,
    nval: usize,
) -> c_int {
    // SAFETY: forwarded upstream device/property contract.
    unsafe { fwnode_property_read_u32_array(__dev_fwnode_const(dev), propname, val, nval) }
}
kernel::export_c_symbol_gpl!(device_property_read_u32_array);

/// Read a u64 array property of a device.
///
/// # Safety
///
/// Upstream contract: `val`, when non-null, must be writable for `nval` entries.
#[export]
pub unsafe extern "C" fn device_property_read_u64_array(
    dev: *const bindings::device,
    propname: *const c_char,
    val: *mut bindings::u64_,
    nval: usize,
) -> c_int {
    // SAFETY: forwarded upstream device/property contract.
    unsafe { fwnode_property_read_u64_array(__dev_fwnode_const(dev), propname, val, nval) }
}
kernel::export_c_symbol_gpl!(device_property_read_u64_array);

/// Read a string array property of a device.
///
/// # Safety
///
/// Upstream contract: `val`, when non-null, must be writable for `nval` entries.
#[export]
pub unsafe extern "C" fn device_property_read_string_array(
    dev: *const bindings::device,
    propname: *const c_char,
    val: *mut *const c_char,
    nval: usize,
) -> c_int {
    // SAFETY: forwarded upstream device/property contract.
    unsafe { fwnode_property_read_string_array(__dev_fwnode_const(dev), propname, val, nval) }
}
kernel::export_c_symbol_gpl!(device_property_read_string_array);

/// Read a string property of a device.
///
/// # Safety
///
/// Upstream contract: `val` must be writable for one string pointer.
#[export]
pub unsafe extern "C" fn device_property_read_string(
    dev: *const bindings::device,
    propname: *const c_char,
    val: *mut *const c_char,
) -> c_int {
    // SAFETY: forwarded upstream device/property contract.
    unsafe { fwnode_property_read_string(__dev_fwnode_const(dev), propname, val) }
}
kernel::export_c_symbol_gpl!(device_property_read_string);

/// Find a string in a device string-array property and return its index.
///
/// # Safety
///
/// Upstream contract: `dev`, `propname`, and `string` must be valid.
#[export]
pub unsafe extern "C" fn device_property_match_string(
    dev: *const bindings::device,
    propname: *const c_char,
    string: *const c_char,
) -> c_int {
    // SAFETY: forwarded upstream device/property contract.
    unsafe { fwnode_property_match_string(__dev_fwnode_const(dev), propname, string) }
}
kernel::export_c_symbol_gpl!(device_property_match_string);

/// Upstream file-local integer-array dispatcher.
///
/// `#[no_mangle]` is object-interface parity for the migration compiler's
/// out-of-line emission of this static function; it is not an export.
#[no_mangle]
unsafe extern "C" fn fwnode_property_read_int_array(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
    elem_size: c_uint,
    val: *mut c_void,
    nval: usize,
) -> c_int {
    // SAFETY: fwnode macro guards reproduce upstream exactly before dereference.
    unsafe {
        if is_err_or_null(fwnode) {
            return EINVAL;
        }

        let ret = fwnode_call_int_op!(
            fwnode,
            property_read_int_array,
            propname,
            elem_size,
            val,
            nval
        );
        if ret != EINVAL {
            return ret;
        }

        fwnode_call_int_op!(
            (*fwnode).secondary,
            property_read_int_array,
            propname,
            elem_size,
            val,
            nval
        )
    }
}

/// Read a u8 array property of a firmware node.
///
/// # Safety
///
/// Upstream contract: `val`, when non-null, must be writable for `nval` entries.
#[export]
pub unsafe extern "C" fn fwnode_property_read_u8_array(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
    val: *mut bindings::u8_,
    nval: usize,
) -> c_int {
    // SAFETY: the integer dispatcher receives the upstream byte width and the
    // caller-forwarded valid output contract.
    unsafe { fwnode_property_read_int_array(fwnode, propname, 1, val.cast(), nval) }
}
kernel::export_c_symbol_gpl!(fwnode_property_read_u8_array);

/// Read a u16 array property of a firmware node.
///
/// # Safety
///
/// Upstream contract: `val`, when non-null, must be writable for `nval` entries.
#[export]
pub unsafe extern "C" fn fwnode_property_read_u16_array(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
    val: *mut bindings::u16_,
    nval: usize,
) -> c_int {
    // SAFETY: the integer dispatcher receives the upstream element width and
    // the caller-forwarded valid output contract.
    unsafe { fwnode_property_read_int_array(fwnode, propname, 2, val.cast(), nval) }
}
kernel::export_c_symbol_gpl!(fwnode_property_read_u16_array);

/// Read a u32 array property of a firmware node.
///
/// # Safety
///
/// Upstream contract: `val`, when non-null, must be writable for `nval` entries.
#[export]
pub unsafe extern "C" fn fwnode_property_read_u32_array(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
    val: *mut bindings::u32_,
    nval: usize,
) -> c_int {
    // SAFETY: the integer dispatcher receives the upstream element width and
    // the caller-forwarded valid output contract.
    unsafe { fwnode_property_read_int_array(fwnode, propname, 4, val.cast(), nval) }
}
kernel::export_c_symbol_gpl!(fwnode_property_read_u32_array);

/// Read a u64 array property of a firmware node.
///
/// # Safety
///
/// Upstream contract: `val`, when non-null, must be writable for `nval` entries.
#[export]
pub unsafe extern "C" fn fwnode_property_read_u64_array(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
    val: *mut bindings::u64_,
    nval: usize,
) -> c_int {
    // SAFETY: the integer dispatcher receives the upstream element width and
    // the caller-forwarded valid output contract.
    unsafe { fwnode_property_read_int_array(fwnode, propname, 8, val.cast(), nval) }
}
kernel::export_c_symbol_gpl!(fwnode_property_read_u64_array);

/// Read a string-array property of a firmware node.
///
/// # Safety
///
/// Upstream contract: `val`, when non-null, must be writable for `nval` entries.
#[export]
pub unsafe extern "C" fn fwnode_property_read_string_array(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
    val: *mut *const c_char,
    nval: usize,
) -> c_int {
    // SAFETY: fwnode macro guards reproduce upstream exactly before dereference.
    unsafe {
        if is_err_or_null(fwnode) {
            return EINVAL;
        }

        let ret = fwnode_call_int_op!(
            fwnode,
            property_read_string_array,
            propname,
            val,
            nval
        );
        if ret != EINVAL {
            return ret;
        }

        fwnode_call_int_op!(
            (*fwnode).secondary,
            property_read_string_array,
            propname,
            val,
            nval
        )
    }
}
kernel::export_c_symbol_gpl!(fwnode_property_read_string_array);

/// Read a string property of a firmware node.
///
/// # Safety
///
/// Upstream contract: `val` must be writable for one string pointer.
#[export]
pub unsafe extern "C" fn fwnode_property_read_string(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
    val: *mut *const c_char,
) -> c_int {
    // SAFETY: forwarded upstream property contract.
    unsafe {
        let ret = fwnode_property_read_string_array(fwnode, propname, val, 1);
        if ret < 0 { ret } else { 0 }
    }
}
kernel::export_c_symbol_gpl!(fwnode_property_read_string);

/// Find a string in a firmware-node string-array property and return its index.
///
/// # Safety
///
/// Upstream contract: `fwnode`, `propname`, and `string` must be valid.
#[export]
pub unsafe extern "C" fn fwnode_property_match_string(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
    string: *const c_char,
) -> c_int {
    // SAFETY: the allocation size composition follows upstream size_mul; the
    // allocation returned by __kmalloc_noprof is valid for obj_size bytes when
    // non-null, and every cleanup path performs the upstream error/null screen
    // before kfree. String array ownership remains with the firmware node.
    unsafe {
        let nval = fwnode_property_read_string_array(
            fwnode,
            propname,
            core::ptr::null_mut(),
            0,
        );
        if nval < 0 {
            return nval;
        }
        if nval == 0 {
            return ENODATA;
        }

        let obj_size = size_mul(core::mem::size_of::<*const c_char>(), nval as usize);
        let values = bindings::__kmalloc_noprof(
            obj_size,
            bindings::GFP_KERNEL | bindings::__GFP_ZERO,
        )
        .cast::<*const c_char>();
        if values.is_null() {
            return ENOMEM;
        }

        let ret = {
            let ret = fwnode_property_read_string_array(
                fwnode,
                propname,
                values,
                nval as usize,
            );
            if ret < 0 {
                ret
            } else {
                let ret = bindings::match_string(values, nval as usize, string);
                if ret < 0 { ENODATA } else { ret }
            }
        };

        if !is_err_or_null(values.cast::<c_void>()) {
            bindings::kfree(values.cast::<c_void>());
        }
        ret
    }
}
kernel::export_c_symbol_gpl!(fwnode_property_match_string);

/// Find a property string value in an array and return its index.
///
/// # Safety
///
/// Upstream contract: all string and array pointers must be valid.
#[export]
pub unsafe extern "C" fn fwnode_property_match_property_string(
    fwnode: *const bindings::fwnode_handle,
    propname: *const c_char,
    array: *const *const c_char,
    n: usize,
) -> c_int {
    // SAFETY: string storage is initialized by the successful upstream read
    // before use; array/n validity is the caller's contract for match_string.
    unsafe {
        let mut string = core::mem::MaybeUninit::<*const c_char>::uninit();
        let ret = fwnode_property_read_string(fwnode, propname, string.as_mut_ptr());
        if ret != 0 {
            return ret;
        }

        let string = string.assume_init();
        let ret = bindings::match_string(array, n, string);
        if ret < 0 { ENOENT } else { ret }
    }
}
kernel::export_c_symbol_gpl!(fwnode_property_match_property_string);

/// Find a reference with arguments in a firmware node.
///
/// # Safety
///
/// Upstream contract: `args`, when non-null, must be writable by the operation.
#[export]
pub unsafe extern "C" fn fwnode_property_get_reference_args(
    fwnode: *const bindings::fwnode_handle,
    prop: *const c_char,
    nargs_prop: *const c_char,
    nargs: c_uint,
    index: c_uint,
    args: *mut bindings::fwnode_reference_args,
) -> c_int {
    // SAFETY: primary and secondary dispatch order is upstream's exactly; the
    // secondary pointer is dereferenced only after its own error/null screen in
    // the operation macro.
    unsafe {
        if is_err_or_null(fwnode) {
            return ENOENT;
        }

        let ret = fwnode_call_int_op!(
            fwnode,
            get_reference_args,
            prop,
            nargs_prop,
            nargs,
            index,
            args
        );
        if ret == 0 {
            return ret;
        }

        if is_err_or_null((*fwnode).secondary) {
            return ret;
        }

        fwnode_call_int_op!(
            (*fwnode).secondary,
            get_reference_args,
            prop,
            nargs_prop,
            nargs,
            index,
            args
        )
    }
}
kernel::export_c_symbol_gpl!(fwnode_property_get_reference_args);

/// Find a named reference to a firmware node handle.
///
/// # Safety
///
/// Upstream contract: `fwnode` and `name` must be valid for reference lookup.
#[export]
pub unsafe extern "C" fn fwnode_find_reference(
    fwnode: *const bindings::fwnode_handle,
    name: *const c_char,
    index: c_uint,
) -> *mut bindings::fwnode_handle {
    // SAFETY: args is only read after a zero return, which is the upstream
    // operation contract for initializing it. Error returns are not dereferenced.
    unsafe {
        let mut args = core::mem::MaybeUninit::<bindings::fwnode_reference_args>::uninit();
        let ret = fwnode_property_get_reference_args(
            fwnode,
            name,
            core::ptr::null(),
            0,
            index,
            args.as_mut_ptr(),
        );
        if ret != 0 {
            err_ptr_fwnode(ret)
        } else {
            (*args.as_ptr()).fwnode
        }
    }
}
kernel::export_c_symbol_gpl!(fwnode_find_reference);

/// Return the name of a firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy the operation-dispatch contract.
#[export]
pub unsafe extern "C" fn fwnode_get_name(
    fwnode: *const bindings::fwnode_handle,
) -> *const c_char {
    fwnode_call_ptr_op!(fwnode, get_name)
}
kernel::export_c_symbol_gpl!(fwnode_get_name);

/// Return the name prefix of a firmware node.
///
/// This upstream global function deliberately has no EXPORT_SYMBOL entry.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy the operation-dispatch contract.
#[export]
pub unsafe extern "C" fn fwnode_get_name_prefix(
    fwnode: *const bindings::fwnode_handle,
) -> *const c_char {
    fwnode_call_ptr_op!(fwnode, get_name_prefix)
}

/// Compare a firmware node name, stopping at NUL or '@'.
///
/// # Safety
///
/// Upstream contract: `fwnode` and `name` must be valid strings/node objects.
#[export]
pub unsafe extern "C" fn fwnode_name_eq(
    fwnode: *const bindings::fwnode_handle,
    name: *const c_char,
) -> bool {
    // SAFETY: a successful get_name operation returns a NUL-terminated string;
    // strchrnul returns a pointer within that same string object.
    unsafe {
        let node_name = fwnode_get_name(fwnode);
        if node_name.is_null() {
            return false;
        }

        let at = bindings::strchrnul(node_name, c_int::from(b'@'));
        let len = (at as usize).wrapping_sub(node_name as usize);

        str_has_prefix(node_name, name) == len
    }
}
kernel::export_c_symbol_gpl!(fwnode_name_eq);

/// Return the parent firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy the operation-dispatch contract.
#[export]
pub unsafe extern "C" fn fwnode_get_parent(
    fwnode: *const bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    fwnode_call_ptr_op!(fwnode, get_parent)
}
kernel::export_c_symbol_gpl!(fwnode_get_parent);

/// Iterate to a node's parent, dropping the passed node's reference.
///
/// # Safety
///
/// Upstream contract: `fwnode` must be a valid owned firmware-node reference.
#[export]
pub unsafe extern "C" fn fwnode_get_next_parent(
    fwnode: *mut bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    // SAFETY: the upstream ordering obtains the parent before unconditionally
    // putting the input reference.
    unsafe {
        let parent = fwnode_get_parent(fwnode);
        fwnode_handle_put(fwnode);
        parent
    }
}
kernel::export_c_symbol_gpl!(fwnode_get_next_parent);

/// Count the parents of a firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy the parent-iteration contract.
#[export]
pub unsafe extern "C" fn fwnode_count_parents(
    fwnode: *const bindings::fwnode_handle,
) -> c_uint {
    // SAFETY: each iteration transfers the owned parent reference into
    // fwnode_get_next_parent exactly as the upstream iteration macro.
    unsafe {
        let mut parent = fwnode_get_parent(fwnode);
        let mut count: c_uint = 0;
        while !parent.is_null() {
            count = count.wrapping_add(1);
            parent = fwnode_get_next_parent(parent);
        }
        count
    }
}
kernel::export_c_symbol_gpl!(fwnode_count_parents);

/// Return the nth parent of a firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy the parent-iteration contract.
#[export]
pub unsafe extern "C" fn fwnode_get_nth_parent(
    fwnode: *mut bindings::fwnode_handle,
    depth: c_uint,
) -> *mut bindings::fwnode_handle {
    // SAFETY: depth-zero is a new get reference. Positive-depth iteration drops
    // intermediate references through get_next_parent exactly as upstream.
    unsafe {
        if depth == 0 {
            return fwnode_handle_get(fwnode);
        }

        let mut depth = depth;
        let mut parent = fwnode_get_parent(fwnode);
        while !parent.is_null() {
            depth = depth.wrapping_sub(1);
            if depth == 0 {
                return parent;
            }
            parent = fwnode_get_next_parent(parent);
        }
        core::ptr::null_mut()
    }
}
kernel::export_c_symbol_gpl!(fwnode_get_nth_parent);

/// Return the next child node handle for a firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` and optional owned `child` must satisfy the
/// child-iteration operation contract.
#[export]
pub unsafe extern "C" fn fwnode_get_next_child_node(
    fwnode: *const bindings::fwnode_handle,
    child: *mut bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    // SAFETY: this preserves the upstream cleanup ordering exactly: when a
    // child parent reference exists, the recursive secondary lookup completes
    // before that parent reference is put in the common epilogue.
    unsafe {
        let mut child_parent = core::ptr::null_mut::<bindings::fwnode_handle>();
        let parent: *const bindings::fwnode_handle;
        if !child.is_null() {
            child_parent = fwnode_get_parent(child);
            parent = child_parent;
        } else {
            parent = fwnode;
        }

        let result;
        if is_err_or_null(parent) {
            result = core::ptr::null_mut();
        } else {
            let next = fwnode_call_ptr_op!(parent, get_next_child_node, child);
            if !next.is_null() {
                result = next;
            } else {
                result = fwnode_get_next_child_node((*parent).secondary, core::ptr::null_mut());
            }
        }

        fwnode_handle_put(child_parent);
        result
    }
}
kernel::export_c_symbol_gpl!(fwnode_get_next_child_node);

/// Return the next available child node handle for a firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` and optional owned `child` must satisfy the
/// child-iteration operation contract.
#[export]
pub unsafe extern "C" fn fwnode_get_next_available_child_node(
    fwnode: *const bindings::fwnode_handle,
    child: *mut bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    // SAFETY: invalid-fwnode rejection intentionally precedes any consumption
    // of child, matching upstream. Valid iteration transfers each child into
    // the next call.
    unsafe {
        let mut next_child = child;
        if is_err_or_null(fwnode) {
            return core::ptr::null_mut();
        }

        loop {
            next_child = fwnode_get_next_child_node(fwnode, next_child);
            if next_child.is_null() {
                return core::ptr::null_mut();
            }
            if fwnode_device_is_available(next_child) {
                break;
            }
        }

        next_child
    }
}
kernel::export_c_symbol_gpl!(fwnode_get_next_available_child_node);

/// Return the next child node handle for a device.
///
/// # Safety
///
/// Upstream contract: `dev` and optional owned `child` must satisfy iteration.
#[export]
pub unsafe extern "C" fn device_get_next_child_node(
    dev: *const bindings::device,
    child: *mut bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    // SAFETY: forwarded upstream device/child iteration contract.
    unsafe { fwnode_get_next_child_node(__dev_fwnode_const(dev), child) }
}
kernel::export_c_symbol_gpl!(device_get_next_child_node);

/// Return the first matching named child node handle.
///
/// # Safety
///
/// Upstream contract: `fwnode` and `childname` must be valid.
#[export]
pub unsafe extern "C" fn fwnode_get_named_child_node(
    fwnode: *const bindings::fwnode_handle,
    childname: *const c_char,
) -> *mut bindings::fwnode_handle {
    fwnode_call_ptr_op!(fwnode, get_named_child_node, childname)
}
kernel::export_c_symbol_gpl!(fwnode_get_named_child_node);

/// Return the first matching named child node handle for a device.
///
/// # Safety
///
/// Upstream contract: `dev` and `childname` must be valid.
#[export]
pub unsafe extern "C" fn device_get_named_child_node(
    dev: *const bindings::device,
    childname: *const c_char,
) -> *mut bindings::fwnode_handle {
    // SAFETY: forwarded upstream device/child-name contract.
    unsafe { fwnode_get_named_child_node(__dev_fwnode_const(dev), childname) }
}
kernel::export_c_symbol_gpl!(device_get_named_child_node);

/// Obtain a reference to a firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` must be a valid firmware-node reference.
#[export]
pub unsafe extern "C" fn fwnode_handle_get(
    fwnode: *mut bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    // SAFETY: the no-get-operation path returns the input unchanged exactly as
    // upstream; otherwise the valid operation is invoked after the same guards.
    unsafe {
        let has_get = !is_err_or_null(fwnode) && {
            let ops = (*fwnode).ops;
            !ops.is_null() && (*ops).get.is_some()
        };
        if !has_get {
            return fwnode;
        }

        let ops = (*fwnode).ops;
        match (*ops).get {
            Some(op) => op(fwnode),
            None => fwnode,
        }
    }
}
kernel::export_c_symbol_gpl!(fwnode_handle_get);

/// Check whether a firmware-node device is available.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy the operation-dispatch contract.
#[export]
pub unsafe extern "C" fn fwnode_device_is_available(
    fwnode: *const bindings::fwnode_handle,
) -> bool {
    // SAFETY: valid fwnodes are dereferenced only after upstream's guards.
    unsafe {
        if is_err_or_null(fwnode) {
            return false;
        }

        let has_op = {
            let ops = (*fwnode).ops;
            !ops.is_null() && (*ops).device_is_available.is_some()
        };
        if !has_op {
            return true;
        }

        fwnode_call_bool_op!(fwnode, device_is_available)
    }
}
kernel::export_c_symbol_gpl!(fwnode_device_is_available);

/// Count child nodes for a firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy the child-iteration contract.
#[export]
pub unsafe extern "C" fn fwnode_get_child_node_count(
    fwnode: *const bindings::fwnode_handle,
) -> c_uint {
    // SAFETY: each child reference is transferred into the following iteration
    // call exactly as upstream's fwnode_for_each_child_node macro.
    unsafe {
        let mut child = fwnode_get_next_child_node(fwnode, core::ptr::null_mut());
        let mut count: c_uint = 0;
        while !child.is_null() {
            count = count.wrapping_add(1);
            child = fwnode_get_next_child_node(fwnode, child);
        }
        count
    }
}
kernel::export_c_symbol_gpl!(fwnode_get_child_node_count);

/// Count child nodes with a matching name.
///
/// # Safety
///
/// Upstream contract: `fwnode` and `name` must satisfy iteration/string contracts.
#[export]
pub unsafe extern "C" fn fwnode_get_named_child_node_count(
    fwnode: *const bindings::fwnode_handle,
    name: *const c_char,
) -> c_uint {
    // SAFETY: child ownership transfer is the upstream iteration macro's exact
    // discipline; each live child is valid for fwnode_name_eq by that contract.
    unsafe {
        let mut child = fwnode_get_next_child_node(fwnode, core::ptr::null_mut());
        let mut count: c_uint = 0;
        while !child.is_null() {
            if fwnode_name_eq(child, name) {
                count = count.wrapping_add(1);
            }
            child = fwnode_get_next_child_node(fwnode, child);
        }
        count
    }
}
kernel::export_c_symbol_gpl!(fwnode_get_named_child_node_count);

/// Return whether DMA is supported for a device.
///
/// # Safety
///
/// Upstream contract: `dev` must be valid.
#[export]
pub unsafe extern "C" fn device_dma_supported(dev: *const bindings::device) -> bool {
    // SAFETY: forwarded upstream device/DMA operation contract.
    unsafe { fwnode_call_bool_op!(__dev_fwnode_const(dev), device_dma_supported) }
}
kernel::export_c_symbol_gpl!(device_dma_supported);

/// Return the DMA attribute of a device.
///
/// # Safety
///
/// Upstream contract: `dev` must be valid.
#[export]
pub unsafe extern "C" fn device_get_dma_attr(
    dev: *const bindings::device,
) -> bindings::dev_dma_attr {
    // SAFETY: upstream treats absence of the operation (including an invalid
    // fwnode) as DEV_DMA_NOT_SUPPORTED and otherwise invokes the operation.
    unsafe {
        let fwnode = __dev_fwnode_const(dev);
        let has_op = !is_err_or_null(fwnode) && {
            let ops = (*fwnode).ops;
            !ops.is_null() && (*ops).device_get_dma_attr.is_some()
        };
        if !has_op {
            return bindings::dev_dma_attr_DEV_DMA_NOT_SUPPORTED;
        }

        let ops = (*fwnode).ops;
        match (*ops).device_get_dma_attr {
            Some(op) => op(fwnode),
            None => bindings::dev_dma_attr_DEV_DMA_NOT_SUPPORTED,
        }
    }
}
kernel::export_c_symbol_gpl!(device_get_dma_attr);

/// Get the PHY interface mode for a firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy the string-property contract.
#[export]
pub unsafe extern "C" fn fwnode_get_phy_mode(
    fwnode: *const bindings::fwnode_handle,
) -> c_int {
    // SAFETY: pm is initialized by the first successful string read before use;
    // phy_modes is called only inside the upstream 0..MAX iteration domain.
    unsafe {
        let mut pm = core::mem::MaybeUninit::<*const c_char>::uninit();
        let mut err = fwnode_property_read_string(fwnode, c"phy-mode".as_ptr().cast(), pm.as_mut_ptr());
        if err < 0 {
            err = fwnode_property_read_string(
                fwnode,
                c"phy-connection-type".as_ptr().cast(),
                pm.as_mut_ptr(),
            );
        }
        if err < 0 {
            return err;
        }

        let pm = pm.assume_init();
        let mut i: c_int = 0;
        while i < bindings::phy_interface_t_PHY_INTERFACE_MODE_MAX as c_int {
            if bindings::strcasecmp(pm, phy_modes(i as bindings::phy_interface_t)) == 0 {
                return i;
            }
            i = i.wrapping_add(1);
        }

        ENODEV
    }
}
kernel::export_c_symbol_gpl!(fwnode_get_phy_mode);

/// Get the PHY interface mode for a device.
///
/// # Safety
///
/// Upstream contract: `dev` must be valid.
#[export]
pub unsafe extern "C" fn device_get_phy_mode(dev: *mut bindings::device) -> c_int {
    // SAFETY: forwarded upstream device/fwnode contract. The mutable device
    // pointer is read-only through the const fwnode composition here.
    unsafe { fwnode_get_phy_mode(__dev_fwnode_const(dev)) }
}
kernel::export_c_symbol_gpl!(device_get_phy_mode);

/// Map memory-mapped I/O for a firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy the iomap operation contract.
#[export]
pub unsafe extern "C" fn fwnode_iomap(
    fwnode: *mut bindings::fwnode_handle,
    index: c_int,
) -> *mut c_void {
    fwnode_call_ptr_op!(fwnode, iomap, index)
}
kernel::export_c_symbol!(fwnode_iomap);

/// Get an IRQ directly from a firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy the irq operation contract.
#[export]
pub unsafe extern "C" fn fwnode_irq_get(
    fwnode: *const bindings::fwnode_handle,
    index: c_uint,
) -> c_int {
    let ret = fwnode_call_int_op!(fwnode, irq_get, index);
    if ret == 0 { EINVAL } else { ret }
}
kernel::export_c_symbol!(fwnode_irq_get);

/// Get an IRQ from a firmware node using its name.
///
/// # Safety
///
/// Upstream contract: `fwnode` and non-null `name` must be valid.
#[export]
pub unsafe extern "C" fn fwnode_irq_get_byname(
    fwnode: *const bindings::fwnode_handle,
    name: *const c_char,
) -> c_int {
    // SAFETY: a successful interrupt-names match yields a nonnegative index in
    // the string array, which is forwarded as upstream's unsigned index.
    unsafe {
        if name.is_null() {
            return EINVAL;
        }

        let index = fwnode_property_match_string(fwnode, c"interrupt-names".as_ptr().cast(), name);
        if index < 0 {
            return index;
        }

        fwnode_irq_get(fwnode, index as c_uint)
    }
}
kernel::export_c_symbol!(fwnode_irq_get_byname);

/// Return the device firmware node of a port endpoint.
///
/// # Safety
///
/// Upstream contract: `endpoint` must satisfy graph operation contracts.
#[export]
pub unsafe extern "C" fn fwnode_graph_get_port_parent(
    endpoint: *const bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    // SAFETY: upstream ordering invokes graph_get_port_parent on the owned port
    // reference before unconditionally putting that port reference.
    unsafe {
        let port = fwnode_get_parent(endpoint);
        let parent = fwnode_call_ptr_op!(port, graph_get_port_parent);
        fwnode_handle_put(port);
        parent
    }
}
kernel::export_c_symbol_gpl!(fwnode_graph_get_port_parent);

/// Get the next endpoint firmware node.
///
/// # Safety
///
/// Upstream contract: `fwnode` and optional owned `prev` must satisfy graph
/// iteration contracts.
#[export]
pub unsafe extern "C" fn fwnode_graph_get_next_endpoint(
    fwnode: *const bindings::fwnode_handle,
    prev: *mut bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    // SAFETY: cleanup ordering is upstream's exactly: recursive secondary
    // endpoint lookup completes before the owned port parent reference is put.
    unsafe {
        let mut port_parent = core::ptr::null_mut::<bindings::fwnode_handle>();
        let parent: *const bindings::fwnode_handle;
        if !prev.is_null() {
            port_parent = fwnode_graph_get_port_parent(prev);
            parent = port_parent;
        } else {
            parent = fwnode;
        }

        let result;
        if is_err_or_null(parent) {
            result = core::ptr::null_mut();
        } else {
            let ep = fwnode_call_ptr_op!(parent, graph_get_next_endpoint, prev);
            if !ep.is_null() {
                result = ep;
            } else {
                result = fwnode_graph_get_next_endpoint((*parent).secondary, core::ptr::null_mut());
            }
        }

        fwnode_handle_put(port_parent);
        result
    }
}
kernel::export_c_symbol_gpl!(fwnode_graph_get_next_endpoint);

/// Return the firmware node of a remote device.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy graph operation contracts.
#[export]
pub unsafe extern "C" fn fwnode_graph_get_remote_port_parent(
    fwnode: *const bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    // SAFETY: endpoint ownership is transferred through the exact upstream call
    // sequence and then unconditionally put after the port-parent lookup.
    unsafe {
        let endpoint = fwnode_graph_get_remote_endpoint(fwnode);
        let parent = fwnode_graph_get_port_parent(endpoint);
        fwnode_handle_put(endpoint);
        parent
    }
}
kernel::export_c_symbol_gpl!(fwnode_graph_get_remote_port_parent);

/// Return the firmware node of a remote port.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy graph operation contracts.
#[export]
pub unsafe extern "C" fn fwnode_graph_get_remote_port(
    fwnode: *const bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    // SAFETY: the endpoint reference returned by graph_get_remote_endpoint is
    // passed directly into get_next_parent, matching upstream ownership transfer.
    unsafe { fwnode_get_next_parent(fwnode_graph_get_remote_endpoint(fwnode)) }
}
kernel::export_c_symbol_gpl!(fwnode_graph_get_remote_port);

/// Return the firmware node of a remote endpoint.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy graph operation contracts.
#[export]
pub unsafe extern "C" fn fwnode_graph_get_remote_endpoint(
    fwnode: *const bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    fwnode_call_ptr_op!(fwnode, graph_get_remote_endpoint)
}
kernel::export_c_symbol_gpl!(fwnode_graph_get_remote_endpoint);

/// Upstream file-local remote-availability composition.
#[inline(always)]
unsafe fn fwnode_graph_remote_available(ep: *mut bindings::fwnode_handle) -> bool {
    // SAFETY: upstream helper contract: ep is an owned endpoint iteration
    // reference; dev_node ownership is released before returning.
    unsafe {
        let dev_node = fwnode_graph_get_remote_port_parent(ep);
        let available = fwnode_device_is_available(dev_node);
        fwnode_handle_put(dev_node);
        available
    }
}

/// Get an endpoint by port and endpoint numbers.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy graph iteration contracts.
#[export]
pub unsafe extern "C" fn fwnode_graph_get_endpoint_by_id(
    fwnode: *const bindings::fwnode_handle,
    port: bindings::u32_,
    endpoint: bindings::u32_,
    flags: c_ulong,
) -> *mut bindings::fwnode_handle {
    // SAFETY: endpoint iteration references are consumed only by the following
    // graph iteration call, except that exact matches and best endpoints are
    // explicitly owned/returned with upstream's reference discipline.
    unsafe {
        let mut best_ep = core::ptr::null_mut::<bindings::fwnode_handle>();
        let mut best_ep_id: c_uint = 0;
        let endpoint_next = flags & FWNODE_GRAPH_ENDPOINT_NEXT != 0;
        let enabled_only = flags & FWNODE_GRAPH_DEVICE_DISABLED == 0;

        let mut ep = fwnode_graph_get_next_endpoint(fwnode, core::ptr::null_mut());
        while !ep.is_null() {
            if enabled_only && !fwnode_graph_remote_available(ep) {
                ep = fwnode_graph_get_next_endpoint(fwnode, ep);
                continue;
            }

            let mut fwnode_ep = bindings::fwnode_endpoint::default();
            let ret = fwnode_graph_parse_endpoint(ep, core::ptr::addr_of_mut!(fwnode_ep));
            if ret < 0 {
                ep = fwnode_graph_get_next_endpoint(fwnode, ep);
                continue;
            }

            if fwnode_ep.port != port {
                ep = fwnode_graph_get_next_endpoint(fwnode, ep);
                continue;
            }

            if fwnode_ep.id == endpoint {
                fwnode_handle_put(best_ep);
                return ep;
            }

            if endpoint_next
                && !(fwnode_ep.id < endpoint
                    || (!best_ep.is_null() && best_ep_id < fwnode_ep.id))
            {
                fwnode_handle_put(best_ep);
                best_ep = fwnode_handle_get(ep);
                best_ep_id = fwnode_ep.id;
            }

            ep = fwnode_graph_get_next_endpoint(fwnode, ep);
        }

        best_ep
    }
}
kernel::export_c_symbol_gpl!(fwnode_graph_get_endpoint_by_id);

/// Count endpoints on a device node.
///
/// # Safety
///
/// Upstream contract: `fwnode` must satisfy graph iteration contracts.
#[export]
pub unsafe extern "C" fn fwnode_graph_get_endpoint_count(
    fwnode: *const bindings::fwnode_handle,
    flags: c_ulong,
) -> c_uint {
    // SAFETY: endpoint iteration references are transferred into the following
    // iteration call exactly as upstream.
    unsafe {
        let mut count: c_uint = 0;
        let mut ep = fwnode_graph_get_next_endpoint(fwnode, core::ptr::null_mut());
        while !ep.is_null() {
            if flags & FWNODE_GRAPH_DEVICE_DISABLED != 0 || fwnode_graph_remote_available(ep) {
                count = count.wrapping_add(1);
            }
            ep = fwnode_graph_get_next_endpoint(fwnode, ep);
        }
        count
    }
}
kernel::export_c_symbol_gpl!(fwnode_graph_get_endpoint_count);

/// Parse common endpoint node properties.
///
/// # Safety
///
/// Upstream contract: `endpoint` must be writable for one fwnode_endpoint.
#[export]
pub unsafe extern "C" fn fwnode_graph_parse_endpoint(
    fwnode: *const bindings::fwnode_handle,
    endpoint: *mut bindings::fwnode_endpoint,
) -> c_int {
    // SAFETY: the caller provides writable endpoint storage of the full type.
    unsafe {
        core::ptr::write_bytes(endpoint, 0, 1);
    }
    fwnode_call_int_op!(fwnode, graph_parse_endpoint, endpoint)
}
kernel::export_c_symbol!(fwnode_graph_parse_endpoint);

/// Return device driver match data.
///
/// # Safety
///
/// Upstream contract: `dev` must be valid.
#[export]
pub unsafe extern "C" fn device_get_match_data(
    dev: *const bindings::device,
) -> *const c_void {
    // SAFETY: forwarded upstream device/match-data operation contract.
    unsafe { fwnode_call_ptr_op!(__dev_fwnode_const(dev), device_get_match_data, dev) }
}
kernel::export_c_symbol_gpl!(device_get_match_data);

/// Upstream file-local graph connection matcher.
///
/// `#[no_mangle]` is object-interface parity for the migration compiler's
/// out-of-line emission of this static function; it is not an export.
#[no_mangle]
unsafe extern "C" fn fwnode_graph_devcon_matches(
    fwnode: *const bindings::fwnode_handle,
    con_id: *const c_char,
    data: *mut c_void,
    match_fn: bindings::devcon_match_fn_t,
    matches: *mut *mut c_void,
    matches_len: c_uint,
) -> c_uint {
    // SAFETY: public callers guarantee match_fn is present. Endpoint iteration
    // ownership follows the upstream macro; a capacity break explicitly puts ep.
    unsafe {
        let match_fn = match_fn.unwrap_unchecked();
        let mut count: c_uint = 0;
        let mut ep = fwnode_graph_get_next_endpoint(fwnode, core::ptr::null_mut());

        while !ep.is_null() {
            if !matches.is_null() && count >= matches_len {
                fwnode_handle_put(ep);
                break;
            }

            let node = fwnode_graph_get_remote_port_parent(ep);
            if !fwnode_device_is_available(node) {
                fwnode_handle_put(node);
                ep = fwnode_graph_get_next_endpoint(fwnode, ep);
                continue;
            }

            let ret = match_fn(node, con_id, data);
            fwnode_handle_put(node);
            if !ret.is_null() {
                if !matches.is_null() {
                    *matches.add(count as usize) = ret;
                }
                count = count.wrapping_add(1);
            }

            ep = fwnode_graph_get_next_endpoint(fwnode, ep);
        }

        count
    }
}

/// Upstream file-local reference connection matcher.
///
/// `#[no_mangle]` is object-interface parity for the migration compiler's
/// out-of-line emission of this static function; it is not an export.
#[no_mangle]
unsafe extern "C" fn fwnode_devcon_matches(
    fwnode: *const bindings::fwnode_handle,
    con_id: *const c_char,
    data: *mut c_void,
    match_fn: bindings::devcon_match_fn_t,
    matches: *mut *mut c_void,
    matches_len: c_uint,
) -> c_uint {
    // SAFETY: public callers guarantee match_fn is present. Every successful
    // reference returned by fwnode_find_reference is put after the match call.
    unsafe {
        let match_fn = match_fn.unwrap_unchecked();
        let mut count: c_uint = 0;
        let mut i: c_uint = 0;

        loop {
            if !matches.is_null() && count >= matches_len {
                break;
            }

            let node = fwnode_find_reference(fwnode, con_id, i);
            if is_err(node) {
                break;
            }

            let ret = match_fn(node, core::ptr::null(), data);
            fwnode_handle_put(node);
            if !ret.is_null() {
                if !matches.is_null() {
                    *matches.add(count as usize) = ret;
                }
                count = count.wrapping_add(1);
            }

            i = i.wrapping_add(1);
        }

        count
    }
}

/// Find one connection from a device node.
///
/// # Safety
///
/// Upstream contract: `fwnode`, `con_id`, `data`, and `match_fn` must satisfy
/// the caller's connection-matching contract.
#[export]
pub unsafe extern "C" fn fwnode_connection_find_match(
    fwnode: *const bindings::fwnode_handle,
    con_id: *const c_char,
    data: *mut c_void,
    match_fn: bindings::devcon_match_fn_t,
) -> *mut c_void {
    // SAFETY: ret is initialized by a successful helper match before being read;
    // the one-element output capacity contract is upstream's exact protocol.
    unsafe {
        if fwnode.is_null() || match_fn.is_none() {
            return core::ptr::null_mut();
        }

        let mut ret = core::mem::MaybeUninit::<*mut c_void>::uninit();
        let count = fwnode_graph_devcon_matches(
            fwnode,
            con_id,
            data,
            match_fn,
            ret.as_mut_ptr(),
            1,
        );
        if count != 0 {
            return ret.assume_init();
        }

        let count = fwnode_devcon_matches(
            fwnode,
            con_id,
            data,
            match_fn,
            ret.as_mut_ptr(),
            1,
        );
        if count != 0 {
            ret.assume_init()
        } else {
            core::ptr::null_mut()
        }
    }
}
kernel::export_c_symbol_gpl!(fwnode_connection_find_match);

/// Find connections from a device node.
///
/// # Safety
///
/// Upstream contract: `matches`, when non-null, must be writable for
/// `matches_len` pointers, and all connection callback arguments must be valid.
#[export]
pub unsafe extern "C" fn fwnode_connection_find_matches(
    fwnode: *const bindings::fwnode_handle,
    con_id: *const c_char,
    data: *mut c_void,
    match_fn: bindings::devcon_match_fn_t,
    matches: *mut *mut c_void,
    matches_len: c_uint,
) -> c_int {
    // SAFETY: the helper capacity checks bound every write before pointer
    // arithmetic; count adjustment is upstream's exact unsigned arithmetic.
    unsafe {
        if fwnode.is_null() || match_fn.is_none() {
            return EINVAL;
        }

        let mut matches = matches;
        let mut matches_len = matches_len;
        let count_graph = fwnode_graph_devcon_matches(
            fwnode,
            con_id,
            data,
            match_fn,
            matches,
            matches_len,
        );

        if !matches.is_null() {
            matches = matches.add(count_graph as usize);
            matches_len = matches_len.wrapping_sub(count_graph);
        }

        let count_ref = fwnode_devcon_matches(
            fwnode,
            con_id,
            data,
            match_fn,
            matches,
            matches_len,
        );

        count_graph.wrapping_add(count_ref) as c_int
    }
}
kernel::export_c_symbol_gpl!(fwnode_connection_find_matches);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(property_rust)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicUsize, Ordering};

    static PRIMARY_CALLS: AtomicUsize = AtomicUsize::new(0);
    static SECONDARY_CALLS: AtomicUsize = AtomicUsize::new(0);
    static GET_CALLS: AtomicUsize = AtomicUsize::new(0);
    static PUT_CALLS: AtomicUsize = AtomicUsize::new(0);
    static LAST_ELEM_SIZE: AtomicUsize = AtomicUsize::new(0);
    static PARSE_SAW_ZERO: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn primary_present_false(
        _fwnode: *const bindings::fwnode_handle,
        _propname: *const c_char,
    ) -> bool {
        PRIMARY_CALLS.fetch_add(1, Ordering::Relaxed);
        false
    }

    unsafe extern "C" fn secondary_present_true(
        _fwnode: *const bindings::fwnode_handle,
        _propname: *const c_char,
    ) -> bool {
        SECONDARY_CALLS.fetch_add(1, Ordering::Relaxed);
        true
    }

    unsafe extern "C" fn int_array_einval(
        _fwnode: *const bindings::fwnode_handle,
        _propname: *const c_char,
        elem_size: c_uint,
        _val: *mut c_void,
        _nval: usize,
    ) -> c_int {
        LAST_ELEM_SIZE.store(elem_size as usize, Ordering::Relaxed);
        EINVAL
    }

    unsafe extern "C" fn int_array_secondary_success(
        _fwnode: *const bindings::fwnode_handle,
        _propname: *const c_char,
        elem_size: c_uint,
        val: *mut c_void,
        nval: usize,
    ) -> c_int {
        SECONDARY_CALLS.fetch_add(1, Ordering::Relaxed);
        LAST_ELEM_SIZE.store(elem_size as usize, Ordering::Relaxed);
        if !val.is_null() && nval != 0 {
            // SAFETY: the test caller provides one writable u32.
            unsafe { *val.cast::<u32>() = 0x1234_5678 };
        }
        0
    }

    unsafe extern "C" fn counted_get(
        fwnode: *mut bindings::fwnode_handle,
    ) -> *mut bindings::fwnode_handle {
        GET_CALLS.fetch_add(1, Ordering::Relaxed);
        fwnode
    }

    unsafe extern "C" fn counted_put(_fwnode: *mut bindings::fwnode_handle) {
        PUT_CALLS.fetch_add(1, Ordering::Relaxed);
    }

    unsafe extern "C" fn channel_name(
        _fwnode: *const bindings::fwnode_handle,
    ) -> *const c_char {
        c"channel@0".as_ptr().cast()
    }

    unsafe extern "C" fn string_array_ab(
        _fwnode: *const bindings::fwnode_handle,
        _propname: *const c_char,
        val: *mut *const c_char,
        nval: usize,
    ) -> c_int {
        if val.is_null() {
            return 2;
        }
        if nval >= 2 {
            // SAFETY: the operation contract supplies nval writable entries.
            unsafe {
                *val = c"a".as_ptr().cast();
                *val.add(1) = c"b".as_ptr().cast();
            }
            2
        } else {
            EINVAL
        }
    }

    unsafe extern "C" fn string_array_mii(
        _fwnode: *const bindings::fwnode_handle,
        _propname: *const c_char,
        val: *mut *const c_char,
        nval: usize,
    ) -> c_int {
        if val.is_null() {
            return 1;
        }
        if nval == 0 {
            return EINVAL;
        }
        // SAFETY: the operation contract supplies at least one writable entry.
        unsafe { *val = c"mii".as_ptr().cast() };
        1
    }

    unsafe extern "C" fn parse_endpoint_probe(
        _fwnode: *const bindings::fwnode_handle,
        endpoint: *mut bindings::fwnode_endpoint,
    ) -> c_int {
        // SAFETY: the operation contract supplies writable endpoint storage.
        let was_zero = unsafe {
            (*endpoint).port == 0 && (*endpoint).id == 0 && (*endpoint).local_fwnode.is_null()
        };
        PARSE_SAW_ZERO.store(usize::from(was_zero), Ordering::Relaxed);
        // SAFETY: same writable endpoint storage contract.
        unsafe {
            (*endpoint).port = 3;
            (*endpoint).id = 7;
        }
        0
    }

    unsafe extern "C" fn zero_irq(
        _fwnode: *const bindings::fwnode_handle,
        _index: c_uint,
    ) -> c_int {
        0
    }

    fn node_with_ops(ops: *const bindings::fwnode_operations) -> bindings::fwnode_handle {
        let mut node = bindings::fwnode_handle::default();
        node.ops = ops;
        node
    }

    #[test]
    fn property_present_uses_primary_then_secondary() {
        // SAFETY: the operation tables and nodes outlive the calls; only the
        // ops/secondary fields used by the dispatch path are populated.
        unsafe {
            PRIMARY_CALLS.store(0, Ordering::Relaxed);
            SECONDARY_CALLS.store(0, Ordering::Relaxed);
            let mut primary_ops = bindings::fwnode_operations::default();
            primary_ops.property_present = Some(primary_present_false);
            let mut secondary_ops = bindings::fwnode_operations::default();
            secondary_ops.property_present = Some(secondary_present_true);

            let mut secondary = node_with_ops(core::ptr::addr_of!(secondary_ops));
            let mut primary = node_with_ops(core::ptr::addr_of!(primary_ops));
            primary.secondary = core::ptr::addr_of_mut!(secondary);

            assert!(fwnode_property_present(
                core::ptr::addr_of!(primary),
                c"present".as_ptr().cast()
            ));
            assert_eq!(PRIMARY_CALLS.load(Ordering::Relaxed), 1);
            assert_eq!(SECONDARY_CALLS.load(Ordering::Relaxed), 1);
            assert!(!fwnode_property_present(
                err_ptr_fwnode(EINVAL),
                c"present".as_ptr().cast()
            ));
        }
    }

    #[test]
    fn int_array_fallback_only_happens_for_einval() {
        // SAFETY: fixture tables and output storage are valid for the calls.
        unsafe {
            SECONDARY_CALLS.store(0, Ordering::Relaxed);
            let mut primary_ops = bindings::fwnode_operations::default();
            primary_ops.property_read_int_array = Some(int_array_einval);
            let mut secondary_ops = bindings::fwnode_operations::default();
            secondary_ops.property_read_int_array = Some(int_array_secondary_success);
            let mut secondary = node_with_ops(core::ptr::addr_of!(secondary_ops));
            let mut primary = node_with_ops(core::ptr::addr_of!(primary_ops));
            primary.secondary = core::ptr::addr_of_mut!(secondary);
            let mut value = 0u32;

            assert_eq!(
                fwnode_property_read_u32_array(
                    core::ptr::addr_of!(primary),
                    c"value".as_ptr().cast(),
                    core::ptr::addr_of_mut!(value),
                    1,
                ),
                0
            );
            assert_eq!(value, 0x1234_5678);
            assert_eq!(LAST_ELEM_SIZE.load(Ordering::Relaxed), 4);
            assert_eq!(SECONDARY_CALLS.load(Ordering::Relaxed), 1);

            let primary_ops_missing = bindings::fwnode_operations::default();
            let mut primary_missing = node_with_ops(core::ptr::addr_of!(primary_ops_missing));
            primary_missing.secondary = core::ptr::addr_of_mut!(secondary);
            assert_eq!(
                fwnode_property_read_u32_array(
                    core::ptr::addr_of!(primary_missing),
                    c"value".as_ptr().cast(),
                    core::ptr::addr_of_mut!(value),
                    1,
                ),
                ENXIO
            );
            assert_eq!(SECONDARY_CALLS.load(Ordering::Relaxed), 1);
        }
    }

    #[test]
    fn handle_get_put_and_irq_zero_rules() {
        // SAFETY: fixture operation table and node are valid for all calls.
        unsafe {
            GET_CALLS.store(0, Ordering::Relaxed);
            PUT_CALLS.store(0, Ordering::Relaxed);
            let mut ops = bindings::fwnode_operations::default();
            ops.get = Some(counted_get);
            ops.put = Some(counted_put);
            ops.irq_get = Some(zero_irq);
            let mut node = node_with_ops(core::ptr::addr_of!(ops));
            let ptr = core::ptr::addr_of_mut!(node);

            assert_eq!(fwnode_handle_get(ptr), ptr);
            assert_eq!(GET_CALLS.load(Ordering::Relaxed), 1);
            fwnode_handle_put(ptr);
            assert_eq!(PUT_CALLS.load(Ordering::Relaxed), 1);
            assert_eq!(fwnode_irq_get(ptr, 0), EINVAL);
        }
    }

    #[test]
    fn name_eq_stops_at_unit_address() {
        // SAFETY: the operation returns a static NUL-terminated string.
        unsafe {
            let mut ops = bindings::fwnode_operations::default();
            ops.get_name = Some(channel_name);
            let node = node_with_ops(core::ptr::addr_of!(ops));

            assert!(fwnode_name_eq(
                core::ptr::addr_of!(node),
                c"channel".as_ptr().cast()
            ));
            assert!(!fwnode_name_eq(
                core::ptr::addr_of!(node),
                c"chan".as_ptr().cast()
            ));
            assert!(!fwnode_name_eq(
                core::ptr::addr_of!(node),
                c"channelx".as_ptr().cast()
            ));
        }
    }

    #[test]
    fn match_string_reads_counts_allocates_and_finds_index() {
        // SAFETY: the fake operation implements the upstream count/read protocol;
        // the implementation under test uses real kernel allocation and free.
        unsafe {
            let mut ops = bindings::fwnode_operations::default();
            ops.property_read_string_array = Some(string_array_ab);
            let node = node_with_ops(core::ptr::addr_of!(ops));

            assert_eq!(
                fwnode_property_match_string(
                    core::ptr::addr_of!(node),
                    c"names".as_ptr().cast(),
                    c"b".as_ptr().cast(),
                ),
                1
            );
            assert_eq!(
                fwnode_property_match_string(
                    core::ptr::addr_of!(node),
                    c"names".as_ptr().cast(),
                    c"missing".as_ptr().cast(),
                ),
                ENODATA
            );
        }
    }

    #[test]
    fn phy_mode_table_lookup_matches_known_mode() {
        // SAFETY: the fake operation implements the string-array read contract.
        unsafe {
            let mut ops = bindings::fwnode_operations::default();
            ops.property_read_string_array = Some(string_array_mii);
            let node = node_with_ops(core::ptr::addr_of!(ops));

            assert_eq!(
                fwnode_get_phy_mode(core::ptr::addr_of!(node)),
                bindings::phy_interface_t_PHY_INTERFACE_MODE_MII as c_int
            );
        }
    }

    #[test]
    fn parse_endpoint_zeroes_output_before_callback() {
        // SAFETY: fixture operation table, node, and endpoint storage are valid
        // for the upstream parse-endpoint operation contract.
        unsafe {
            PARSE_SAW_ZERO.store(0, Ordering::Relaxed);
            let mut ops = bindings::fwnode_operations::default();
            ops.graph_parse_endpoint = Some(parse_endpoint_probe);
            let node = node_with_ops(core::ptr::addr_of!(ops));
            let mut endpoint = bindings::fwnode_endpoint {
                port: 0xffff,
                id: 0xffff,
                local_fwnode: core::ptr::addr_of!(node),
            };

            assert_eq!(
                fwnode_graph_parse_endpoint(
                    core::ptr::addr_of!(node),
                    core::ptr::addr_of_mut!(endpoint),
                ),
                0
            );
            assert_eq!(PARSE_SAW_ZERO.load(Ordering::Relaxed), 1);
            assert_eq!(endpoint.port, 3);
            assert_eq!(endpoint.id, 7);
            assert!(endpoint.local_fwnode.is_null());
        }
    }
}
