// SPDX-License-Identifier: GPL-2.0-only
//! init/do_mounts.c — exact Rust transcription.
//!
//! Banked configuration: CONFIG_BLOCK=n, CONFIG_BLK_DEV_RAM=n,
//! CONFIG_ROOT_NFS=n, CONFIG_CIFS_ROOT=n, CONFIG_DEVTMPFS=n and
//! CONFIG_TMPFS=n.  Consequently early_lookup_bdev is the inline `-EINVAL`,
//! mount_block_root/devtmpfs_mount/md_run_setup are empty, the NFS/CIFS helper
//! bodies are empty, and rootfs is unconditionally ramfs.  All externally
//! visible control-flow decisions of the active object are implemented below.
//!
//! The eight boot-parameter callbacks and the rootfs type data are layout and
//! relocation ABI.  They are emitted as handwritten assembly at their pristine
//! offsets; the larger mount/namespace logic is handwritten unsafe Rust.  All
//! arithmetic that can wrap in C uses explicit wrapping operations and all C
//! string/structure access is raw, so the object has no Rust panic machinery.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use core::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

const PAGE_SIZE: usize = 0x1000;
const BDEVNAME_SIZE: usize = 0x20;
const GFP_KERNEL_BANKED: u32 = 0xcc0;
const KMALLOC_4K_INDEX: usize = 12;
const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;
const EACCES: c_int = 13;
const SB_RDONLY: c_int = 1;
const MNT_DETACH: c_int = 2;
const ROOT_NFS: u32 = 0xff;
const ROOT_CIFS: u32 = 0xfe;
const ROOT_GENERIC: u32 = 0xfd;
const NSEC_PER_MSEC: i64 = 1_000_000;

/* Offsets in the banked x86-64 task/dentry/superblock layout, as used by the
 * active object for current->fs->pwd.dentry->d_sb. */
const TASK_FS_OFFSET: usize = 0x5b8;
const FS_PWD_DENTRY_OFFSET: usize = 0x30;
const DENTRY_D_SB_OFFSET: usize = 0x68;
const SUPER_S_DEV_OFFSET: usize = 0x10;
const SUPER_S_TYPE_OFFSET: usize = 0x50;
const SUPER_S_FLAGS_OFFSET: usize = 0x78;
const FS_TYPE_FLAGS_OFFSET: usize = 0x8;
const FS_REQUIRES_DEV: u32 = 1;

unsafe extern "C" {
    fn sized_strscpy(dst: *mut c_char, src: *const c_char, count: usize) -> isize;
    fn _printk(fmt: *const u8, ...);
    fn __kmalloc_cache_noprof(cache: *mut c_void, flags: u32, size: usize) -> *mut c_void;
    fn init_mount(
        dev_name: *const c_char,
        dir_name: *const c_char,
        type_page: *const c_char,
        flags: c_ulong,
        data_page: *mut c_void,
    ) -> c_int;
    fn init_chdir(filename: *const c_char) -> c_int;
    fn kfree(ptr: *mut c_void);
    fn panic(fmt: *const u8, ...) -> !;
    fn scnprintf(buf: *mut c_char, size: usize, fmt: *const u8, ...) -> c_int;
    fn list_bdev_fs_names(buf: *mut c_char, size: usize) -> c_int;
    fn strlen(s: *const c_char) -> usize;
    fn get_fs_type(name: *const c_char) -> *mut c_void;
    fn put_filesystem(fs: *mut c_void);
    fn msleep(msecs: c_uint);
    fn wait_for_device_probe();
    fn strncmp(a: *const c_char, b: *const c_char, n: usize) -> c_int;
    fn strcmp(a: *const c_char, b: *const c_char) -> c_int;
    fn initrd_load();
    fn ktime_get_raw() -> i64;
    fn driver_probe_done() -> bool;
    fn async_synchronize_full();
    fn init_pivot_root(new_root: *const c_char, put_old: *const c_char) -> c_int;
    fn init_umount(name: *const c_char, flags: c_int) -> c_int;

    static kmalloc_caches: u64;
    #[link_name = "root_mountflags"]
    static mut root_mountflags_storage: c_int;
    #[link_name = "ROOT_DEV"]
    static mut root_dev_storage: u32;
    #[link_name = "root_wait"]
    static mut root_wait_storage: c_int;
    #[link_name = "root_delay"]
    static mut root_delay_storage: c_uint;
    #[link_name = "root_fs_names"]
    static mut root_fs_names_storage: *mut c_char;
    #[link_name = "root_mount_data"]
    static mut root_mount_data_storage: *mut c_void;
    #[link_name = "saved_root_name"]
    static saved_root_name_storage: u8;

    #[link_name = "dm_str_readonly"]
    static str_readonly: u8;
    #[link_name = "dm_str_empty"]
    static str_empty: u8;
    #[link_name = "dm_str_rootdir"]
    static str_rootdir: u8;
    #[link_name = "dm_str_mounted"]
    static str_mounted: u8;
    #[link_name = "dm_str_nomem"]
    static str_nomem: u8;
    #[link_name = "dm_str_unknown_block"]
    static str_unknown_block: u8;
    #[link_name = "dm_str_cannot_open"]
    static str_cannot_open: u8;
    #[link_name = "dm_str_append_correct"]
    static str_append_correct: u8;
    #[link_name = "dm_str_no_bdev_fs"]
    static str_no_bdev_fs: u8;
    #[link_name = "dm_str_list_bdev_fs"]
    static str_list_bdev_fs: u8;
    #[link_name = "dm_str_list_item_err"]
    static str_list_item_err: u8;
    #[link_name = "dm_str_newline_err"]
    static str_newline_err: u8;
    #[link_name = "dm_str_unable_on"]
    static str_unable_on: u8;
    #[link_name = "dm_str_all_partitions"]
    static str_all_partitions: u8;
    #[link_name = "dm_str_no_fs_tried"]
    static str_no_fs_tried: u8;
    #[link_name = "dm_str_list_item"]
    static str_list_item: u8;
    #[link_name = "dm_str_newline"]
    static str_newline: u8;
    #[link_name = "dm_str_unable_on_or"]
    static str_unable_on_or: u8;
    #[link_name = "dm_str_waiting_secs"]
    static str_waiting_secs: u8;
    #[link_name = "dm_str_mtd"]
    static str_mtd: u8;
    #[link_name = "dm_str_ubi"]
    static str_ubi: u8;
    #[link_name = "dm_str_dev_nfs"]
    static str_dev_nfs: u8;
    #[link_name = "dm_str_dev_cifs"]
    static str_dev_cifs: u8;
    #[link_name = "dm_str_dev_ram"]
    static str_dev_ram: u8;
    #[link_name = "dm_str_disable_rootwait"]
    static str_disable_rootwait: u8;
    #[link_name = "dm_str_waiting_root"]
    static str_waiting_root: u8;
    #[link_name = "dm_str_dot"]
    static str_dot: u8;
    #[link_name = "dm_str_pivot_fail"]
    static str_pivot_fail: u8;
    #[link_name = "dm_str_umount_fail"]
    static str_umount_fail: u8;
    #[link_name = "dm_str_pivoted"]
    static str_pivoted: u8;
}

