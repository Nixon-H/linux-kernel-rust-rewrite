// SPDX-License-Identifier: GPL-2.0-only
//! Object-verified transcription of Linux 7.3.7 `kernel/ucount.c`.
//!
//! Per-user namespace accounting. Config-verified compositions in this build:
//! `CONFIG_SYSCTL` is absent, so both sysctl entry points collapse to their
//! trivial bodies and `user_namespace_sysctl_init` keeps only the initial-hash
//! insertion and NPROC accounting. `CONFIG_MULTIUSER` is unset, so every uid
//! comparison/hash contribution constant-folds to zero. `CONFIG_USER_NS` is
//! unset, so `get_user_ns`/`put_user_ns` evaporate. `CONFIG_BUG` is unset, so
//! all `WARN_ON_ONCE` instances evaporate. Object-verified layout: ucounts node
//! +0, ns +0x10, uid +0x18, rcu +0x20, count +0x30, ucount[0] +0x38,
//! rlimit[0] +0x78, user_namespace.ucounts +0x270, ucount_max[0] +0x278,
//! rlimit_max[0] +0x2b8; sizeof(struct ucounts)=0x98.

#![allow(dead_code)]
#![allow(improper_ctypes)]

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicI64, Ordering};

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};

unsafe extern "C" {
    fn kfree(ptr: *mut c_void);
    fn kvfree_call_rcu(head: *mut c_void, ptr: *mut c_void);
    fn __kmalloc_cache_noprof(
        cache: *mut bindings::kmem_cache,
        flags: c_uint,
        size: c_ulong,
    ) -> *mut c_void;
    fn rcuref_get_slowpath(refcnt: *mut bindings::rcuref_t) -> bool;
    fn rcuref_put_slowpath(refcnt: *mut bindings::rcuref_t, cnt: c_uint) -> bool;
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn _raw_spin_lock_irqsave(lock: *mut c_void) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: c_ulong);

    static init_user_ns: bindings::user_namespace;
    #[link_name = "kmalloc_caches"]
    static kmalloc_caches: c_void;
    // Defined by the .data/.bss global_asm blobs in this object.
    static ucounts_hashtable: c_void;
    static ucounts_lock: c_void;
    static init_ucounts: bindings::ucounts;
}

const UCOUNTS_HASHTABLE_BITS: usize = 10;
const GOLDEN_RATIO_PRIME: u64 = 0x61c8864680b583eb;
const GFP_KERNEL_ZERO: c_uint = 0xdc0;
const UCOUNTS_SIZE: c_ulong = 0x98;
const LONG_MAX: i64 = i64::MAX;
const ENOMEM: c_int = 12;
const LIST_POISON2: usize = 0xdead000000000122;

/// Compiler barrier for the preempt-count compositions.
#[inline(always)]
unsafe fn barrier() {
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack));
    }
}

/// `rcu_read_lock()` — preempt-disable composition in this configuration.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!("incq %gs:__preempt_count(%rip)", options(att_syntax, nostack));
        barrier();
    }
}

/// `rcu_read_unlock()` — preempt-enable composition in this configuration.
#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe {
        barrier();
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
}

/// `preempt_disable()` composition used by `rcuref_put`.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        core::arch::asm!("incq %gs:__preempt_count(%rip)", options(att_syntax, nostack));
        barrier();
    }
}

/// `preempt_enable()` composition used by `rcuref_put`.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        barrier();
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
}

#[inline(always)]
unsafe fn atomic32<'a>(ptr: *mut i32) -> &'a AtomicI32 {
    unsafe { &*ptr.cast::<AtomicI32>() }
}

#[inline(always)]
unsafe fn atomic64<'a>(ptr: *mut i64) -> &'a AtomicI64 {
    unsafe { &*ptr.cast::<AtomicI64>() }
}

/// hash_long(ns, 10), with the MULTIUSER-unset uid contribution constant-zero.
#[inline(always)]
unsafe fn ucounts_hashfn(ns: *mut bindings::user_namespace) -> usize {
    ((ns as u64).wrapping_mul(GOLDEN_RATIO_PRIME) >> (64 - UCOUNTS_HASHTABLE_BITS)) as usize
}

