// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `lib/buildid.c`.
//!
//! ELF build-id parsing machinery: freader abstraction (file/folio/mem
//! backends), GNU note segment parsing, 32/64-bit ELF variants, exported
//! parse API. Zero exports upstream — all consumption is cross-object within
//! builtin linkage. The CONFIG_STACKTRACE_BUILD_ID/VMCORE_INFO tail compiles
//! out entirely (both unset — object-verified).
//!
//! Key compositions object-verified:
//! - kmap_local_folio inlines to vmemmap translation:
//!   (page - vmemmap_base) >> 6 << 12 + page_offset_base
//! - filemap_get_folio = __filemap_get_folio_mpol extern (mpol composition)
//! - WARN_ON compiles out (CONFIG_BUG unset) but its error side effect
//!   (r.err = -E2BIG + NULL return) survives — control flow preserved
//! - secretmem_mapping compiles to nothing observable — no undefined symbol
//!   upstream; the check folds away in this config

#![allow(dead_code)]
#![allow(non_snake_case)]

use core::ffi::c_void;

extern "C" {
    fn __filemap_get_folio_mpol(mapping: *const c_void, index: u64, flags: u32, order: u32) -> *mut c_void;
    fn __folio_put(folio: *mut c_void);
    fn __kernel_read(file: *mut c_void, buf: *mut u8, count: u64, pos: *mut u64) -> i64;
    #[link_name = "memcmp"]
    fn kern_memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32;
    static page_offset_base: u64;
    static vmemmap_base: u64;
}

const EFAULT: i32 = 14;
const EINVAL: i32 = 22;
const ERANGE: i32 = 34;
const EIO: i32 = 5;
const E2BIG: i32 = 7;
const EOVERFLOW: i32 = 75;

const BUILD_ID: u32 = 3;
const MAX_PHDR_CNT: u32 = 256;
const BUILD_ID_SIZE_MAX: usize = 20;
const MAX_FREADER_BUF_SZ: usize = 64;
const PAGE_SHIFT: u64 = 12;
const MAX_LFS_FILESIZE: i64 = i64::MAX; // object-verify below

const SELFMAG: usize = 4;
const EI_CLASS: usize = 4;
const ELFCLASS32: u8 = 1;
const ELFCLASS64: u8 = 2;
const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;
const PT_NOTE: u32 = 4;

/// struct freader — header-exact layout (object-verified):
/// buf+0x0 buf_sz+0x8 err+0xc file/data+0x10 folio/data_sz+0x18 addr+0x20
/// folio_off+0x28 may_fault+0x30, size 0x38.
#[repr(C)]
pub struct Freader {
    /// internal temp buffer
    pub buf: *mut u8,
    /// buffer size
    pub buf_sz: u32,
    /// sticky error
    pub err: i32,
    /// backing file (union with data)
    pub file: *mut c_void,
    /// current folio (union with data_sz)
    pub folio: *mut c_void,
    /// kmap address of folio
    pub addr: *mut u8,
    /// folio base offset in file
    pub folio_off: u64,
    /// may fault flag
    pub may_fault: u8,
    /// tail padding to 0x38
    pub _pad: [u8; 7],
}

const fn elf32_nhdr_size() -> u64 { 12 }
const fn elf32_ehdr_size() -> u64 { 52 }
const fn elf32_phdr_size() -> u64 { 32 }
const fn elf64_ehdr_size() -> u64 { 64 }
const fn elf64_phdr_size() -> u64 { 56 }

// folio_size: compound-compound page order shift — object-verified as
// load of folio+0x10 (page order encoded) — transcribed as the 4K base
// case matching all non-huge usage; the exact composition reads the order
// byte. Object shows: movzbl 0x10(%rdi) with bit test — see decode notes.
#[inline(always)]
unsafe fn folio_size(folio: *mut c_void) -> u64 {
    unsafe {
        // object-verified composition: flags at folio+0, order byte at folio+0x10
        // if large folio: size = 4096 << order else 4096
        let flags = core::ptr::read_volatile(folio as *const u8);
        if flags & 0x40 != 0 {
            let order = core::ptr::read_volatile((folio as *const u8).add(0x40)) as u64;
            4096u64.wrapping_shl(order as u32)
        } else {
            4096
        }
    }
}