/// Byte REP STOS fill, exactly the compiler-inline strscpy_pad composition.
#[inline(always)]
unsafe fn rep_stosb_zero(dst: *mut u8, len: usize) {
    // SAFETY: dst/len are supplied by the caller for a valid writable range;
    // the assembly only consumes rcx/rdi/rax and does not touch the stack.
    unsafe {
        core::arch::asm!(
            "rep stosb",
            inout("rcx") len => _,
            inout("rdi") dst => _,
            inout("rax") 0usize => _,
            options(nostack, att_syntax),
        );
    }
}

/// Read current through x86's `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn current_task_ptr() -> *mut u8 {
    let out: u64;
    // SAFETY: assembly only reads the current-task per-cpu constant.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut u8
}

/// kmalloc(PAGE_SIZE, GFP_KERNEL) in the banked cache layout.
///
/// # Safety
/// Returns either null or a writable allocation of at least one page.
#[inline(always)]
unsafe fn kmalloc_page() -> *mut c_void {
    // SAFETY: kmalloc_caches is an array of cache pointers; index 12 is the
    // constant 4K cache selected by kmalloc_index in this configuration.
    unsafe {
        let base = &raw const kmalloc_caches as *const *mut c_void;
        let cache = core::ptr::read(base.add(KMALLOC_4K_INDEX));
        __kmalloc_cache_noprof(cache, GFP_KERNEL_BANKED, PAGE_SIZE)
    }
}

/// Advance to the next NUL-separated filesystem name.
///
/// # Safety
/// `p` must point at a valid NUL-terminated string in the filesystem page.
#[inline(always)]
unsafe fn next_fs_name(p: *mut c_char) -> *mut c_char {
    // SAFETY: p is a valid C string; strlen reads exactly up to its NUL.
    unsafe {
        let len = strlen(p);
        p.wrapping_add(len.wrapping_add(1))
    }
}

/// split_fs_names — copy root_fs_names and split commas in place.
///
/// # Safety
/// `page` must be writable for `size` bytes and root_fs_names must be valid.
#[link_section = ".init.text"]
unsafe fn split_fs_names_impl(page: *mut c_char, size: usize) -> c_int {
    let mut count: c_int = 1;
    // SAFETY: root_fs_names is non-null at every upstream call site and page
    // is a writable PAGE_SIZE allocation.
    unsafe {
        let source = core::ptr::read(&raw const root_fs_names_storage);
        sized_strscpy(page, source, size);
    }
    let mut p = page;
    loop {
        // SAFETY: the copied filesystem list is NUL-terminated within page.
        let ch = unsafe { core::ptr::read(p as *const u8) };
        p = p.wrapping_add(1);
        if ch == 0 {
            break;
        }
        if ch == b',' {
            // SAFETY: p-1 is the comma byte just read inside page.
            unsafe { core::ptr::write(p.sub(1) as *mut u8, 0) };
            count = count.wrapping_add(1);
        }
    }
    count
}

