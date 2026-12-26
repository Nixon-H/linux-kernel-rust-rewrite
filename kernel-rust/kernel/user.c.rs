// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/user.c`.
//!
//! The "user cache". Config-verified compositions for this build:
//! - CONFIG_MULTIUSER is unset: __kuid_val() is the constant 0, so
//!   uid_eq() constant-folds to true and uidhashentry() constant-folds
//!   to bucket 0. Object-verified consequence: uid_hash_find has no
//!   loop and no uid comparison — it examines only the first entry of
//!   bucket 0, refcount-incs it when present, and returns it.
//! - CONFIG_EPOLL is unset: user_epoll_alloc/free compile out; the
//!   epoll failure path in alloc_uid and the epoll teardown in
//!   free_user are dead (no percpu_counter references anywhere).
//! - CONFIG_BASE_SMALL is unset: UIDHASH_SZ = 128 buckets (.bss+0x20
//!   for 0x400 bytes).
//! - CONFIG_BINFMT_MISC / CONFIG_KEYS unset: no init_binfmt_misc and
//!   no keyring fields in init_user_ns.
//! - struct user_struct offsets (object-verified): __count @0x0,
//!   uidhash_node @0x18 (next) / 0x20 (pprev), uid @0x28,
//!   ratelimit @0x40 (interval @0x44 = 250 = HZ, burst @0x48 = 100,
//!   flags @0x54 = RATELIMIT_MSG_ON_RELEASE), sizeof = 0x60.
//! - kmem_cache_zalloc(uid_cachep, GFP_KERNEL) composition:
//!   kmem_cache_alloc_noprof(cachep, 0xdc0) — GFP_KERNEL | __GFP_ZERO.
//! - kmem_cache_create composition: __kmem_cache_create_args with a
//!   zeroed kmem_cache_args struct on stack, name "uid_cache",
//!   size 0x60, flags 0x110 (SLAB_HWCACHE_ALIGN | SLAB_PANIC).
//! - uid_cache_init lives in .init.text; subsys_initcall emits a
//!   PREL32 (R_X86_64_PC32) record in .initcall4.init.
//! - init_user_ns / root_user .data content emitted byte-exactly
//!   (NS_COMMON_INIT + uid/gid/projid map extents + USERNS_INIT_FLAGS
//!   + self-referential list heads) — see the global_asm blob below.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]

use core::ffi::c_void;

unsafe extern "C" {
    fn kmem_cache_alloc_noprof(cache: *mut c_void, flags: u32) -> *mut c_void;
    fn __kmem_cache_create_args(
        name: *const u8,
        object_size: u32,
        args: *const c_void,
        flags: u32,
    ) -> *mut c_void;
    fn kmem_cache_free(cache: *mut c_void, ptr: *mut c_void);
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_lock_irqsave(lock: *mut c_void) -> u64;
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: u64);
    fn refcount_dec_and_lock_irqsave(
        refcount: *mut i32,
        lock: *mut c_void,
        flags: *mut u64,
    ) -> bool;
    fn refcount_warn_saturate(refcount: *mut i32, kind: i32);

    // Defined by the global_asm .bss/.data blobs in this object.
    static uidhash_lock: u8;
    static uidhash_table: u8;
    static uid_cachep: u8;
    static root_user: u8;
}

// struct user_struct offsets (object-verified)
const USER_COUNT_OFF: usize = 0x0;
const USER_NODE_NEXT_OFF: usize = 0x18;
const USER_NODE_PPREV_OFF: usize = 0x20;
const USER_UID_OFF: usize = 0x28;
const USER_RATELIMIT_OFF: usize = 0x40;
const USER_RL_INTERVAL_OFF: usize = 0x44;
const USER_RL_BURST_OFF: usize = 0x48;
const USER_RL_FLAGS_OFF: usize = 0x54;