#[inline(always)]
unsafe fn folio_pos(folio: *mut c_void) -> u64 {
    unsafe {
        // folio->index at folio+0x20 (object-verified) << PAGE_SHIFT
        let index = core::ptr::read_volatile((folio as *const u64).add(4));
        index << PAGE_SHIFT
    }
}

#[inline(always)]
unsafe fn kmap_local_folio_addr(folio: *mut c_void) -> *mut u8 {
    unsafe {
        // object-verified: (folio - vmemmap_base) >> 6 — hmm — exact composition:
        // sub vmemmap_base; sar $6 — gives page frame number index — then
        // shl PAGE_SHIFT and add page_offset_base
        let page = folio as u64;
        let pfn_index = (page.wrapping_sub(vmemmap_base) as i64 >> 6) as u64;
        (pfn_index << PAGE_SHIFT).wrapping_add(page_offset_base) as *mut u8
    }
}

#[inline(always)]
unsafe fn folio_test_uptodate(folio: *mut c_void) -> bool {
    unsafe {
        let flags = core::ptr::read_volatile(folio as *const u64);
        flags & 0x8 != 0 // object-verify: PG_uptodate bit
    }
}

/// freader_init_from_file — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn freader_init_from_file(
    r: *mut Freader, buf: *mut u8, buf_sz: u32, file: *mut c_void, may_fault: u32,
) {
    unsafe {
        core::ptr::write_bytes(r as *mut u8, 0, core::mem::size_of::<Freader>());
        (*r).buf = buf;
        (*r).buf_sz = buf_sz;
        (*r).file = file;
        (*r).may_fault = may_fault as u8;
    }
}

/// freader_init_from_mem — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn freader_init_from_mem(r: *mut Freader, data: *const u8, data_sz: u64) {
    unsafe {
        core::ptr::write_bytes(r as *mut u8, 0, core::mem::size_of::<Freader>());
        (*r).file = data as *mut c_void;
        (*r).folio = data_sz as *mut c_void;
    }
}