/// do_mount_root — mount one candidate root filesystem.
///
/// # Safety
/// Init-time mount helper contract; arguments obey the upstream C lifetimes.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe fn do_mount_root(
    name: *const c_char,
    fs: *const c_char,
    flags: c_int,
    data: *const c_void,
) -> c_int {
    let mut data_page: *mut c_void = core::ptr::null_mut();
    let ret: c_int;

    if !data.is_null() {
        // SAFETY: allocation is either null or a full writable page.
        data_page = unsafe { kmalloc_page() };
        if data_page.is_null() {
            return -ENOMEM;
        }
        // SAFETY: data_page is page-sized and data is a valid C string.
        let written = unsafe {
            sized_strscpy(data_page as *mut c_char, data as *const c_char, PAGE_SIZE)
        };
        let uwritten = written as usize;
        if uwritten <= PAGE_SIZE - 1 {
            let fill = (PAGE_SIZE - 1).wrapping_sub(uwritten);
            // SAFETY: the pad range lies inside the allocated page.  For a
            // negative strscpy result uwritten is huge and this branch is not
            // entered, exactly matching the unsigned comparison in the object.
            unsafe {
                rep_stosb_zero(
                    (data_page as *mut u8).wrapping_add(uwritten.wrapping_add(1)),
                    fill,
                );
            }
        }
    }

    // SAFETY: all pointers follow init_mount's upstream boot-time contract;
    // the int flags are sign-extended exactly as the C ABI call does.
    ret = unsafe {
        init_mount(
            name,
            &raw const str_rootdir as *const c_char,
            fs,
            flags as i64 as c_ulong,
            data_page,
        )
    };
    if ret == 0 {
        // SAFETY: static "/root" string and init chdir contract.
        unsafe { init_chdir(&raw const str_rootdir as *const c_char) };

        // SAFETY: these are the banked-layout offsets used by the pristine
        // object for current->fs->pwd.dentry->d_sb and its scalar fields.
        let (sb, root_dev, fstype_name, readonly) = unsafe {
            let current = current_task_ptr();
            let fs_struct = core::ptr::read(current.add(TASK_FS_OFFSET) as *const *mut u8);
            let dentry = core::ptr::read(fs_struct.add(FS_PWD_DENTRY_OFFSET) as *const *mut u8);
            let sb = core::ptr::read(dentry.add(DENTRY_D_SB_OFFSET) as *const *mut u8);
            let root_dev = core::ptr::read(sb.add(SUPER_S_DEV_OFFSET) as *const u32);
            let s_flags = core::ptr::read(sb.add(SUPER_S_FLAGS_OFFSET) as *const c_ulong);
            let s_type = core::ptr::read(sb.add(SUPER_S_TYPE_OFFSET) as *const *mut u8);
            let fstype_name = core::ptr::read(s_type as *const *const c_char);
            (sb, root_dev, fstype_name, (s_flags & 1) != 0)
        };
        let _ = sb; // mirrors the object retaining the super-block pointer for the walk
        // SAFETY: ROOT_DEV is the emitted global device cell.
        unsafe { core::ptr::write_volatile(&raw mut root_dev_storage, root_dev) };
        let suffix = if readonly {
            &raw const str_readonly as *const c_char
        } else {
            &raw const str_empty as *const c_char
        };
        // SAFETY: format and argument types exactly match the upstream printk.
        unsafe {
            _printk(
                &raw const str_mounted as *const u8,
                fstype_name,
                suffix,
                root_dev >> 20,
                root_dev & 0xfffff,
            );
        }
    }

    // SAFETY: kfree accepts either null or the page allocation.
    unsafe { kfree(data_page) };
    ret
}

