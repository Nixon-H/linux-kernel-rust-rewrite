// SPDX-License-Identifier: GPL-2.0+
//! Object-verified transcription of Linux 7.3.7 `lib/logic_pio.c`.
//!
//! Logical PIO range registry. On x86 the CONFIG_INDIRECT_PIO/PCI_IOBASE
//! in/out export family compiles out entirely — object surface is the six
//! registry/translation functions only (0 exports, verified).
//!
//! Compositions object-verified against pristine:
//! - LIST_HEAD(io_range_list): self-referential quad pair in .data align 16
//! - DEFINE_MUTEX(io_range_mutex): 24 zeroed bytes .bss (this config)
//! - rcu_read_lock: incq %gs:__preempt_count — fully inlined, no barrier
//! - rcu_read_unlock: decq + zero-test + preempt_schedule_thunk slow path

#![allow(dead_code)]
#![allow(non_snake_case)]

use core::ffi::c_void;

extern "C" {
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
    fn synchronize_rcu();
    fn _printk(fmt: *const u8, ...) -> i32;
    fn __list_add_valid_or_report(new: *mut c_void, prev: *mut c_void, next: *mut c_void) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut c_void) -> bool;
    fn preempt_schedule_thunk();
    static io_range_list: u64;
    static io_range_mutex: u8;
}

const LOGIC_PIO_CPU_MMIO: u64 = 0;
const LOGIC_PIO_INDIRECT: u64 = 1;
// object-verify below: MMIO_UPPER_LIMIT/IO_SPACE_LIMIT cmp immediates
const MMIO_UPPER_LIMIT: u64 = 0xffff_ffff;
const IO_SPACE_LIMIT: u64 = 0xffff;
const SZ_64K: u64 = 0x10000;

const EINVAL: i32 = 22;
const EFAULT: i32 = 14;
const E2BIG: i32 = 7;
const EEXIST: i32 = 17;

core::arch::global_asm!(
    ".section .data, \"aw\"",
    ".balign 16",
    ".globl io_range_list",
    "io_range_list:",
    ".quad io_range_list",
    ".quad io_range_list",
    ".previous",
    ".section .bss, \"aw\", @nobits",
    ".balign 16",
    ".globl io_range_mutex",
    "io_range_mutex:",
    ".zero 24",
    ".previous",
);

/// struct logic_pio_hwaddr — header-exact layout mirror.
#[repr(C)]
pub struct LogicPioHwaddr {
    /// list_head pair at offset 0 — container_of base
    pub list: [u64; 2],
    /// FW node handle
    pub fwnode: *const c_void,
    /// hardware start
    pub hw_start: u64,
    /// logical IO start
    pub io_start: u64,
    /// range size
    pub size: u64,
    /// range flags
    pub flags: u64,
    /// host cookie
    pub hostdata: *mut c_void,
    /// host ops
    pub ops: *const c_void,
}

#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

// oracle emits __rcu_read_unlock as a LOCAL out-of-line function — multiple
// translation units instantiate it independently, so no_mangle (global binding)
// collides at link time. Correct composition: global_asm emission without
// .globl — local binding, exact name, exact instruction sequence.
core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".type __rcu_read_unlock,@function",
    "__rcu_read_unlock:",
    "dec qword ptr gs:[rip + __preempt_count]",
    "jne 2f",
    "call preempt_schedule_thunk",
    "2:",
    "ret",
    ".size __rcu_read_unlock, .-__rcu_read_unlock",
    ".popsection",
);

extern "C" {
    fn __rcu_read_unlock();
}

#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe { __rcu_read_unlock() }
}

#[inline]
fn in_range(val: u64, start: u64, len: u64) -> bool {
    val.wrapping_sub(start) < len
}