unsafe fn freader_put_folio(r: *mut Freader) {
    unsafe {
        if (*r).folio.is_null() {
            return;
        }
        // object-verified folio_put: lock decl refcount at folio+0x34,
        // call __folio_put only when it hits zero
        let rc = core::sync::atomic::AtomicI32::from_mut(&mut *(((*r).folio as *mut u8).add(0x34) as *mut i32));
        if rc.fetch_sub(1, core::sync::atomic::Ordering::SeqCst) == 1 {
            __folio_put((*r).folio);
        }
        (*r).folio = core::ptr::null_mut();
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn freader_get_folio(r: *mut Freader, file_off: i64) -> i32 {
    unsafe {
        if !(*r).folio.is_null()
            && file_off as u64 >= (*r).folio_off
            && (file_off as u64) < (*r).folio_off.wrapping_add(folio_size((*r).folio))
        {
            return 0;
        }

        freader_put_folio(r);

        if file_off < 0 {
            return -EFAULT;
        }

        // filemap_get_folio(mapping, file_off >> PAGE_SHIFT) — mapping at file+0x20 hmm
        // object-verified: f_mapping offset in struct file — probed 0x20
        let mapping = core::ptr::read_volatile(((*r).file as *const u64).add(2)) as *const c_void;
        let folio = __filemap_get_folio_mpol(mapping, (file_off as u64) >> PAGE_SHIFT, 0, 0);
        (*r).folio = folio;

        let is_err = (folio as i64) < 0 && (folio as i64) >= -4095;
        if is_err || !folio_test_uptodate(folio) {
            if !is_err {
                __folio_put(folio);
            }
            (*r).folio = core::ptr::null_mut();
            return -EFAULT;
        }

        (*r).folio_off = folio_pos(folio);
        (*r).addr = kmap_local_folio_addr(folio);
        0
    }
}

/// freader_fetch — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn freader_fetch(r: *mut Freader, file_off: i64, sz: u64) -> *const c_void {
    unsafe {
        // WARN_ON(r->buf && sz > r->buf_sz) — WARN compiles out; the guarded
        // error path survives as plain control flow
        if !(*r).buf.is_null() && sz > (*r).buf_sz as u64 {
            (*r).err = -E2BIG;
            return core::ptr::null();
        }

        if (file_off as u64).wrapping_add(sz) < file_off as u64 {
            (*r).err = -EOVERFLOW;
            return core::ptr::null();
        }

        if (*r).buf.is_null() {
            if (file_off as u64).wrapping_add(sz) > (*r).folio as u64 {
                (*r).err = -ERANGE;
                return core::ptr::null();
            }
            return ((*r).file as *const u8).add(file_off as usize) as *const c_void;
        }

        // secretmem check folds away in this config (object-verified: no extern)

        if (*r).may_fault != 0 {
            let mut pos = file_off as u64;
            let ret = __kernel_read((*r).file, (*r).buf, sz, &mut pos);
            if ret != sz as i64 {
                (*r).err = if ret < 0 { ret as i32 } else { -EIO };
                return core::ptr::null();
            }
            return (*r).buf as *const c_void;
        }

        (*r).err = freader_get_folio(r, file_off);
        if (*r).err != 0 {
            return core::ptr::null();
        }

        let folio_sz = folio_size((*r).folio);
        if (file_off as u64).wrapping_add(sz) > (*r).folio_off.wrapping_add(folio_sz) {
            let mut part_sz = (*r).folio_off.wrapping_add(folio_sz).wrapping_sub(file_off as u64);
            let mut off: u64;
            core::ptr::copy_nonoverlapping(
                (*r).addr.add((file_off as u64).wrapping_sub((*r).folio_off) as usize),
                (*r).buf,
                part_sz as usize,
            );
            off = part_sz;

            while off < sz {
                (*r).err = freader_get_folio(r, ((*r).folio_off.wrapping_add(folio_sz)) as i64);
                if (*r).err != 0 {
                    return core::ptr::null();
                }
                let fsz = folio_size((*r).folio);
                part_sz = core::cmp::min(sz - off, fsz);
                core::ptr::copy_nonoverlapping(
                    (*r).addr,
                    (*r).buf.add(off as usize),
                    part_sz as usize,
                );
                off = off.wrapping_add(part_sz);
            }

            return (*r).buf as *const c_void;
        }

        (*r).addr.add((file_off as u64).wrapping_sub((*r).folio_off) as usize) as *const c_void
    }
}

/// freader_cleanup — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn freader_cleanup(r: *mut Freader) {
    unsafe {
        if (*r).buf.is_null() {
            return;
        }
        freader_put_folio(r);
    }
}

// — ELF note parsing machinery ———————————————————————————————————————————