/// mount_root_generic — upstream generic block/root filesystem selection.
///
/// # Safety
/// Init-time root mount entry point; panics through the kernel panic ABI on
/// unrecoverable mount failure exactly as upstream.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn mount_root_generic(
    name: *mut c_char,
    pretty_name: *mut c_char,
    flags: c_int,
) {
    // SAFETY: allocation follows kmalloc(PAGE_SIZE,GFP_KERNEL).
    let fs_names = unsafe { kmalloc_page() } as *mut c_char;
    if fs_names.is_null() {
        // SAFETY: exact static panic format, no arguments.
        unsafe { panic(&raw const str_nomem as *const u8) };
    }

    let mut b_storage: core::mem::MaybeUninit<[u8; BDEVNAME_SIZE]> =
        core::mem::MaybeUninit::uninit();
    let b = b_storage.as_mut_ptr() as *mut c_char;
    // SAFETY: ROOT_DEV is valid; scnprintf writes a bounded C string into b.
    let root_dev = unsafe { core::ptr::read_volatile(&raw const root_dev_storage) };
    // SAFETY: b is 32 writable bytes and both variadic args are unsigned int.
    unsafe {
        scnprintf(
            b,
            BDEVNAME_SIZE,
            &raw const str_unknown_block as *const u8,
            root_dev >> 20,
            root_dev & 0xfffff,
        );
    }

    // SAFETY: root_fs_names is the emitted initdata pointer cell.
    let configured_names = unsafe { core::ptr::read(&raw const root_fs_names_storage) };
    let mut num_fs = if !configured_names.is_null() {
        // SAFETY: fs_names is a full writable page.
        unsafe { split_fs_names_impl(fs_names, PAGE_SIZE) }
    } else {
        // SAFETY: fs_names is a full writable page.
        unsafe { list_bdev_fs_names(fs_names, PAGE_SIZE) }
    };

    let mut retry_flags = flags;
    'retry: loop {
        let mut i: c_int = 0;
        let mut p = fs_names;
        while i < num_fs {
            // SAFETY: p is within the NUL-separated list while i < num_fs.
            if unsafe { core::ptr::read(p as *const u8) } != 0 {
                // SAFETY: root_mount_data is an initdata string pointer or null.
                let mount_data = unsafe { core::ptr::read(&raw const root_mount_data_storage) };
                // SAFETY: all strings/allocation lifetimes follow upstream.
                let err = unsafe {
                    do_mount_root(name, p, retry_flags, mount_data as *const c_void)
                };
                if err == 0 {
                    // SAFETY: fs_names is the allocation being released on success.
                    unsafe { kfree(fs_names as *mut c_void) };
                    return;
                }
                if err != -EACCES && err != -EINVAL {
                    // SAFETY: exact printk formats and live C-string pointers.
                    unsafe {
                        _printk(
                            &raw const str_cannot_open as *const u8,
                            pretty_name,
                            b,
                            err,
                        );
                        _printk(&raw const str_append_correct as *const u8);
                    }
                    if !configured_names.is_null() {
                        // SAFETY: fs_names remains a writable page.
                        num_fs = unsafe { list_bdev_fs_names(fs_names, PAGE_SIZE) };
                    }
                    if num_fs == 0 {
                        // SAFETY: exact static no-argument error string.
                        unsafe { _printk(&raw const str_no_bdev_fs as *const u8) };
                    } else {
                        // SAFETY: exact static no-argument error string.
                        unsafe { _printk(&raw const str_list_bdev_fs as *const u8) };
                        let mut j: c_int = 0;
                        let mut q = fs_names;
                        while j < num_fs {
                            // SAFETY: q is a valid NUL-terminated list item.
                            unsafe { _printk(&raw const str_list_item_err as *const u8, q) };
                            j = j.wrapping_add(1);
                            // SAFETY: q is advanced through the bounded page list.
                            q = unsafe { next_fs_name(q) };
                        }
                        // SAFETY: exact static newline error string.
                        unsafe { _printk(&raw const str_newline_err as *const u8) };
                    }
                    // SAFETY: exact panic format with b as its string argument.
                    unsafe { panic(&raw const str_unable_on as *const u8, b) };
                }
            }
            i = i.wrapping_add(1);
            // SAFETY: p advances one NUL-separated item per upstream iteration.
            p = unsafe { next_fs_name(p) };
        }

        if (retry_flags & SB_RDONLY) == 0 {
            retry_flags |= SB_RDONLY;
            continue 'retry;
        }

        // SAFETY: exact printk strings; the list walk stays inside fs_names.
        unsafe {
            _printk(&raw const str_all_partitions as *const u8);
            _printk(&raw const str_no_fs_tried as *const u8);
        }
        let mut j: c_int = 0;
        let mut q = fs_names;
        while j < num_fs {
            // SAFETY: q is a valid NUL-terminated list item.
            unsafe { _printk(&raw const str_list_item as *const u8, q) };
            j = j.wrapping_add(1);
            // SAFETY: q advances one item within the bounded page.
            q = unsafe { next_fs_name(q) };
        }
        // SAFETY: exact newline and final panic format/arguments.
        unsafe {
            _printk(&raw const str_newline as *const u8);
            panic(&raw const str_unable_on_or as *const u8, pretty_name, b);
        }
    }
}

/// fs_is_nodev — get/put a filesystem type and test FS_REQUIRES_DEV.
///
/// # Safety
/// `fstype` is a valid NUL-terminated filesystem name.
#[link_section = ".init.text"]
unsafe fn fs_is_nodev_impl(fstype: *const c_char) -> bool {
    // SAFETY: upstream get/put filesystem contract.
    unsafe {
        let fs = get_fs_type(fstype);
        if fs.is_null() {
            return false;
        }
        let flags = core::ptr::read((fs as *const u8).add(FS_TYPE_FLAGS_OFFSET) as *const u32);
        let ret = (flags & FS_REQUIRES_DEV) == 0;
        put_filesystem(fs);
        ret
    }
}