/// logic_pio_register_range — register a logical PIO range.
#[no_mangle]
pub unsafe extern "C" fn logic_pio_register_range(new_range: *mut LogicPioHwaddr) -> i32 {
    unsafe {
        let mut ret: i32 = 0;
        let mut mmio_end: u64 = 0;
        let mut iio_sz: u64 = MMIO_UPPER_LIMIT;

        if new_range.is_null()
            || (*new_range).fwnode.is_null()
            || (*new_range).size == 0
            || ((*new_range).flags == LOGIC_PIO_INDIRECT && (*new_range).ops.is_null())
        {
            return -EINVAL;
        }

        let start = (*new_range).hw_start;
        let end = (*new_range).hw_start.wrapping_add((*new_range).size);

        mutex_lock(&raw const io_range_mutex as *mut c_void);

        let head = &raw const io_range_list as *mut u64;
        let mut pos = core::ptr::read_volatile(head);
        'reg: {
            while pos != head as u64 {
                let range = pos as *mut LogicPioHwaddr;
                if (*range).fwnode == (*new_range).fwnode {
                    ret = -EEXIST;
                    break 'reg;
                }
                if (*range).flags == LOGIC_PIO_CPU_MMIO && (*new_range).flags == LOGIC_PIO_CPU_MMIO {
                    if start >= (*range).hw_start.wrapping_add((*range).size) || end < (*range).hw_start {
                        mmio_end = (*range).io_start.wrapping_add((*range).size);
                    } else {
                        ret = -EFAULT;
                        break 'reg;
                    }
                } else if (*range).flags == LOGIC_PIO_INDIRECT && (*new_range).flags == LOGIC_PIO_INDIRECT {
                    iio_sz = iio_sz.wrapping_add((*range).size);
                }
                pos = core::ptr::read_volatile(pos as *mut u64);
            }

            if (*new_range).flags == LOGIC_PIO_CPU_MMIO {
                if mmio_end.wrapping_add((*new_range).size).wrapping_sub(1) > MMIO_UPPER_LIMIT {
                    if mmio_end.wrapping_add(SZ_64K).wrapping_sub(1) > MMIO_UPPER_LIMIT {
                        ret = -E2BIG;
                        break 'reg;
                    }
                    (*new_range).size = SZ_64K;
                    _printk(c"\x014LOGIC PIO: Requested IO range too big, new size set to 64K\n".as_ptr() as *const u8);
                }
                (*new_range).io_start = mmio_end;
            } else if (*new_range).flags == LOGIC_PIO_INDIRECT {
                if iio_sz.wrapping_add((*new_range).size).wrapping_sub(1) > IO_SPACE_LIMIT {
                    ret = -E2BIG;
                    break 'reg;
                }
                (*new_range).io_start = iio_sz;
            } else {
                ret = -EINVAL;
                break 'reg;
            }

            // list_add_tail_rcu(&new_range->list, &io_range_list): insert before head
            let n = &raw mut (*new_range).list as *mut u64;
            let prev = core::ptr::read_volatile(head.add(1));
            if __list_add_valid_or_report(n as *mut c_void, prev as *mut c_void, head as *mut c_void) {
                core::ptr::write_volatile(n, head as u64);
                core::ptr::write_volatile(n.add(1), prev);
                core::ptr::write_volatile((prev as *mut u64).add(1), n as u64);
                core::ptr::write_volatile(head.add(1), n as u64);
            }
        }

        mutex_unlock(&raw const io_range_mutex as *mut c_void);
        ret
    }
}

/// logic_pio_unregister_range — unregister a range.
#[no_mangle]
pub unsafe extern "C" fn logic_pio_unregister_range(range: *mut LogicPioHwaddr) {
    unsafe {
        mutex_lock(&raw const io_range_mutex as *mut c_void);
        let entry = &raw mut (*range).list as *mut u64;
        if __list_del_entry_valid_or_report(entry as *mut c_void) {
            let next = core::ptr::read_volatile(entry);
            let prev = core::ptr::read_volatile(entry.add(1));
            core::ptr::write_volatile(prev as *mut u64, next);
            core::ptr::write_volatile((next as *mut u64).add(1), prev);
        }
        mutex_unlock(&raw const io_range_mutex as *mut c_void);
        synchronize_rcu();
    }
}