#[inline(always)]
unsafe fn ucounts_hashentry(
    ns: *mut bindings::user_namespace,
) -> *mut bindings::hlist_nulls_head {
    unsafe {
        (&raw const ucounts_hashtable as *const u8)
            .cast_mut()
            .cast::<bindings::hlist_nulls_head>()
            .add(ucounts_hashfn(ns))
    }
}

#[inline(always)]
unsafe fn is_a_nulls(ptr: *const bindings::hlist_nulls_node) -> bool {
    (ptr as usize & 1) != 0
}

#[inline(always)]
unsafe fn rcuref_counter(refcnt: *mut bindings::rcuref_t) -> *mut i32 {
    unsafe { core::ptr::addr_of_mut!((*refcnt).refcnt.counter) }
}

/// `rcuref_get()` — unconditional relaxed increment with slowpath on negative.
#[inline(always)]
unsafe fn rcuref_get(refcnt: *mut bindings::rcuref_t) -> bool {
    unsafe {
        let atomic = atomic32(rcuref_counter(refcnt));
        let old = atomic.fetch_add(1, Ordering::Relaxed);
        if old.wrapping_add(1) >= 0 {
            true
        } else {
            rcuref_get_slowpath(refcnt)
        }
    }
}

/// `__rcuref_put()` — release-subtract, entering the slowpath for negative results.
#[inline(always)]
unsafe fn __rcuref_put(refcnt: *mut bindings::rcuref_t) -> bool {
    unsafe {
        let atomic = atomic32(rcuref_counter(refcnt));
        let old = atomic.fetch_sub(1, Ordering::Release);
        let cnt = old.wrapping_sub(1);
        if cnt >= 0 {
            false
        } else {
            rcuref_put_slowpath(refcnt, cnt as c_uint)
        }
    }
}

/// `rcuref_put()` including its preempt-disable/enable bracket.
#[inline(always)]
unsafe fn rcuref_put(refcnt: *mut bindings::rcuref_t) -> bool {
    unsafe {
        preempt_disable();
        let released = __rcuref_put(refcnt);
        preempt_enable();
        released
    }
}

#[inline(always)]
unsafe fn get_ucounts(ucounts: *mut bindings::ucounts) -> *mut bindings::ucounts {
    unsafe {
        if rcuref_get(core::ptr::addr_of_mut!((*ucounts).count)) {
            ucounts
        } else {
            core::ptr::null_mut()
        }
    }
}

#[inline(always)]
unsafe fn ucount_counter(
    ucounts: *mut bindings::ucounts,
    type_: c_uint,
) -> *mut i64 {
    unsafe {
        (core::ptr::addr_of_mut!((*ucounts).ucount)).cast::<i64>().add(type_ as usize)
    }
}

#[inline(always)]
unsafe fn rlimit_counter(
    ucounts: *mut bindings::ucounts,
    type_: c_uint,
) -> *mut i64 {
    unsafe {
        (core::ptr::addr_of_mut!((*ucounts).rlimit)).cast::<i64>().add(type_ as usize)
    }
}

#[inline(always)]
unsafe fn userns_ucount_max(
    ns: *mut bindings::user_namespace,
    type_: c_uint,
) -> *mut c_long {
    unsafe {
        (core::ptr::addr_of_mut!((*ns).ucount_max)).cast::<c_long>().add(type_ as usize)
    }
}

#[inline(always)]
unsafe fn userns_rlimit_max(
    ns: *mut bindings::user_namespace,
    type_: c_uint,
) -> *mut c_long {
    unsafe {
        (core::ptr::addr_of_mut!((*ns).rlimit_max)).cast::<c_long>().add(type_ as usize)
    }
}

#[inline(always)]
unsafe fn next_ucounts(ucounts: *mut bindings::ucounts) -> *mut bindings::ucounts {
    unsafe { (*(*ucounts).ns).ucounts }
}