/// mount_nodev_root — active-config nodev-root attempt.
///
/// # Safety
/// `root_device_name` and root_fs_names obey upstream boot-string lifetimes.
#[link_section = ".init.text"]
unsafe fn mount_nodev_root_impl(root_device_name: *mut c_char) -> c_int {
    let mut err: c_int = -EINVAL;
    // SAFETY: allocation is null or one writable page.
    let fs_names = unsafe { kmalloc_page() } as *mut c_char;
    if fs_names.is_null() {
        return -EINVAL;
    }
    // SAFETY: fs_names is a full page and root_fs_names is valid here.
    let num_fs = unsafe { split_fs_names_impl(fs_names, PAGE_SIZE) };
    let mut i: c_int = 0;
    let mut fstype = fs_names;
    while i < num_fs {
        // SAFETY: fstype is in the NUL-separated list while i < num_fs.
        if unsafe { core::ptr::read(fstype as *const u8) } != 0 {
            // SAFETY: fstype is a valid C string.
            if unsafe { fs_is_nodev_impl(fstype) } {
                // SAFETY: all mount arguments follow upstream lifetimes.
                let mount_data = unsafe { core::ptr::read(&raw const root_mount_data_storage) };
                let mountflags = unsafe { core::ptr::read(&raw const root_mountflags_storage) };
                err = unsafe {
                    do_mount_root(
                        root_device_name,
                        fstype,
                        mountflags,
                        mount_data as *const c_void,
                    )
                };
                if err == 0 {
                    break;
                }
            }
        }
        i = i.wrapping_add(1);
        // SAFETY: advance one NUL-separated item inside the page.
        fstype = unsafe { next_fs_name(fstype) };
    }
    // SAFETY: fs_names is the page allocation.
    unsafe { kfree(fs_names as *mut c_void) };
    err
}

/// mount_root — upstream root-device dispatcher.
///
/// # Safety
/// Init-time root mount dispatcher contract.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn mount_root(root_device_name: *mut c_char) {
    // SAFETY: ROOT_DEV is the emitted global device cell.
    let root_dev = unsafe { core::ptr::read_volatile(&raw const root_dev_storage) };
    if root_dev == ROOT_GENERIC {
        // SAFETY: root_mountflags is the emitted global int cell.
        let flags = unsafe { core::ptr::read(&raw const root_mountflags_storage) };
        // SAFETY: both arguments follow the upstream boot-string lifetime.
        unsafe { mount_root_generic(root_device_name, root_device_name, flags) };
        return;
    }
    if root_dev == 0
        && !root_device_name.is_null()
        // SAFETY: root_fs_names is the emitted initdata pointer cell.
        && unsafe { !core::ptr::read(&raw const root_fs_names_storage).is_null() }
    {
        // SAFETY: exact upstream nodev-root attempt.
        if unsafe { mount_nodev_root_impl(root_device_name) } == 0 {
            return;
        }
    }
    /* NFS/CIFS helper bodies and mount_block_root are empty in the banked
     * configuration; every remaining switch arm therefore returns here. */
    let _ = (ROOT_NFS, ROOT_CIFS);
}

/// parse_root_device — active CONFIG_BLOCK=n expansion.
///
/// # Safety
/// `root_device_name` is the saved boot string.
#[link_section = ".init.text"]
unsafe fn parse_root_device_impl(root_device_name: *const c_char) -> u32 {
    // SAFETY: all string constants are static NUL-terminated labels and the
    // input is the saved NUL-terminated root= string.
    unsafe {
        if strncmp(root_device_name, &raw const str_mtd as *const c_char, 3) == 0
            || strncmp(root_device_name, &raw const str_ubi as *const c_char, 3) == 0
        {
            return ROOT_GENERIC;
        }
        if strcmp(root_device_name, &raw const str_dev_nfs as *const c_char) == 0 {
            return ROOT_NFS;
        }
        if strcmp(root_device_name, &raw const str_dev_cifs as *const c_char) == 0 {
            return ROOT_CIFS;
        }
        if strcmp(root_device_name, &raw const str_dev_ram as *const c_char) == 0 {
            return 0x100000;
        }
        /* early_lookup_bdev is the static-inline -EINVAL in CONFIG_BLOCK=n. */
        if core::ptr::read_volatile(&raw const root_wait_storage) != 0 {
            _printk(&raw const str_disable_rootwait as *const u8);
            core::ptr::write_volatile(&raw mut root_wait_storage, 0);
        }
    }
    0
}