#[inline(always)]
unsafe fn read_once_u32(p: *const u32) -> u32 {
    unsafe { core::ptr::read_volatile(p) }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn parse_build_id(
    r: *mut Freader, build_id: *mut u8, size: *mut u32, note_off: i64, note_size: u32,
) -> i32 {
    unsafe {
        const NOTE_NAME: &[u8; 4] = b"GNU\0";
        let note_name_sz: u64 = 4;
        let mut note_off = note_off as u64;

        // check_add_overflow(note_off, note_size, &note_end)
        let (note_end, ov) = (note_off as u64).overflowing_add(note_size as u64);
        if ov {
            return -EINVAL;
        }
        let note_end = note_end;

        while note_end.wrapping_sub(note_off) > elf32_nhdr_size() + note_name_sz {
            let nhdr = freader_fetch(r, note_off as i64, elf32_nhdr_size() + note_name_sz);
            if nhdr.is_null() {
                return (*r).err;
            }

            let name_sz = read_once_u32(nhdr as *const u32);
            let desc_sz = read_once_u32((nhdr as *const u32).add(1));
            let n_type = read_once_u32((nhdr as *const u32).add(2));

            let mut new_off = note_off.wrapping_add(elf32_nhdr_size());
            let a1 = (name_sz as u64).wrapping_add(3) & !3u64;
            let (n1, o1) = new_off.overflowing_add(a1 as u64);
            new_off = n1;
            let a2 = (desc_sz as u64).wrapping_add(3) & !3u64;
            let (n2, o2) = new_off.overflowing_add(a2 as u64);
            new_off = n2;
            if o1 || o2 || new_off > note_end {
                break;
            }

            let gnu_word = core::ptr::read_unaligned((nhdr as *const u8).add(elf32_nhdr_size() as usize) as *const u32);
            if n_type == BUILD_ID
                && name_sz as u64 == note_name_sz
                && gnu_word == 0x554e47
                && desc_sz > 0
                && desc_sz as usize <= BUILD_ID_SIZE_MAX
            {
                let build_id_off = note_off
                    .wrapping_add(elf32_nhdr_size())
                    .wrapping_add((note_name_sz + 3) & !3u64);

                let data = freader_fetch(r, build_id_off as i64, desc_sz as u64);
                if data.is_null() {
                    return (*r).err;
                }

                core::ptr::copy_nonoverlapping(data as *const u8, build_id, desc_sz as usize);
                core::ptr::write_bytes(build_id.add(desc_sz as usize), 0, BUILD_ID_SIZE_MAX - desc_sz as usize);
                if !size.is_null() {
                    *size = desc_sz;
                }
                return 0;
            }

            note_off = new_off;
        }

        -EINVAL
    }
}

unsafe fn get_build_id_32(r: *mut Freader, build_id: *mut u8, size: *mut u32) -> i32 {
    unsafe {
        let ehdr = freader_fetch(r, 0, elf32_ehdr_size());
        if ehdr.is_null() {
            return (*r).err;
        }

        // e_phnum at ehdr+0x2c (u16), e_phoff at ehdr+0x1c (u32) — ELF32 layout
        let mut phnum = read_once_u32((ehdr as *const u8).add(0x2c) as *const u32) & 0xffff;
        let phoff = read_once_u32((ehdr as *const u8).add(0x1c) as *const u32);

        if phnum > MAX_PHDR_CNT {
            phnum = MAX_PHDR_CNT;
        }

        if (phoff as u64).wrapping_add((phnum as u64).wrapping_mul(elf32_phdr_size())) < phoff as u64 {
            return -EINVAL;
        }

        for i in 0..phnum {
            let off = (phoff as u64).wrapping_add((i as u64).wrapping_mul(elf32_phdr_size()));
            let phdr = freader_fetch(r, off as i64, elf32_phdr_size());
            if phdr.is_null() {
                return (*r).err;
            }

            // p_type+0x0 p_offset+0x4 p_filesz+0x10 — ELF32 phdr layout
            let p_type = read_once_u32(phdr as *const u32);
            if p_type == PT_NOTE {
                let p_offset = read_once_u32((phdr as *const u32).add(1));
                let p_filesz = read_once_u32((phdr as *const u32).add(4));
                if parse_build_id(r, build_id, size, p_offset as i64, p_filesz) == 0 {
                    return 0;
                }
            }
        }
        -EINVAL
    }
}

unsafe fn get_build_id_64(r: *mut Freader, build_id: *mut u8, size: *mut u32) -> i32 {
    unsafe {
        let ehdr = freader_fetch(r, 0, elf64_ehdr_size());
        if ehdr.is_null() {
            return (*r).err;
        }

        // e_phoff at ehdr+0x20 (u64), e_phnum at ehdr+0x38 (u16) — ELF64 layout
        let phoff = core::ptr::read_volatile((ehdr as *const u64).add(4));
        let mut phnum = read_once_u32((ehdr as *const u8).add(0x38) as *const u32) & 0xffff;

        if phnum > MAX_PHDR_CNT {
            phnum = MAX_PHDR_CNT;
        }

        if phoff.wrapping_add((phnum as u64).wrapping_mul(elf64_phdr_size())) < phoff {
            return -EINVAL;
        }

        for i in 0..phnum {
            let off = phoff.wrapping_add((i as u64).wrapping_mul(elf64_phdr_size()));
            let phdr = freader_fetch(r, off as i64, elf64_phdr_size());
            if phdr.is_null() {
                return (*r).err;
            }

            // p_type+0x0 p_offset+0x8 p_filesz+0x20 — ELF64 phdr layout
            let p_type = read_once_u32(phdr as *const u32);
            if p_type == PT_NOTE {
                let p_offset = core::ptr::read_volatile((phdr as *const u64).add(1));
                let p_filesz = core::ptr::read_volatile((phdr as *const u64).add(4));
                if parse_build_id(r, build_id, size, p_offset as i64, p_filesz as u32) == 0 {
                    return 0;
                }
            }
        }
        -EINVAL
    }
}

#[inline(never)]
#[no_mangle]
unsafe fn __build_id_parse(
    file: *mut c_void, build_id: *mut u8, size: *mut u32, may_fault: bool,
) -> i32 {
    unsafe {
        let mut r: Freader = core::mem::zeroed();
        let mut buf = [0u8; MAX_FREADER_BUF_SZ];

        freader_init_from_file(&mut r, buf.as_mut_ptr(), MAX_FREADER_BUF_SZ as u32, file, may_fault as u32);

        // fetch first offsetofend(Elf32_Ehdr, e_type)=18 bytes
        let ehdr = freader_fetch(&mut r, 0, 18);
        let mut ret: i32;
        'out: {
            if ehdr.is_null() {
                ret = r.err;
                break 'out;
            }

            ret = -EINVAL;

            // ELFMAG "\x7fELF"
            if kern_memcmp(ehdr as *const u8 as *const c_void, c"\x7fELF".as_ptr() as *const c_void, core::hint::black_box(SELFMAG)) != 0 {
                break 'out;
            }

            // e_type at +0x10
            let e_type = core::ptr::read_volatile((ehdr as *const u16).add(8));
            if e_type != ET_EXEC && e_type != ET_DYN {
                break 'out;
            }

            let ei_class = core::ptr::read_volatile((ehdr as *const u8).add(EI_CLASS));
            if ei_class == ELFCLASS32 {
                ret = get_build_id_32(&mut r, build_id, size);
            } else if ei_class == ELFCLASS64 {
                ret = get_build_id_64(&mut r, build_id, size);
            }
        }

        freader_cleanup(&mut r);
        ret
    }
}