/// `atomic_long_inc_below()` exact compare/exchange loop.
#[inline(always)]
unsafe fn atomic_long_inc_below(v: *mut i64, u: i64) -> bool {
    unsafe {
        let atomic = atomic64(v);
        let mut c = atomic.load(Ordering::Relaxed);
        loop {
            if c >= u {
                return false;
            }
            match atomic.compare_exchange(
                c,
                c.wrapping_add(1),
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return true,
                Err(actual) => c = actual,
            }
        }
    }
}

/// `atomic_long_dec_if_positive()` exact compare/exchange loop.
#[inline(always)]
unsafe fn atomic_long_dec_if_positive(v: *mut i64) -> i64 {
    unsafe {
        let atomic = atomic64(v);
        let mut c = atomic.load(Ordering::Relaxed);
        loop {
            let dec = c.wrapping_sub(1);
            if dec < 0 {
                return dec;
            }
            match atomic.compare_exchange(c, dec, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return dec,
                Err(actual) => c = actual,
            }
        }
    }
}

#[inline(always)]
unsafe fn atomic_long_add_return(v: i64, atomic: *mut i64) -> i64 {
    unsafe { atomic64(atomic).fetch_add(v, Ordering::Relaxed).wrapping_add(v) }
}

#[inline(always)]
unsafe fn atomic_long_sub_return(v: i64, atomic: *mut i64) -> i64 {
    unsafe { atomic64(atomic).fetch_sub(v, Ordering::Relaxed).wrapping_sub(v) }
}

/// `find_ucounts()` — nulls-list RCU traversal. `uid_eq` is constant-true.
unsafe fn find_ucounts(
    ns: *mut bindings::user_namespace,
    hashent: *mut bindings::hlist_nulls_head,
) -> *mut bindings::ucounts {
    unsafe {
        rcu_read_lock();
        let mut pos = core::ptr::read_volatile(core::ptr::addr_of!((*hashent).first));
        while !pos.is_null() && !is_a_nulls(pos) {
            // struct ucounts embeds node at offset zero.
            let ucounts = pos.cast::<bindings::ucounts>();
            if (*ucounts).ns == ns
                && rcuref_get(core::ptr::addr_of_mut!((*ucounts).count))
            {
                rcu_read_unlock();
                return ucounts;
            }
            pos = core::ptr::read_volatile(core::ptr::addr_of!((*pos).next));
        }
        rcu_read_unlock();
        core::ptr::null_mut()
    }
}

#[inline(always)]
unsafe fn hlist_nulls_add_head_rcu(
    node: *mut bindings::hlist_nulls_node,
    head: *mut bindings::hlist_nulls_head,
) {
    unsafe {
        let first = (*head).first;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*node).next), first);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*node).pprev),
            core::ptr::addr_of_mut!((*head).first),
        );
        // rcu_assign_pointer() is a release store of the object pointer.
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*head).first),
            node,
        );
        if !first.is_null() && !is_a_nulls(first) {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*first).pprev),
                core::ptr::addr_of_mut!((*node).next),
            );
        }
    }
}

/// Insert a ucounts object in its hash bucket under `ucounts_lock`.
unsafe fn hlist_add_ucounts(ucounts: *mut bindings::ucounts) {
    unsafe {
        let hashent = ucounts_hashentry((*ucounts).ns);
        let lock = &raw const ucounts_lock as *mut c_void;
        _raw_spin_lock_irq(lock);
        hlist_nulls_add_head_rcu(core::ptr::addr_of_mut!((*ucounts).node), hashent);
        _raw_spin_unlock_irq(lock);
    }
}

/// Set up per-user namespace sysctls (trivial: CONFIG_SYSCTL absent).
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn setup_userns_sysctls(_ns: *mut bindings::user_namespace) -> bool {
    true
}

/// Retire per-user namespace sysctls (empty: CONFIG_SYSCTL absent).
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn retire_userns_sysctls(_ns: *mut bindings::user_namespace) {}