/// wait_for_root — exact CONFIG_BLOCK=n wait expansion.
///
/// # Safety
/// Init-time root wait protocol; root_device_name is valid or null upstream.
#[link_section = ".init.text"]
unsafe fn wait_for_root_impl(root_device_name: *const c_char) {
    // SAFETY: ROOT_DEV and root_wait are valid globals, and all timer/probe
    // calls use their kernel contracts.
    unsafe {
        if core::ptr::read_volatile(&raw const root_dev_storage) != 0 {
            return;
        }
        _printk(&raw const str_waiting_root as *const u8, root_device_name);
        let wait = core::ptr::read_volatile(&raw const root_wait_storage) as i64;
        let end = ktime_get_raw().wrapping_add(wait.wrapping_mul(NSEC_PER_MSEC));
        loop {
            /* In CONFIG_BLOCK=n early_lookup_bdev is a constant failure, so the
             * loop condition itself cannot become false.  driver_probe_done is
             * still evaluated on every pass exactly as upstream. */
            let _probe_done = driver_probe_done();
            msleep(5);
            if core::ptr::read_volatile(&raw const root_wait_storage) > 0
                && ktime_get_raw() > end
            {
                break;
            }
        }
        async_synchronize_full();
    }
}

/// prepare_namespace — upstream init-time root namespace preparation.
///
/// # Safety
/// Init entry point; uses boot strings and init syscall helpers as upstream.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn prepare_namespace() {
    let saved = &raw const saved_root_name_storage as *const c_char;
    // SAFETY: all statics and init helper calls obey their kernel contracts.
    unsafe {
        let delay = core::ptr::read(&raw const root_delay_storage);
        if delay != 0 {
            _printk(&raw const str_waiting_secs as *const u8, delay);
            msleep(delay.wrapping_mul(1000));
        }

        wait_for_device_probe();
        /* md_run_setup() is inline-empty in this configuration. */

        if core::ptr::read(saved as *const u8) != 0 {
            let dev = parse_root_device_impl(saved);
            core::ptr::write_volatile(&raw mut root_dev_storage, dev);
        }

        initrd_load();
        if core::ptr::read_volatile(&raw const root_wait_storage) != 0 {
            wait_for_root_impl(saved);
        }
        mount_root(saved as *mut c_char);
        /* devtmpfs_mount() is inline-empty because CONFIG_DEVTMPFS=n. */

        if init_pivot_root(
            &raw const str_dot as *const c_char,
            &raw const str_dot as *const c_char,
        ) != 0
        {
            _printk(&raw const str_pivot_fail as *const u8);
            return;
        }
        if init_umount(&raw const str_dot as *const c_char, MNT_DETACH) != 0 {
            _printk(&raw const str_umount_fail as *const u8);
            return;
        }
        _printk(&raw const str_pivoted as *const u8);
    }
}

/// init_rootfs — exact empty CONFIG_TMPFS=n expansion.
///
/// # Safety
/// Init-time no-op in this configuration.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn init_rootfs() {}

