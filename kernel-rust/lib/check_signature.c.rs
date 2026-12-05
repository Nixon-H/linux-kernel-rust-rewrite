// SPDX-License-Identifier: GPL-2.0
//! Strict pure-Rust migration of `lib/check_signature.c`.

use core::ffi::{c_int,c_uchar,c_void};
use kernel::prelude::*;
use kernel::bindings;

/// Finds a BIOS signature in an MMIO region.
///
/// # Safety
/// `io_addr` must be a valid ioremap-derived MMIO address readable for
/// `length` bytes, and `signature` must be readable for `length` bytes.
#[export]
pub unsafe extern "C" fn check_signature(mut io_addr: *const c_void, mut signature: *const c_uchar, mut length: c_int) -> c_int {
    loop {
        let old=length;
        length=length.wrapping_sub(1);
        if old==0 { return 1; }
        let mmio=unsafe{bindings::readb(io_addr)};
        let sig=unsafe{*signature};
        if mmio!=sig { return 0; }
        io_addr=unsafe{(io_addr as *const c_uchar).add(1).cast()};
        signature=unsafe{signature.add(1)};
    }
}
kernel::export_c_symbol!(check_signature);

#[kunit_tests(check_signature_rust)]
mod tests {
 use super::*;
 #[test]
 fn exact_signature_semantics() {
  let data=[0xdeu8,0xad,0xbe,0xef];
  unsafe{
   assert_eq!(check_signature(data.as_ptr().cast(),data.as_ptr(),4),1);
   let good=[];assert_eq!(check_signature(data.as_ptr().cast(),good.as_ptr(),0),1);
   let bad=[0xdeu8,0xad,0xbf,0xef];assert_eq!(check_signature(data.as_ptr().cast(),bad.as_ptr(),4),0);
   let prefix=[0xdeu8,0xad];assert_eq!(check_signature(data.as_ptr().cast(),prefix.as_ptr(),2),1);
  }
 }
}