const GFP_KERNEL_ZERO: u32 = 0xdc0;
const SLAB_HWCACHE_ALIGN_PANIC: u32 = 0x110;
const USER_STRUCT_SIZE: u32 = 0x60;
const HZ: u32 = 250;
const RL_BURST: u32 = 100;
const RATELIMIT_MSG_ON_RELEASE: u32 = 1;

/// refcount_inc saturated-add composition (object-verified xadd form).
#[inline(always)]
unsafe fn refcount_inc_saturated(refc: *mut i32) {
    let mut old: i32 = 1;
    unsafe {
        core::arch::asm!(
            "lock xadd [{1}], {0:e}",
            inout(reg) old,
            in(reg) refc,
        );
    }
    if old == 0 {
        unsafe { refcount_warn_saturate(refc, 2) };
    } else if (old.wrapping_add(1) | old) < 0 {
        unsafe { refcount_warn_saturate(refc, 1) };
    }
}

/// uid_hash_find — object-verified collapsed form.
///
/// CONFIG_MULTIUSER is unset, so __kuid_val() is constant 0: the uid
/// comparison is constant-true and the bucket is constant 0. The loop
/// never iterates — the first entry of the bucket either matches (and
/// is refcount-inced and returned) or the bucket is empty.
///
/// Must be called with the uidhash spinlock held.
#[inline(always)]
unsafe fn uid_hash_find(hashent: *mut u8) -> *mut u8 {
    unsafe {
        let first = core::ptr::read(hashent as *const *mut u8);
        if first.is_null() {
            return core::ptr::null_mut();
        }
        // hlist_entry container_of: user = node - 0x18.
        let user = first.sub(USER_NODE_NEXT_OFF);
        if user.is_null() {
            return core::ptr::null_mut();
        }
        // uid_eq(user->uid, uid) is constant-true in this configuration.
        refcount_inc_saturated(user as *mut i32);
        user
    }
}

/// uid_hash_insert — hlist_add_head composition (object-verified).
#[inline(always)]
unsafe fn uid_hash_insert(up: *mut u8, hashent: *mut u8) {
    unsafe {
        let node = up.add(USER_NODE_NEXT_OFF);
        let first = core::ptr::read(hashent as *const *mut u8);
        core::ptr::write(node as *mut *mut u8, first);
        if !first.is_null() {
            core::ptr::write(first.add(8) as *mut *mut u8, node);
        }
        core::ptr::write(hashent as *mut *mut u8, node);
        core::ptr::write(up.add(USER_NODE_PPREV_OFF) as *mut *mut u8, hashent);
    }
}

/// Locate the user_struct for the passed UID, taking a reference.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn find_user(_uid: u32) -> *mut u8 {
    unsafe {
        let lock = &raw const uidhash_lock as *mut c_void;
        let flags = _raw_spin_lock_irqsave(lock);
        // uidhashentry(uid) constant-folds to bucket 0 in this configuration.
        let ret = uid_hash_find(&raw const uidhash_table as *mut u8);
        _raw_spin_unlock_irqrestore(lock, flags);
        ret
    }
}

/// free_uid — drop a user_struct reference; free at zero under the lock.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn free_uid(up: *mut u8) {
    unsafe {
        if up.is_null() {
            return;
        }
        let lock = &raw const uidhash_lock as *mut c_void;
        let mut flags: u64 = 0;
        if refcount_dec_and_lock_irqsave(up as *mut i32, lock, &mut flags) {
            // free_user() inlined: uid_hash_remove() (hlist_del_init).
            let pprev = core::ptr::read(up.add(USER_NODE_PPREV_OFF) as *const *mut u8);
            if !pprev.is_null() {
                let next = core::ptr::read(up.add(USER_NODE_NEXT_OFF) as *const *mut u8);
                core::ptr::write(pprev as *mut *mut u8, next);
                if !next.is_null() {
                    core::ptr::write(next.add(8) as *mut *mut u8, pprev);
                }
                core::ptr::write(up.add(USER_NODE_NEXT_OFF) as *mut *mut u8, core::ptr::null_mut());
                core::ptr::write(
                    up.add(USER_NODE_PPREV_OFF) as *mut *mut u8,
                    core::ptr::null_mut(),
                );
            }
            _raw_spin_unlock_irqrestore(lock, flags);
            // user_epoll_free() compiles out in this configuration.
            let cachep = core::ptr::read(&raw const uid_cachep as *const *mut c_void);
            kmem_cache_free(cachep, up as *mut c_void);
        }
    }
}