core::arch::global_asm!(
    r##"
    /* rootfs is unconditional ramfs with CONFIG_TMPFS=n. */
    .section .text,"ax"
    .balign 16
    .type rootfs_kill_sb,@function
rootfs_kill_sb:
    endbr64
    jmp ramfs_kill_sb
    .size rootfs_kill_sb, .-rootfs_kill_sb
    .balign 16
    .type rootfs_init_fs_context,@function
rootfs_init_fs_context:
    endbr64
    jmp ramfs_init_fs_context
    .size rootfs_init_fs_context, .-rootfs_init_fs_context

    /* Boot parameter callbacks at pristine .init.text offsets. */
    .section .init.text,"ax"
    .balign 16
    .type readonly,@function
readonly:
    endbr64
    xor %eax, %eax
    cmpb $0, (%rdi)
    jne 1f
    orl $1, root_mountflags(%rip)
    mov $1, %eax
1:
    ret
    .size readonly, .-readonly
    .balign 16

    .type readwrite,@function
readwrite:
    endbr64
    xor %eax, %eax
    cmpb $0, (%rdi)
    jne 2f
    andl $0xfffffffe, root_mountflags(%rip)
    mov $1, %eax
2:
    ret
    .size readwrite, .-readwrite
    .balign 16

    .type rootwait_setup,@function
rootwait_setup:
    endbr64
    xor %eax, %eax
    cmpb $0, (%rdi)
    jne 3f
    movl $0xffffffff, root_wait(%rip)
    mov $1, %eax
3:
    ret
    .size rootwait_setup, .-rootwait_setup
    .balign 16

    .type root_data_setup,@function
root_data_setup:
    endbr64
    mov %rdi, root_mount_data(%rip)
    mov $1, %eax
    ret
    .size root_data_setup, .-root_data_setup
    .balign 16

    .type fs_names_setup,@function
fs_names_setup:
    endbr64
    mov %rdi, root_fs_names(%rip)
    mov $1, %eax
    ret
    .size fs_names_setup, .-fs_names_setup
    .balign 16

    .type root_dev_setup,@function
root_dev_setup:
    endbr64
    mov %rdi, %rsi
    mov $0x40, %edx
    mov $saved_root_name, %rdi
    call sized_strscpy
    mov $1, %eax
    ret
    .size root_dev_setup, .-root_dev_setup
    .balign 16

    .type rootwait_timeout_setup,@function
rootwait_timeout_setup:
    endbr64
    push %rcx
    xor %esi, %esi
    lea 4(%rsp), %rdx
    call kstrtoint
    test %eax, %eax
    jne 4f
    mov 4(%rsp), %eax
    test %eax, %eax
    jns 5f
4:
    mov $dm_str_invalid_rootwait, %rdi
    jmp 6f
5:
    imul $0x3e8, %eax, %eax
    mov %eax, root_wait(%rip)
    jno 7f
    mov $dm_str_excessive_rootwait, %rdi
6:
    call _printk
    movl $0xffffffff, root_wait(%rip)
7:
    mov $1, %eax
    pop %rdx
    ret
    .size rootwait_timeout_setup, .-rootwait_timeout_setup
    .balign 16

    .type root_delay_setup,@function
root_delay_setup:
    endbr64
    xor %esi, %esi
    mov $root_delay, %rdx
    call kstrtouint
    test %eax, %eax
    sete %al
    movzbl %al, %eax
    ret
    .size root_delay_setup, .-root_delay_setup

    /* dev_t ROOT_DEV; static int root_wait. */
    .section .bss,"aw",@nobits
    .balign 4
    .globl ROOT_DEV
    .type ROOT_DEV,@object
ROOT_DEV:
    .zero 4
    .size ROOT_DEV,4
    .type root_wait,@object
root_wait:
    .zero 4
    .size root_wait,4

    /* rootfs_fs_type followed by root_mountflags. */
    .section .data,"aw"
    .balign 32
    .globl rootfs_fs_type
    .type rootfs_fs_type,@object
rootfs_fs_type:
    .quad dm_str_rootfs_name
    .org rootfs_fs_type+0x10
    .quad rootfs_init_fs_context
    .org rootfs_fs_type+0x20
    .quad rootfs_kill_sb
    .org rootfs_fs_type+0x48
    .size rootfs_fs_type,0x48
    .globl root_mountflags
    .type root_mountflags,@object
root_mountflags:
    .long 0x8001
    .size root_mountflags,4

    /* initdata layout: delay, padding, two pointers, padding, saved name. */
    .section .init.data,"aw"
    .balign 32
    .type root_delay,@object
root_delay:
    .long 0
    .size root_delay,4
    .org root_delay+8
    .type root_fs_names,@object
root_fs_names:
    .quad 0
    .size root_fs_names,8
    .type root_mount_data,@object
root_mount_data:
    .quad 0
    .size root_mount_data,8
    .org root_delay+0x20
    .type saved_root_name,@object
saved_root_name:
    .zero 64
    .size saved_root_name,64

    /* Exact printk/string bytes in pristine order. */
    .section .rodata.str1.1,"aMS",@progbits,1
dm_str_invalid_rootwait:
    .byte 1, 52
    .asciz "ignoring invalid rootwait value\n"
dm_str_excessive_rootwait:
    .byte 1, 52
    .asciz "ignoring excessive rootwait value\n"
dm_str_readonly:
    .asciz " readonly"
dm_str_empty:
    .asciz ""
dm_str_rootdir:
    .asciz "/root"
dm_str_mounted:
    .byte 1, 54
    .asciz "VFS: Mounted root (%s filesystem)%s on device %u:%u.\n"
dm_str_nomem:
    .asciz "VFS: Unable to mount root fs: not enough memory"
dm_str_unknown_block:
    .asciz "unknown-block(%u,%u)"
dm_str_cannot_open:
    .asciz "VFS: Cannot open root device \"%s\" or %s: error %d\n"
dm_str_append_correct:
    .asciz "Please append a correct \"root=\" boot option; here are the available partitions:\n"
dm_str_no_bdev_fs:
    .byte 1, 51
    .asciz "Can't find any bdev filesystem to be used for mount!\n"
dm_str_list_bdev_fs:
    .byte 1, 51
    .asciz "List of all bdev filesystems:\n"
dm_str_list_item_err:
    .byte 1, 51
    .asciz " %s"
dm_str_newline_err:
    .byte 1, 51
    .asciz "\n"
dm_str_unable_on:
    .asciz "VFS: Unable to mount root fs on %s"
dm_str_all_partitions:
    .asciz "List of all partitions:\n"
dm_str_no_fs_tried:
    .asciz "No filesystem could mount root, tried: "
dm_str_list_item:
    .asciz " %s"
dm_str_newline:
    .asciz "\n"
dm_str_unable_on_or:
    .asciz "VFS: Unable to mount root fs on \"%s\" or %s"
dm_str_waiting_secs:
    .byte 1, 54
    .asciz "Waiting %d sec before mounting root device...\n"
dm_str_mtd:
    .asciz "mtd"
dm_str_ubi:
    .asciz "ubi"
dm_str_dev_nfs:
    .asciz "/dev/nfs"
dm_str_dev_cifs:
    .asciz "/dev/cifs"
dm_str_dev_ram:
    .asciz "/dev/ram"
dm_str_disable_rootwait:
    .byte 1, 51
    .asciz "Disabling rootwait; root= is invalid.\n"
dm_str_waiting_root:
    .byte 1, 54
    .asciz "Waiting for root device %s...\n"
dm_str_dot:
    .asciz "."
dm_str_pivot_fail:
    .byte 1, 51
    .asciz "VFS: Failed to pivot into new rootfs\n"
dm_str_umount_fail:
    .byte 1, 51
    .asciz "VFS: Failed to unmount old rootfs\n"
dm_str_pivoted:
    .byte 1, 54
    .asciz "VFS: Pivoted into new rootfs\n"
dm_str_rootfs_name:
    .asciz "rootfs"

    /* Boot parameter strings and records in exact reverse object order. */
    .section .init.rodata,"a"
    .type __setup_str_root_delay_setup,@object
__setup_str_root_delay_setup:
    .asciz "rootdelay="
    .size __setup_str_root_delay_setup, .-__setup_str_root_delay_setup
    .type __setup_str_fs_names_setup,@object
__setup_str_fs_names_setup:
    .asciz "rootfstype="
    .size __setup_str_fs_names_setup, .-__setup_str_fs_names_setup
    .type __setup_str_root_data_setup,@object
__setup_str_root_data_setup:
    .asciz "rootflags="
    .size __setup_str_root_data_setup, .-__setup_str_root_data_setup
    .type __setup_str_rootwait_timeout_setup,@object
__setup_str_rootwait_timeout_setup:
    .asciz "rootwait="
    .size __setup_str_rootwait_timeout_setup, .-__setup_str_rootwait_timeout_setup
    .type __setup_str_rootwait_setup,@object
__setup_str_rootwait_setup:
    .asciz "rootwait"
    .size __setup_str_rootwait_setup, .-__setup_str_rootwait_setup
    .type __setup_str_root_dev_setup,@object
__setup_str_root_dev_setup:
    .asciz "root="
    .size __setup_str_root_dev_setup, .-__setup_str_root_dev_setup
    .type __setup_str_readwrite,@object
__setup_str_readwrite:
    .asciz "rw"
    .size __setup_str_readwrite, .-__setup_str_readwrite
    .type __setup_str_readonly,@object
__setup_str_readonly:
    .asciz "ro"
    .size __setup_str_readonly, .-__setup_str_readonly

    .section .init.setup,"aw"
    .balign 8
    .type __setup_root_delay_setup,@object
__setup_root_delay_setup:
    .quad __setup_str_root_delay_setup
    .quad root_delay_setup
    .quad 0
    .size __setup_root_delay_setup, .-__setup_root_delay_setup
    .type __setup_fs_names_setup,@object
__setup_fs_names_setup:
    .quad __setup_str_fs_names_setup
    .quad fs_names_setup
    .quad 0
    .size __setup_fs_names_setup, .-__setup_fs_names_setup
    .type __setup_root_data_setup,@object
__setup_root_data_setup:
    .quad __setup_str_root_data_setup
    .quad root_data_setup
    .quad 0
    .size __setup_root_data_setup, .-__setup_root_data_setup
    .type __setup_rootwait_timeout_setup,@object
__setup_rootwait_timeout_setup:
    .quad __setup_str_rootwait_timeout_setup
    .quad rootwait_timeout_setup
    .quad 0
    .size __setup_rootwait_timeout_setup, .-__setup_rootwait_timeout_setup
    .type __setup_rootwait_setup,@object
__setup_rootwait_setup:
    .quad __setup_str_rootwait_setup
    .quad rootwait_setup
    .quad 0
    .size __setup_rootwait_setup, .-__setup_rootwait_setup
    .type __setup_root_dev_setup,@object
__setup_root_dev_setup:
    .quad __setup_str_root_dev_setup
    .quad root_dev_setup
    .quad 0
    .size __setup_root_dev_setup, .-__setup_root_dev_setup
    .type __setup_readwrite,@object
__setup_readwrite:
    .quad __setup_str_readwrite
    .quad readwrite
    .quad 0
    .size __setup_readwrite, .-__setup_readwrite
    .type __setup_readonly,@object
__setup_readonly:
    .quad __setup_str_readonly
    .quad readonly
    .quad 0
    .size __setup_readonly, .-__setup_readonly
    .previous
"##,
    options(att_syntax),
);
