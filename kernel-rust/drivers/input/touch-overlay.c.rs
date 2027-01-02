// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of drivers/input/touch-overlay.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_char, c_int, c_uint, c_void};

const EINVAL: c_int = -22;
const ENOMEM: c_int = -12;
const EV_KEY: c_uint = 1;
const GFP_KERNEL: c_uint = 0xcc0;
const GFP_KERNEL_ZERO: c_uint = 0xdc0;
const INPUT_DEV_PARENT: usize = 0x258;
const INPUT_DEV_MT: usize = 0x140;
const MT_FRAME: usize = 0x10;
const MT_SLOTS: usize = 0x58;
const MT_SLOT_SIZE: usize = 0x40;

#[repr(C)]
pub struct ListHead {
    pub next: *mut ListHead,
    pub prev: *mut ListHead,
}

#[repr(C)]
pub struct TouchOverlaySegment {
    pub list: ListHead,
    pub x_origin: u32,
    pub y_origin: u32,
    pub x_size: u32,
    pub y_size: u32,
    pub key: u32,
    pub pressed: bool,
    pub slot: c_int,
}

#[repr(C)]
pub struct InputMtPos {
    pub x: i16,
    pub y: i16,
}

extern "C" {
    fn device_get_named_child_node(dev: *mut c_void, name: *const c_char) -> *mut c_void;
    fn fwnode_get_next_available_child_node(
        fwnode: *mut c_void,
        child: *mut c_void,
    ) -> *mut c_void;
    fn devm_kmalloc(dev: *mut c_void, size: usize, gfp: c_uint) -> *mut c_void;
    fn fwnode_property_read_u32_array(
        fwnode: *mut c_void,
        propname: *const c_char,
        val: *mut u32,
        nval: usize,
    ) -> c_int;
    fn input_set_capability(dev: *mut c_void, type_: c_uint, code: c_uint);
    fn input_event(dev: *mut c_void, type_: c_uint, code: c_uint, value: c_int);
}

#[inline(always)]
unsafe fn fwnode_handle_put(fwnode: *mut c_void) {
    if fwnode.is_null() || (fwnode as usize) >= 0xffff_ffff_ffff_f001usize {
        return;
    }
    let ops = *((fwnode as *const u8).add(8) as *const *mut c_void);
    if ops.is_null() {
        return;
    }
    let release = *((ops as *const u8).add(8) as *const *const c_void);
    if release.is_null() {
        return;
    }
    let func: unsafe extern "C" fn(*mut c_void) = core::mem::transmute(release);
    func(fwnode);
}

#[inline(always)]
unsafe fn input_mt_ptr(input: *mut c_void) -> *mut u8 {
    *((input as *const u8).add(INPUT_DEV_MT) as *const *mut u8)
}

#[inline(always)]
unsafe fn mt_frame(mt: *mut u8) -> u32 {
    *(mt.add(MT_FRAME) as *const u32)
}

#[inline(always)]
unsafe fn mt_slot(mt: *mut u8, slot: c_int) -> *mut u8 {
    mt.add(MT_SLOTS).offset((slot as isize).wrapping_mul(MT_SLOT_SIZE as isize))
}

#[inline(always)]
unsafe fn input_mt_is_used(mt: *mut u8, slot: *mut u8) -> bool {
    *(slot as *const u32) == mt_frame(mt)
}

#[inline(always)]
unsafe fn touch_overlay_segment_event(
    seg: *const TouchOverlaySegment,
    pos: *const InputMtPos,
) -> bool {
    let x = (*pos).x as i32 as u32;
    let y = (*pos).y as i32 as u32;
    x >= (*seg).x_origin
        && x < (*seg).x_origin.wrapping_add((*seg).x_size)
        && y >= (*seg).y_origin
        && y < (*seg).y_origin.wrapping_add((*seg).y_size)
}