/// find_io_range_by_fwnode — find range for FW node.
#[no_mangle]
pub unsafe extern "C" fn find_io_range_by_fwnode(fwnode: *const c_void) -> *mut LogicPioHwaddr {
    unsafe {
        let mut found: *mut LogicPioHwaddr = core::ptr::null_mut();
        rcu_read_lock();
        let head = &raw const io_range_list as *mut u64;
        let mut pos = core::ptr::read_volatile(head);
        while pos != head as u64 {
            let range = pos as *mut LogicPioHwaddr;
            if (*range).fwnode == fwnode {
                found = range;
                break;
            }
            pos = core::ptr::read_volatile(pos as *mut u64);
        }
        rcu_read_unlock();
        found
    }
}

unsafe fn find_io_range(pio: u64) -> *mut LogicPioHwaddr {
    unsafe {
        let mut found: *mut LogicPioHwaddr = core::ptr::null_mut();
        rcu_read_lock();
        let head = &raw const io_range_list as *mut u64;
        let mut pos = core::ptr::read_volatile(head);
        while pos != head as u64 {
            let range = pos as *mut LogicPioHwaddr;
            if in_range(pio, (*range).io_start, (*range).size) {
                found = range;
                break;
            }
            pos = core::ptr::read_volatile(pos as *mut u64);
        }
        rcu_read_unlock();

        if found.is_null() {
            _printk(c"\x013LOGIC PIO: PIO entry token 0x%lx invalid\n".as_ptr() as *const u8, pio);
        }
        found
    }
}

/// logic_pio_to_hwaddr — translate logical PIO to HW address.
#[no_mangle]
pub unsafe extern "C" fn logic_pio_to_hwaddr(pio: u64) -> u64 {
    unsafe {
        let range = find_io_range(pio);
        if !range.is_null() {
            return (*range).hw_start.wrapping_add(pio).wrapping_sub((*range).io_start);
        }
        !0u64
    }
}

/// logic_pio_trans_hwaddr — translate HW address to logical PIO.
#[no_mangle]
pub unsafe extern "C" fn logic_pio_trans_hwaddr(fwnode: *const c_void, addr: u64, size: u64) -> u64 {
    unsafe {
        let range = find_io_range_by_fwnode(fwnode);
        if range.is_null() || (*range).flags == LOGIC_PIO_CPU_MMIO {
            _printk(c"\x013LOGIC PIO: IO range not found or invalid\n".as_ptr() as *const u8);
            return !0u64;
        }
        if (*range).size < size {
            _printk(c"\x013LOGIC PIO: resource size %pa cannot fit in IO range size %pa\n".as_ptr() as *const u8, &size as *const u64, &(*range).size as *const u64);
            return !0u64;
        }
        addr.wrapping_sub((*range).hw_start).wrapping_add((*range).io_start)
    }
}

/// logic_pio_trans_cpuaddr — translate cpuaddr to logical PIO.
#[no_mangle]
pub unsafe extern "C" fn logic_pio_trans_cpuaddr(addr: u64) -> u64 {
    unsafe {
        let head = &raw const io_range_list as *mut u64;
        rcu_read_lock();
        let mut pos = core::ptr::read_volatile(head);
        while pos != head as u64 {
            let range = pos as *mut LogicPioHwaddr;
            if (*range).flags == LOGIC_PIO_CPU_MMIO && in_range(addr, (*range).hw_start, (*range).size) {
                let cpuaddr = addr.wrapping_sub((*range).hw_start).wrapping_add((*range).io_start);
                rcu_read_unlock();
                return cpuaddr;
            }
            pos = core::ptr::read_volatile(pos as *mut u64);
        }
        rcu_read_unlock();
        _printk(c"\x013LOGIC PIO: addr %pa not registered in io_range_list\n".as_ptr() as *const u8, &addr as *const u64);
        !0u64
    }
}
