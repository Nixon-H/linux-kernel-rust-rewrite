// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of drivers/usb/gadget/u_f.c.

#![allow(missing_docs)]
#![allow(non_snake_case)]
#![allow(dead_code)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_uint, c_void};

const GFP_ATOMIC: c_uint = 0x800;

#[repr(C)]
pub struct UsbEndpointDescriptor {
    bLength: u8,
    bDescriptorType: u8,
    bEndpointAddress: u8,
    bmAttributes: u8,
    wMaxPacketSize: u16,
    bInterval: u8,
}

#[repr(C)]
pub struct UsbEp {
    driver_data: *mut c_void,
    name: *const c_char,
    ops: *const c_void,
    desc: *const UsbEndpointDescriptor,
}

#[repr(C)]
pub struct UsbRequest {
    ep: *mut UsbEp,
    buf: *mut c_void,
    length: c_uint,
}

#[cfg(CONFIG_USB_GADGET)]
extern "C" {
    fn usb_ep_alloc_request(ep: *mut UsbEp, gfp_flags: c_uint) -> *mut UsbRequest;
    fn usb_ep_free_request(ep: *mut UsbEp, req: *mut UsbRequest);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
}
#[cfg(not(CONFIG_USB_GADGET))]
#[inline]
unsafe fn usb_ep_alloc_request(_ep: *mut UsbEp, _gfp_flags: c_uint) -> *mut UsbRequest {
    core::ptr::null_mut()
}

unsafe fn usb_endpoint_dir_out(epd: *const UsbEndpointDescriptor) -> bool {
    ((*epd).bEndpointAddress & 0x80) == 0
}

#[cfg(CONFIG_USB_GADGET)]
unsafe fn usb_ep_align(ep: *mut UsbEp, len: usize) -> usize {
    let max_packet_size = ((*((*ep).desc)).wMaxPacketSize & 0x7ff) as usize;
    (len.wrapping_add(max_packet_size).wrapping_sub(1)) & !(max_packet_size.wrapping_sub(1))
}

#[no_mangle]
pub unsafe extern "C" fn alloc_ep_req(ep: *mut UsbEp, len: usize) -> *mut UsbRequest {
    #[cfg(not(CONFIG_USB_GADGET))]
    {
        let _ = (ep, len);
        core::ptr::null_mut()
    }
    #[cfg(CONFIG_USB_GADGET)]
    {
        let mut req = usb_ep_alloc_request(ep, GFP_ATOMIC);
        if !req.is_null() {
            let out = usb_endpoint_dir_out((*ep).desc);
            let length = if out { usb_ep_align(ep, len) } else { len };
            (*req).length = length as c_uint;
            (*req).buf = __kmalloc_noprof((*req).length as usize, GFP_ATOMIC);
            if (*req).buf.is_null() {
                usb_ep_free_request(ep, req);
                req = core::ptr::null_mut();
            }
        }
        req
    }
}

kernel::export_c_symbol_gpl!(alloc_ep_req);