#[inline(always)]
unsafe fn touch_overlay_get_segment(
    segment_node: *mut c_void,
    segment: *mut TouchOverlaySegment,
    input: *mut c_void,
) -> c_int {
    let error = fwnode_property_read_u32_array(
        segment_node,
        b"x-origin\0".as_ptr() as *const c_char,
        core::ptr::addr_of_mut!((*segment).x_origin),
        1,
    );
    if error != 0 {
        return error;
    }
    let error = fwnode_property_read_u32_array(
        segment_node,
        b"y-origin\0".as_ptr() as *const c_char,
        core::ptr::addr_of_mut!((*segment).y_origin),
        1,
    );
    if error != 0 {
        return error;
    }
    let error = fwnode_property_read_u32_array(
        segment_node,
        b"x-size\0".as_ptr() as *const c_char,
        core::ptr::addr_of_mut!((*segment).x_size),
        1,
    );
    if error != 0 {
        return error;
    }
    let error = fwnode_property_read_u32_array(
        segment_node,
        b"y-size\0".as_ptr() as *const c_char,
        core::ptr::addr_of_mut!((*segment).y_size),
        1,
    );
    if error != 0 {
        return error;
    }
    let error = fwnode_property_read_u32_array(
        segment_node,
        b"linux,code\0".as_ptr() as *const c_char,
        core::ptr::addr_of_mut!((*segment).key),
        1,
    );
    if error == 0 {
        input_set_capability(input, EV_KEY, (*segment).key);
    } else if error != EINVAL {
        return error;
    }
    0
}

#[inline(always)]
unsafe fn list_add_tail(new: *mut ListHead, head: *mut ListHead) {
    let prev = (*head).prev;
    (*new).next = head;
    (*new).prev = prev;
    (*prev).next = new;
    (*head).prev = new;
}

#[inline(always)]
unsafe fn touch_overlay_event_on_ts(
    list: *mut ListHead,
    pos: *mut InputMtPos,
) -> bool {
    let mut ptr = (*list).next;
    while ptr != list {
        let segment = ptr as *mut TouchOverlaySegment;
        if (*segment).key == 0 {
            if touch_overlay_segment_event(segment, pos) {
                (*pos).x = ((*pos).x as i32).wrapping_sub((*segment).x_origin as i32) as i16;
                (*pos).y = ((*pos).y as i32).wrapping_sub((*segment).y_origin as i32) as i16;
                return true;
            }
            return false;
        }
        ptr = (*ptr).next;
    }
    true
}

#[inline(always)]
unsafe fn touch_overlay_button_event(
    input: *mut c_void,
    segment: *mut TouchOverlaySegment,
    pos: *mut InputMtPos,
    slot: c_int,
) -> bool {
    let mt = input_mt_ptr(input);
    let s = mt_slot(mt, slot);
    let button_contact = touch_overlay_segment_event(segment, pos);
    if (*segment).slot == slot && (*segment).pressed {
        if !button_contact {
            input_event(input, EV_KEY, (*segment).key, 0);
            (*segment).pressed = false;
            return false;
        }
        *(s as *mut u32) = mt_frame(mt);
        return true;
    } else if button_contact {
        input_event(input, EV_KEY, (*segment).key, 1);
        *(s as *mut u32) = mt_frame(mt);
        (*segment).slot = slot;
        (*segment).pressed = true;
        return true;
    }
    false
}

#[no_mangle]
pub unsafe extern "C" fn touch_overlay_map(
    list: *mut ListHead,
    input: *mut c_void,
) -> c_int {
    let dev = *((input as *const u8).add(INPUT_DEV_PARENT) as *const *mut c_void);
    let overlay = device_get_named_child_node(dev, b"touch-overlay\0".as_ptr() as *const c_char);
    if overlay.is_null() {
        return 0;
    }
    let mut fw_segment = fwnode_get_next_available_child_node(overlay, core::ptr::null_mut());
    while !fw_segment.is_null() {
        let segment = devm_kmalloc(dev, core::mem::size_of::<TouchOverlaySegment>(), GFP_KERNEL_ZERO)
            as *mut TouchOverlaySegment;
        if segment.is_null() {
            fwnode_handle_put(fw_segment);
            fwnode_handle_put(overlay);
            return ENOMEM;
        }
        let error = touch_overlay_get_segment(fw_segment, segment, input);
        if error != 0 {
            fwnode_handle_put(fw_segment);
            fwnode_handle_put(overlay);
            return error;
        }
        list_add_tail(core::ptr::addr_of_mut!((*segment).list), list);
        fw_segment = fwnode_get_next_available_child_node(overlay, fw_segment);
    }
    fwnode_handle_put(overlay);
    0
}