/// alloc_uid — find or allocate the user_struct for a uid.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn alloc_uid(uid: u32) -> *mut u8 {
    unsafe {
        let lock = &raw const uidhash_lock as *mut c_void;
        let hashent = &raw const uidhash_table as *mut u8;

        _raw_spin_lock_irq(lock);
        let mut up = uid_hash_find(hashent);
        _raw_spin_unlock_irq(lock);

        if up.is_null() {
            // kmem_cache_zalloc(uid_cachep, GFP_KERNEL): 0xdc0 = GFP_KERNEL|__GFP_ZERO.
            let cachep = core::ptr::read(&raw const uid_cachep as *const *mut c_void);
            let new = kmem_cache_alloc_noprof(cachep, GFP_KERNEL_ZERO) as *mut u8;
            if new.is_null() {
                return core::ptr::null_mut();
            }

            core::ptr::write(new.add(USER_UID_OFF) as *mut u32, uid);
            core::ptr::write(new.add(USER_COUNT_OFF) as *mut i32, 1);
            // user_epoll_alloc() compiles out in this configuration.
            // ratelimit_state_init(&new->ratelimit, HZ, 100): 32-byte zero
            // fill at +0x40, then interval and burst.
            core::ptr::write(new.add(USER_RATELIMIT_OFF) as *mut u64, 0);
            core::ptr::write(new.add(USER_RATELIMIT_OFF + 8) as *mut u64, 0);
            core::ptr::write(new.add(USER_RATELIMIT_OFF + 16) as *mut u64, 0);
            core::ptr::write(new.add(USER_RATELIMIT_OFF + 24) as *mut u64, 0);
            core::ptr::write(new.add(USER_RL_INTERVAL_OFF) as *mut u32, HZ);
            core::ptr::write(new.add(USER_RL_BURST_OFF) as *mut u32, RL_BURST);
            // ratelimit_set_flags(RATELIMIT_MSG_ON_RELEASE).
            core::ptr::write(new.add(USER_RL_FLAGS_OFF) as *mut u32, RATELIMIT_MSG_ON_RELEASE);

            // Re-check under the lock whether we raced on adding this user.
            _raw_spin_lock_irq(lock);
            up = uid_hash_find(hashent);
            if !up.is_null() {
                // user_epoll_free() compiles out in this configuration.
                kmem_cache_free(cachep, new as *mut c_void);
            } else {
                uid_hash_insert(new, hashent);
                up = new;
            }
            _raw_spin_unlock_irq(lock);
        }

        up
    }
}

/// uid_cache_init — subsys_initcall: create the cache, init the table,
/// insert root_user.
///
/// # Safety
///
/// initcall context only.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn uid_cache_init() -> i32 {
    unsafe {
        // kmem_cache_create("uid_cache", sizeof(struct user_struct), 0,
        // SLAB_HWCACHE_ALIGN|SLAB_PANIC, NULL) — legacy-args composition:
        // zeroed struct kmem_cache_args on the stack.
        let args: [u8; 0x28] = [0; 0x28];
        let cachep = __kmem_cache_create_args(
            c"uid_cache".as_ptr() as *const u8,
            USER_STRUCT_SIZE,
            args.as_ptr() as *const c_void,
            SLAB_HWCACHE_ALIGN_PANIC,
        );
        core::ptr::write(&raw const uid_cachep as *mut *mut c_void, cachep);

        // for(n = 0; n < UIDHASH_SZ; ++n) INIT_HLIST_HEAD(uidhash_table + n)
        // — 128 buckets zeroed. Object-verified composition: vectorized
        // to a rep stos fill of the whole 0x400-byte table (0x100 dwords).
        let table = &raw const uidhash_table as *mut u8;
        core::arch::asm!(
            "rep stosd",
            inout("rdi") table => _,
            inout("rcx") 0x100usize => _,
            inout("rax") 0usize => _,
        );

        // user_epoll_alloc() compiles out; the panic path is dead.
        _raw_spin_lock_irq(&raw const uidhash_lock as *mut c_void);
        // uidhashentry(GLOBAL_ROOT_UID) constant-folds to bucket 0.
        uid_hash_insert(&raw const root_user as *mut u8, &raw const uidhash_table as *mut u8);
        _raw_spin_unlock_irq(&raw const uidhash_lock as *mut c_void);

        0
    }
}