/// Allocate or reference the `(ns,uid)` accounting object.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn alloc_ucounts(
    ns: *mut bindings::user_namespace,
    uid: bindings::kuid_t,
) -> *mut bindings::ucounts {
    unsafe {
        let hashent = ucounts_hashentry(ns);
        let mut ucounts = find_ucounts(ns, hashent);
        if !ucounts.is_null() {
            return ucounts;
        }

        // kzalloc_obj(*new): 152 bytes rounds to kmalloc index 2 (192-byte
        // cache). GFP_KERNEL|__GFP_ZERO is 0xdc0.
        let cache_base = &raw const kmalloc_caches as *const u8;
        let cache = core::ptr::read(cache_base.add(0x10).cast::<*mut bindings::kmem_cache>());
        let new = __kmalloc_cache_noprof(cache, GFP_KERNEL_ZERO, UCOUNTS_SIZE)
            .cast::<bindings::ucounts>();
        if new.is_null() {
            return core::ptr::null_mut();
        }

        (*new).ns = ns;
        (*new).uid = uid;
        // rcuref_init(&new->count, 1) stores cnt - 1, hence zero.
        core::ptr::write_volatile(rcuref_counter(core::ptr::addr_of_mut!((*new).count)), 0);

        let lock = &raw const ucounts_lock as *mut c_void;
        _raw_spin_lock_irq(lock);
        ucounts = find_ucounts(ns, hashent);
        if !ucounts.is_null() {
            _raw_spin_unlock_irq(lock);
            kfree(new.cast::<c_void>());
            return ucounts;
        }

        hlist_nulls_add_head_rcu(core::ptr::addr_of_mut!((*new).node), hashent);
        // CONFIG_USER_NS unset: get_user_ns() is the empty constant inline.
        _raw_spin_unlock_irq(lock);
        new
    }
}

/// Drop a ucounts reference, unlinking and RCU-freeing at the final put.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn put_ucounts(ucounts: *mut bindings::ucounts) {
    unsafe {
        if !rcuref_put(core::ptr::addr_of_mut!((*ucounts).count)) {
            return;
        }

        let lock = &raw const ucounts_lock as *mut c_void;
        let flags = _raw_spin_lock_irqsave(lock);
        let node = core::ptr::addr_of_mut!((*ucounts).node);
        let next = (*node).next;
        let pprev = (*node).pprev;
        core::ptr::write_volatile(pprev, next);
        if !next.is_null() && !is_a_nulls(next) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).pprev), pprev);
        }
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*node).pprev),
            LIST_POISON2 as *mut *mut bindings::hlist_nulls_node,
        );
        _raw_spin_unlock_irqrestore(lock, flags);

        // CONFIG_USER_NS unset: put_user_ns() evaporates.
        kvfree_call_rcu(
            core::ptr::addr_of_mut!((*ucounts).rcu).cast::<c_void>(),
            ucounts.cast::<c_void>(),
        );
    }
}

/// Increment a ucount type through the namespace ancestry.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn inc_ucount(
    ns: *mut bindings::user_namespace,
    uid: bindings::kuid_t,
    type_: c_uint,
) -> *mut bindings::ucounts {
    unsafe {
        let ucounts = alloc_ucounts(ns, uid);
        let mut iter = ucounts;
        while !iter.is_null() {
            let tns = (*iter).ns;
            let max = core::ptr::read_volatile(userns_ucount_max(tns, type_));
            if !atomic_long_inc_below(ucount_counter(iter, type_), max as i64) {
                let bad = iter;
                let mut undo = ucounts;
                while undo != bad {
                    atomic64(ucount_counter(undo, type_)).fetch_sub(1, Ordering::Relaxed);
                    undo = next_ucounts(undo);
                }
                put_ucounts(ucounts);
                return core::ptr::null_mut();
            }
            iter = (*tns).ucounts;
        }
        ucounts
    }
}