#[no_mangle]
pub unsafe extern "C" fn touch_overlay_get_touchscreen_abs(
    list: *mut ListHead,
    x: *mut u16,
    y: *mut u16,
) {
    let mut ptr = (*list).next;
    while ptr != list {
        let segment = ptr as *mut TouchOverlaySegment;
        if (*segment).key == 0 {
            *x = (*segment).x_size.wrapping_sub(1) as u16;
            *y = (*segment).y_size.wrapping_sub(1) as u16;
            break;
        }
        ptr = (*ptr).next;
    }
}

#[no_mangle]
pub unsafe extern "C" fn touch_overlay_mapped_touchscreen(list: *mut ListHead) -> bool {
    let mut ptr = (*list).next;
    while ptr != list {
        let segment = ptr as *mut TouchOverlaySegment;
        if (*segment).key == 0 {
            return true;
        }
        ptr = (*ptr).next;
    }
    false
}

#[no_mangle]
pub unsafe extern "C" fn touch_overlay_sync_frame(
    list: *mut ListHead,
    input: *mut c_void,
) {
    let mt = input_mt_ptr(input);
    let mut ptr = (*list).next;
    while ptr != list {
        let segment = ptr as *mut TouchOverlaySegment;
        if (*segment).key != 0 {
            let s = mt_slot(mt, (*segment).slot);
            if !input_mt_is_used(mt, s) && (*segment).pressed {
                input_event(input, EV_KEY, (*segment).key, 0);
                (*segment).pressed = false;
            }
        }
        ptr = (*ptr).next;
    }
}

