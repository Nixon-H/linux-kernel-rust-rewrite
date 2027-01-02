// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of drivers/virtio/virtio_rtc_arm.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::c_int;

const VIRTIO_RTC_COUNTER_ARM_VCT: u8 = 0;
const CSID_ARM_ARCH_COUNTER: c_int = 1;

#[no_mangle]
pub unsafe extern "C" fn viortc_hw_xtstamp_params(
    hw_counter: *mut u8,
    cs_id: *mut c_int,
) -> c_int {
    *hw_counter = VIRTIO_RTC_COUNTER_ARM_VCT;
    *cs_id = CSID_ARM_ARCH_COUNTER;
    0
}