/// Decrement a ucount type through the namespace ancestry.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn dec_ucount(ucounts: *mut bindings::ucounts, type_: c_uint) {
    unsafe {
        let mut iter = ucounts;
        while !iter.is_null() {
            // The result feeds only WARN_ON_ONCE, which evaporates with
            // CONFIG_BUG unset; the atomic operation itself is the live effect.
            atomic_long_dec_if_positive(ucount_counter(iter, type_));
            iter = next_ucounts(iter);
        }
        put_ucounts(ucounts);
    }
}

/// Increment an rlimit counter by `v` through the ancestry.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn inc_rlimit_ucounts(
    ucounts: *mut bindings::ucounts,
    type_: c_uint,
    v: c_long,
) -> c_long {
    unsafe {
        let mut iter = ucounts;
        let mut max = LONG_MAX;
        let mut ret: i64 = 0;
        while !iter.is_null() {
            let new = atomic_long_add_return(v as i64, rlimit_counter(iter, type_));
            if new < 0 || new > max {
                ret = LONG_MAX;
            } else if iter == ucounts {
                ret = new;
            }
            max = core::ptr::read_volatile(userns_rlimit_max((*iter).ns, type_)) as i64;
            iter = next_ucounts(iter);
        }
        ret as c_long
    }
}

/// Decrement an rlimit counter by `v`, returning whether the base reached zero.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn dec_rlimit_ucounts(
    ucounts: *mut bindings::ucounts,
    type_: c_uint,
    v: c_long,
) -> bool {
    unsafe {
        let mut iter = ucounts;
        let mut new: i64 = -1;
        while !iter.is_null() {
            let dec = atomic_long_sub_return(v as i64, rlimit_counter(iter, type_));
            if iter == ucounts {
                new = dec;
            }
            iter = next_ucounts(iter);
        }
        new == 0
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn do_dec_rlimit_put_ucounts(
    ucounts: *mut bindings::ucounts,
    last: *mut bindings::ucounts,
    type_: c_uint,
) {
    unsafe {
        let mut iter = ucounts;
        while iter != last {
            // Our count pins iter; once dropped it may be freed, so prefetch next.
            let next = next_ucounts(iter);
            let dec = atomic_long_sub_return(1, rlimit_counter(iter, type_));
            if dec == 0 {
                put_ucounts(iter);
            }
            iter = next;
        }
    }
}

/// Decrement an rlimit counter and drop references through the ancestry.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn dec_rlimit_put_ucounts(
    ucounts: *mut bindings::ucounts,
    type_: c_uint,
) {
    unsafe {
        do_dec_rlimit_put_ucounts(ucounts, core::ptr::null_mut(), type_);
    }
}

/// Increment an rlimit and acquire object references through the ancestry.
///
/// # Safety
///
/// Caller must hold a reference to `ucounts`, exactly as upstream requires.
#[no_mangle]
pub unsafe extern "C" fn inc_rlimit_get_ucounts(
    ucounts: *mut bindings::ucounts,
    type_: c_uint,
    override_rlimit: bool,
) -> c_long {
    unsafe {
        let mut iter = ucounts;
        let mut max = LONG_MAX;
        let mut ret: i64 = 0;

        while !iter.is_null() {
            let new = atomic_long_add_return(1, rlimit_counter(iter, type_));
            if new == 1 && get_ucounts(iter).is_null() {
                // get_ucounts() failed: undo iter without a put, then unwind
                // the successfully acquired prefix [ucounts, iter).
                atomic_long_sub_return(1, rlimit_counter(iter, type_));
                do_dec_rlimit_put_ucounts(ucounts, iter, type_);
                return 0;
            }
            if new < 0 || new > max {
                // Undo iter too: the exclusive endpoint is the next parent.
                do_dec_rlimit_put_ucounts(ucounts, next_ucounts(iter), type_);
                return 0;
            }
            if iter == ucounts {
                ret = new;
            }
            if !override_rlimit {
                max = core::ptr::read_volatile(userns_rlimit_max((*iter).ns, type_)) as i64;
            }
            iter = next_ucounts(iter);
        }
        ret as c_long
    }
}

/// Test whether any rlimit counter in the ancestry exceeds its limit.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn is_rlimit_overlimit(
    ucounts: *mut bindings::ucounts,
    type_: c_uint,
    rlimit: c_ulong,
) -> bool {
    unsafe {
        let mut max = if rlimit > (LONG_MAX as c_ulong) {
            LONG_MAX
        } else {
            rlimit as i64
        };
        let mut iter = ucounts;
        while !iter.is_null() {
            let val = atomic64(rlimit_counter(iter, type_)).load(Ordering::Relaxed);
            if val < 0 || val > max {
                return true;
            }
            max = core::ptr::read_volatile(userns_rlimit_max((*iter).ns, type_)) as i64;
            iter = next_ucounts(iter);
        }
        false
    }
}