#[no_mangle]
pub unsafe extern "C" fn touch_overlay_process_contact(
    list: *mut ListHead,
    input: *mut c_void,
    pos: *mut InputMtPos,
    slot: c_int,
) -> bool {
    let mut ptr = (*list).next;
    while ptr != list {
        let segment = ptr as *mut TouchOverlaySegment;
        if (*segment).key != 0 && touch_overlay_button_event(input, segment, pos, slot) {
            return true;
        }
        ptr = (*ptr).next;
    }
    !touch_overlay_event_on_ts(list, pos)
}

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    ".type __export_symbol_touch_overlay_map,@object",
    "__export_symbol_touch_overlay_map:",
    ".size __export_symbol_touch_overlay_map,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_touch_overlay_get_touchscreen_abs,@object",
    "__export_symbol_touch_overlay_get_touchscreen_abs:",
    ".size __export_symbol_touch_overlay_get_touchscreen_abs,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_touch_overlay_mapped_touchscreen,@object",
    "__export_symbol_touch_overlay_mapped_touchscreen:",
    ".size __export_symbol_touch_overlay_mapped_touchscreen,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_touch_overlay_sync_frame,@object",
    "__export_symbol_touch_overlay_sync_frame:",
    ".size __export_symbol_touch_overlay_sync_frame,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_touch_overlay_process_contact,@object",
    "__export_symbol_touch_overlay_process_contact:",
    ".size __export_symbol_touch_overlay_process_contact,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,touch_overlay_map+0x0",
    ".reloc 0x18,R_X86_64_64,touch_overlay_get_touchscreen_abs+0x0",
    ".reloc 0x28,R_X86_64_64,touch_overlay_mapped_touchscreen+0x0",
    ".reloc 0x38,R_X86_64_64,touch_overlay_sync_frame+0x0",
    ".reloc 0x48,R_X86_64_64,touch_overlay_process_contact+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_touch_overlay_map_336,@object",
    "__UNIQUE_ID_addressable_touch_overlay_map_336:",
    ".size __UNIQUE_ID_addressable_touch_overlay_map_336,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_touch_overlay_get_touchscreen_abs_337,@object",
    "__UNIQUE_ID_addressable_touch_overlay_get_touchscreen_abs_337:",
    ".size __UNIQUE_ID_addressable_touch_overlay_get_touchscreen_abs_337,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_touch_overlay_mapped_touchscreen_338,@object",
    "__UNIQUE_ID_addressable_touch_overlay_mapped_touchscreen_338:",
    ".size __UNIQUE_ID_addressable_touch_overlay_mapped_touchscreen_338,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_touch_overlay_sync_frame_339,@object",
    "__UNIQUE_ID_addressable_touch_overlay_sync_frame_339:",
    ".size __UNIQUE_ID_addressable_touch_overlay_sync_frame_339,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_touch_overlay_process_contact_340,@object",
    "__UNIQUE_ID_addressable_touch_overlay_process_contact_340:",
    ".size __UNIQUE_ID_addressable_touch_overlay_process_contact_340,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,touch_overlay_map+0x0",
    ".reloc 0x8,R_X86_64_64,touch_overlay_get_touchscreen_abs+0x0",
    ".reloc 0x10,R_X86_64_64,touch_overlay_mapped_touchscreen+0x0",
    ".reloc 0x18,R_X86_64_64,touch_overlay_sync_frame+0x0",
    ".reloc 0x20,R_X86_64_64,touch_overlay_process_contact+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".type __UNIQUE_ID_modinfo_341,@object",
    "__UNIQUE_ID_modinfo_341:",
    ".size __UNIQUE_ID_modinfo_341,0x29",
    ".byte 0x69,0x6e,0x70,0x75,0x74,0x5f,0x63,0x6f,0x72,0x65,0x2e,0x66,0x69,0x6c,0x65,0x3d",
    ".byte 0x64,0x72,0x69,0x76,0x65,0x72,0x73,0x2f,0x69,0x6e,0x70,0x75,0x74,0x2f,0x69,0x6e",
    ".byte 0x70,0x75,0x74,0x2d,0x63,0x6f,0x72,0x65,0x00",
    ".type __UNIQUE_ID_modinfo_342,@object",
    "__UNIQUE_ID_modinfo_342:",
    ".size __UNIQUE_ID_modinfo_342,0x17",
    ".byte 0x69,0x6e,0x70,0x75,0x74,0x5f,0x63,0x6f,0x72,0x65,0x2e,0x6c,0x69,0x63,0x65,0x6e",
    ".byte 0x73,0x65,0x3d,0x47,0x50,0x4c,0x00",
    ".type __UNIQUE_ID_modinfo_343,@object",
    "__UNIQUE_ID_modinfo_343:",
    ".size __UNIQUE_ID_modinfo_343,0x4d",
    ".byte 0x69,0x6e,0x70,0x75,0x74,0x5f,0x63,0x6f,0x72,0x65,0x2e,0x64,0x65,0x73,0x63,0x72",
    ".byte 0x69,0x70,0x74,0x69,0x6f,0x6e,0x3d,0x48,0x65,0x6c,0x70,0x65,0x72,0x20,0x66,0x75",
    ".byte 0x6e,0x63,0x74,0x69,0x6f,0x6e,0x73,0x20,0x66,0x6f,0x72,0x20,0x6f,0x76,0x65,0x72",
    ".byte 0x6c,0x61,0x79,0x20,0x6f,0x62,0x6a,0x65,0x63,0x74,0x73,0x20,0x6f,0x6e,0x20,0x74",
    ".byte 0x6f,0x75,0x63,0x68,0x20,0x64,0x65,0x76,0x69,0x63,0x65,0x73,0x00",
    ".popsection",
);