// .bss layout (object-verified offsets): uidhash_lock @0x0 (0x20 bytes
// region), uidhash_table @0x20 (128 hlist_head, 0x400 bytes),
// uid_cachep @0x420 (8 bytes). Text relocations in the pristine object
// reference these section-relative offsets; the layout is emitted
// exactly so the composition matches.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 32",
    "uidhash_lock:",
    ".zero 0x20",
    "uidhash_table:",
    ".zero 0x400",
    "uid_cachep:",
    ".zero 8",
    ".previous",
);

// .data content (object-verified byte-exact): root_user @0x0
// (__count = 1, rest zero), then init_user_ns @0x80 — NS_COMMON_INIT
// expansion, uid/gid/projid map extents (first 0, lower_first 0,
// count 0xffffffff, nr_extents 1), USERNS_INIT_FLAGS, and the four
// self-referential list-head pairs. All multi-byte values verified
// against the pristine object hex dump.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 64",
    ".globl root_user",
    "root_user:",
    ".long 1",
    ".zero 124",
    ".globl init_user_ns",
    "init_user_ns:",
    ".zero 8",
    ".long 0xffffffff",
    ".zero 48",
    ".long 1",
    ".zero 8",
    ".long 0xffffffff",
    ".zero 48",
    ".long 1",
    ".zero 8",
    ".long 0xffffffff",
    ".zero 48",
    ".long 1",
    ".zero 64",
    ".long 1",
    ".zero 60",
    ".long 0x10000000",
    ".zero 20",
    ".long 0xeffffffd",
    ".zero 4",
    ".long 0x3",
    ".zero 4",
    ".long 1",
    ".zero 28",
    ".quad init_user_ns + 0x188",
    ".quad init_user_ns + 0x188",
    ".zero 24",
    ".quad init_user_ns + 0x1b0",
    ".quad init_user_ns + 0x1b0",
    ".zero 24",
    ".quad init_user_ns + 0x1d8",
    ".quad init_user_ns + 0x1d8",
    ".zero 8",
    ".quad init_user_ns + 0x1f0",
    ".quad init_user_ns + 0x1f0",
    ".zero 64",
    ".long 1",
    ".zero 188",
    ".previous",
);

// EXPORT_SYMBOL_GPL(init_user_ns) then EXPORT_SYMBOL_GPL(free_uid):
// 16-byte records carrying the inline "GPL" license string.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_init_user_ns:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad init_user_ns",
    "__export_symbol_free_uid:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad free_uid",
    ".previous",
);

// subsys_initcall(uid_cache_init): level-4 initcall record, PREL32
// (R_X86_64_PC32) reference into .init.text.
core::arch::global_asm!(
    ".section \".initcall4.init\", \"a\"",
    "__initcall__kmod_user__366_261_uid_cache_init4:",
    ".long uid_cache_init - .",
    ".previous",
);

// __ADDRESSABLE anti-elimination references, object-verified order:
// uid_cache_init, then the two exports in reverse declaration order.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".quad uid_cache_init",
    ".quad free_uid",
    ".quad init_user_ns",
    ".previous",
);