/// Initialize the root ucounts object and root NPROC accounting.
///
/// # Safety
///
/// initcall context only.
#[link_section = ".init.text"]
unsafe extern "C" fn user_namespace_sysctl_init_impl() -> c_int {
    unsafe {
        hlist_add_ucounts(&raw const init_ucounts as *mut bindings::ucounts);
        inc_rlimit_ucounts(
            &raw const init_ucounts as *mut bindings::ucounts,
            bindings::rlimit_type_UCOUNT_RLIMIT_NPROC,
            1,
        );
        0
    }
}

// File-local ELF alias carrying the exact upstream static name.  The Rust
// implementation remains local/mangled, matching the pristine object's binding
// and making init references section-relative in the same way as C.
core::arch::global_asm!(
    ".type user_namespace_sysctl_init,@function",
    ".set user_namespace_sysctl_init, {user_namespace_sysctl_init_impl}",
    user_namespace_sysctl_init_impl = sym user_namespace_sysctl_init_impl,
);

// ucounts_hashtable: 1024 nulls heads, each initialized to the nulls marker 1.
// init_ucounts follows immediately at +0x2000; only its init_user_ns pointer
// is nonzero in the relocatable object (RCUREF_INIT(1) stores cnt-1 == 0).
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 32",
    "ucounts_hashtable:",
    ".rept 1024",
    ".quad 1",
    ".endr",
    ".globl init_ucounts",
    ".type init_ucounts,@object",
    "init_ucounts:",
    ".quad 0",                 // node.next
    ".quad 0",                 // node.pprev
    ".quad init_user_ns",      // ns
    ".long 0",                 // uid
    ".long 0",                 // padding
    ".quad 0",                 // rcu.next
    ".quad 0",                 // rcu.func
    ".long 0",                 // count == one reference
    ".long 0",                 // padding
    ".zero 96",                // ucount[8] + rlimit[4]
    ".size init_ucounts, .-init_ucounts",
    ".previous",
);

core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 4",
    "ucounts_lock:",
    ".zero 4",
    ".previous",
);

// EXPORT_SYMBOL_FOR_MODULES(inc_ucount, "binfmt_misc") then the same for
// dec_ucount. Each entry is GPL plus the inline module namespace string.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_inc_ucount:",
    ".asciz \"GPL\"",
    ".ascii \"module:binfmt_misc\\0\"",
    ".balign 8",
    ".quad inc_ucount",
    "__export_symbol_dec_ucount:",
    ".asciz \"GPL\"",
    ".ascii \"module:binfmt_misc\\0\"",
    ".balign 8",
    ".quad dec_ucount",
    ".previous",
);

// subsys_initcall(user_namespace_sysctl_init): level-4 PREL32 record.
core::arch::global_asm!(
    ".section \".initcall4.init\", \"a\"",
    "__initcall__kmod_ucount__234_374_user_namespace_sysctl_init4:",
    ".long user_namespace_sysctl_init - .",
    ".previous",
);

// __ADDRESSABLE entries, object-verified order: init function then reverse exports.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_user_namespace_sysctl_init_235:",
    ".quad user_namespace_sysctl_init",
    "__UNIQUE_ID_addressable_dec_ucount_233:",
    ".quad dec_ucount",
    "__UNIQUE_ID_addressable_inc_ucount_232:",
    ".quad inc_ucount",
    ".previous",
);