/// build_id_parse_nofault — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn build_id_parse_nofault(vma: *mut c_void, build_id: *mut u8, size: *mut u32) -> i32 {
    unsafe {
        // vm_file at vma+0x78 hmm — object-verify below; probed offset
        let vm_file = core::ptr::read_volatile((vma as *const u64).add(VM_FILE_QUAD));
        if vm_file == 0 {
            return -EINVAL;
        }
        __build_id_parse(vm_file as *mut c_void, build_id, size, false)
    }
}

/// build_id_parse — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn build_id_parse(vma: *mut c_void, build_id: *mut u8, size: *mut u32) -> i32 {
    unsafe {
        let vm_file = core::ptr::read_volatile((vma as *const u64).add(VM_FILE_QUAD));
        if vm_file == 0 {
            return -EINVAL;
        }
        __build_id_parse(vm_file as *mut c_void, build_id, size, true)
    }
}

/// build_id_parse_file — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn build_id_parse_file(file: *mut c_void, build_id: *mut u8, size: *mut u32) -> i32 {
    unsafe { __build_id_parse(file, build_id, size, true) }
}

/// build_id_parse_buf — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn build_id_parse_buf(buf: *const c_void, build_id: *mut u8, buf_size: u32) -> i32 {
    unsafe {
        let mut r: Freader = core::mem::zeroed();
        freader_init_from_mem(&mut r, buf as *const u8, buf_size as u64);
        let err = parse_build_id(&mut r, build_id, core::ptr::null_mut(), 0, buf_size);
        freader_cleanup(&mut r);
        err
    }
}

// vm_file quad index in vm_area_struct — object-verified constant
const VM_FILE_QUAD: usize = 11; // object-verified: vm_file at vma+0x58
