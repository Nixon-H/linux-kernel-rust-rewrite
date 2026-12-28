// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/static_call_inline.c`.
//!
//! CONFIG_HAVE_STATIC_CALL_INLINE and CONFIG_MODULES are active;
//! CONFIG_STATIC_CALL_SELFTEST, CONFIG_MODULE_UNLOAD, and CONFIG_BUG are not.
//! Consequently the module key-fixup path is present, `try_module_get()` is the
//! no-unload inline (`!module || module_is_live(module)`), `module_put()` is
//! empty, warnings evaluate their conditions but print nothing, and `BUG()` is
//! the architecture `ud2` composition. `sizeof(struct static_call_site)=8`,
//! `sizeof(struct static_call_mod)=24`, and module memory types 4..6 are the
//! init regions. Site/trampoline entries are PREL32-relative pairs.

#![allow(dead_code)]
#![allow(improper_ctypes)]

use core::ffi::c_void;

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong};

type CmpFunc = Option<unsafe extern "C" fn(*const c_void, *const c_void) -> c_int>;
type SwapFunc = Option<unsafe extern "C" fn(*mut c_void, *mut c_void, c_int)>;

unsafe extern "C" {
    fn mutex_lock(lock: *mut bindings::mutex);
    fn mutex_unlock(lock: *mut bindings::mutex);
    fn cpus_read_lock();
    fn cpus_read_unlock();
    fn arch_static_call_transform(
        site: *mut c_void,
        tramp: *mut c_void,
        func: *mut c_void,
        tail: bool,
    );
    fn kernel_text_address(addr: c_ulong) -> c_int;
    fn sort(
        base: *mut c_void,
        num: usize,
        size: usize,
        cmp_func: CmpFunc,
        swap_func: SwapFunc,
    );
    fn kfree(ptr: *mut c_void);
    fn __kmalloc_cache_noprof(
        cache: *mut bindings::kmem_cache,
        flags: c_uint,
        size: c_ulong,
    ) -> *mut c_void;
    fn __module_text_address(addr: c_ulong) -> *mut bindings::module;
    fn register_module_notifier(nb: *mut bindings::notifier_block) -> c_int;
    fn _printk(fmt: *const u8, ...) -> c_int;

    static system_state: c_uint;
    #[link_name = "__init_begin"]
    static init_begin: u8;
    #[link_name = "__init_end"]
    static init_end: u8;
    #[link_name = "__start_static_call_sites"]
    static start_static_call_sites: bindings::static_call_site;
    #[link_name = "__stop_static_call_sites"]
    static stop_static_call_sites: bindings::static_call_site;
    #[link_name = "__start_static_call_tramp_key"]
    static start_static_call_tramp_key: bindings::static_call_tramp_key;
    #[link_name = "__stop_static_call_tramp_key"]
    static stop_static_call_tramp_key: bindings::static_call_tramp_key;
    #[link_name = "kmalloc_caches"]
    static kmalloc_caches: c_void;

    // Defined by section-accurate global_asm blobs in this object.
    static static_call_initialized: c_int;
    static static_call_mutex: c_void;
    static static_call_module_nb: c_void;
    #[link_name = "__sc_str_alloc_modules"]
    static sc_str_alloc_modules: u8;
    #[link_name = "__sc_str_bad_raw_static_call"]
    static sc_str_bad_raw_static_call: u8;
    #[link_name = "__sc_str_alloc_static_call"]
    static sc_str_alloc_static_call: u8;
}

const STATIC_CALL_SITE_TAIL: usize = 1;
const STATIC_CALL_SITE_INIT: usize = 2;
const STATIC_CALL_SITE_FLAGS: usize = 3;
const STATIC_CALL_SITE_SIZE: usize = 8;
const CALL_INSN_SIZE: usize = 5;
const SYSTEM_RUNNING: c_uint = 3;
const MODULE_STATE_COMING: c_uint = 1;
const MODULE_STATE_GOING: c_uint = 2;
const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;
const GFP_KERNEL_ZERO: c_uint = 0xdc0;
const STATIC_CALL_MOD_SIZE: c_ulong = 0x18;

/// Compiler barrier for RCU's preempt-count composition.
#[inline(always)]
unsafe fn barrier() {
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack));
    }
}

/// `rcu_read_lock()` in this configuration.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!("incq %gs:__preempt_count(%rip)", options(att_syntax, nostack));
        barrier();
    }
}

/// `rcu_read_unlock()` in this configuration.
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

#[inline(always)]
unsafe fn mutex_ptr() -> *mut bindings::mutex {
    (&raw const static_call_mutex).cast_mut().cast()
}

#[inline(always)]
unsafe fn static_call_lock() {
    unsafe {
        mutex_lock(mutex_ptr());
    }
}

#[inline(always)]
unsafe fn static_call_unlock() {
    unsafe {
        mutex_unlock(mutex_ptr());
    }
}

#[inline(always)]
fn rel32_target(field_addr: usize, displacement: i32) -> usize {
    field_addr.wrapping_add(displacement as isize as usize)
}

/// `static_call_addr(site)` — PREL32 target of the site's addr field.
#[inline(always)]
unsafe fn static_call_addr(site: *mut bindings::static_call_site) -> usize {
    unsafe { rel32_target(site as usize, (*site).addr) }
}

/// `__static_call_key(site)` — PREL32 target of the key field, flags retained.
#[inline(always)]
unsafe fn __static_call_key(site: *mut bindings::static_call_site) -> usize {
    unsafe { rel32_target((site as usize).wrapping_add(4), (*site).key) }
}

/// `static_call_key(site)` — key address with low flag bits masked off.
#[inline(always)]
unsafe fn static_call_key(site: *mut bindings::static_call_site) -> *mut bindings::static_call_key {
    unsafe { (__static_call_key(site) & !STATIC_CALL_SITE_FLAGS) as *mut bindings::static_call_key }
}

#[inline(always)]
unsafe fn static_call_is_init(site: *mut bindings::static_call_site) -> bool {
    unsafe { __static_call_key(site) & STATIC_CALL_SITE_INIT != 0 }
}

#[inline(always)]
unsafe fn static_call_is_tail(site: *mut bindings::static_call_site) -> bool {
    unsafe { __static_call_key(site) & STATIC_CALL_SITE_TAIL != 0 }
}

/// `static_call_set_init(site)` — rewrite the relative key with INIT set.
#[inline(always)]
unsafe fn static_call_set_init(site: *mut bindings::static_call_site) {
    unsafe {
        let absolute = __static_call_key(site) | STATIC_CALL_SITE_INIT;
        let field = (site as usize).wrapping_add(4);
        (*site).key = absolute.wrapping_sub(field) as i32;
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn static_call_site_cmp(a_: *const c_void, b_: *const c_void) -> c_int {
    unsafe {
        let a = a_.cast_mut().cast::<bindings::static_call_site>();
        let b = b_.cast_mut().cast::<bindings::static_call_site>();
        let key_a = static_call_key(a) as usize;
        let key_b = static_call_key(b) as usize;
        if key_a < key_b {
            -1
        } else if key_a > key_b {
            1
        } else {
            0
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn static_call_site_swap(a_: *mut c_void, b_: *mut c_void, _size: c_int) {
    unsafe {
        let a = a_.cast::<bindings::static_call_site>();
        let b = b_.cast::<bindings::static_call_site>();
        let delta = (a as usize).wrapping_sub(b as usize) as i32;
        let tmp = *a;

        (*a).addr = (*b).addr.wrapping_sub(delta);
        (*a).key = (*b).key.wrapping_sub(delta);
        (*b).addr = tmp.addr.wrapping_add(delta);
        (*b).key = tmp.key.wrapping_add(delta);
    }
}

#[inline(always)]
unsafe fn static_call_key_type(key: *mut bindings::static_call_key) -> usize {
    unsafe { (*key).__bindgen_anon_1.type_ as usize }
}

#[inline(always)]
unsafe fn static_call_key_has_mods(key: *mut bindings::static_call_key) -> bool {
    unsafe { static_call_key_type(key) & 1 == 0 }
}

#[inline(always)]
unsafe fn static_call_key_next(
    key: *mut bindings::static_call_key,
) -> *mut bindings::static_call_mod {
    unsafe {
        if static_call_key_has_mods(key) {
            (*key).__bindgen_anon_1.mods
        } else {
            core::ptr::null_mut()
        }
    }
}

#[inline(always)]
unsafe fn static_call_key_sites(
    key: *mut bindings::static_call_key,
) -> *mut bindings::static_call_site {
    unsafe {
        if static_call_key_has_mods(key) {
            core::ptr::null_mut()
        } else {
            (static_call_key_type(key) & !1usize) as *mut bindings::static_call_site
        }
    }
}

/// Update all call sites and the trampoline for `key`.
///
/// # Safety
///
/// Upstream static-call core interface contract.
#[no_mangle]
pub unsafe extern "C" fn __static_call_update(
    key: *mut bindings::static_call_key,
    tramp: *mut c_void,
    func: *mut c_void,
) {
    unsafe {
        cpus_read_lock();
        static_call_lock();

        if (*key).func == func {
            static_call_unlock();
            cpus_read_unlock();
            return;
        }

        (*key).func = func;
        arch_static_call_transform(core::ptr::null_mut(), tramp, func, false);

        // WARN_ON_ONCE preserves the tested condition even with CONFIG_BUG
        // unset; only its printing side effect is absent.
        if core::ptr::read_volatile(&raw const static_call_initialized) == 0 {
            static_call_unlock();
            cpus_read_unlock();
            return;
        }

        let mut first = bindings::static_call_mod {
            next: static_call_key_next(key),
            mod_: core::ptr::null_mut(),
            sites: static_call_key_sites(key),
        };
        let mut site_mod: *mut bindings::static_call_mod = &mut first;

        while !site_mod.is_null() {
            let mut init = (core::ptr::read_volatile(&raw const system_state)) < SYSTEM_RUNNING;
            let module = (*site_mod).mod_;
            let mut stop = &raw const stop_static_call_sites
                as *const bindings::static_call_site as *mut bindings::static_call_site;

            if !module.is_null() {
                stop = (*module)
                    .static_call_sites
                    .offset((*module).num_static_call_sites as isize);
                init = (*module).state == MODULE_STATE_COMING;
            }

            let mut site = (*site_mod).sites;
            if site.is_null() {
                site_mod = (*site_mod).next;
                continue;
            }

            while site < stop && static_call_key(site) == key {
                let site_addr = static_call_addr(site);
                let is_init = static_call_is_init(site);
                if init || !is_init {
                    if kernel_text_address(site_addr as c_ulong) != 0 {
                        arch_static_call_transform(
                            site_addr as *mut c_void,
                            tramp,
                            func,
                            static_call_is_tail(site),
                        );
                    }
                    // WARN_ONCE has no live result or output in this config.
                }
                site = site.add(1);
            }

            site_mod = (*site_mod).next;
        }

        static_call_unlock();
        cpus_read_unlock();
    }
}

#[inline(always)]
unsafe fn within_module_mem_type(
    addr: usize,
    module: *mut bindings::module,
    index: usize,
) -> bool {
    unsafe {
        let mem = &(*module).mem[index];
        addr.wrapping_sub(mem.base as usize) < mem.size as usize
    }
}

/// `within_module_init()` — scan MOD_INIT_TEXT/DATA/RODATA (types 4,5,6).
#[inline(always)]
unsafe fn within_module_init(addr: usize, module: *mut bindings::module) -> bool {
    unsafe {
        within_module_mem_type(addr, module, 4)
            || within_module_mem_type(addr, module, 5)
            || within_module_mem_type(addr, module, 6)
    }
}

/// `init_section_contains(virt, 1)` using linker-provided init bounds.
#[inline(always)]
unsafe fn init_section_contains(virt: usize) -> bool {
    let begin = &raw const init_begin as usize;
    let end = &raw const init_end as usize;
    virt >= begin && virt.wrapping_add(1) <= end
}

#[inline(always)]
unsafe fn alloc_static_call_mod() -> *mut bindings::static_call_mod {
    unsafe {
        // kmalloc index 5 (32-byte cache) for the constant 24-byte object.
        let cache_base = &raw const kmalloc_caches as *const u8;
        let cache = core::ptr::read(cache_base.add(0x28).cast::<*mut bindings::kmem_cache>());
        __kmalloc_cache_noprof(cache, GFP_KERNEL_ZERO, STATIC_CALL_MOD_SIZE)
            .cast::<bindings::static_call_mod>()
    }
}

#[inline(never)]
#[no_mangle]
unsafe fn __static_call_init(
    module: *mut bindings::module,
    start: *mut bindings::static_call_site,
    stop: *mut bindings::static_call_site,
) -> c_int {
    unsafe {
        if start == stop {
            return 0;
        }

        let count = ((stop as isize).wrapping_sub(start as isize)) / 8;
        sort(
            start.cast::<c_void>(),
            count as usize,
            STATIC_CALL_SITE_SIZE,
            Some(static_call_site_cmp),
            Some(static_call_site_swap),
        );

        let mut prev_key: *mut bindings::static_call_key = core::ptr::null_mut();
        let mut site = start;
        while site < stop {
            let site_addr = static_call_addr(site);

            if (!module.is_null() && within_module_init(site_addr, module))
                || (module.is_null() && init_section_contains(site_addr))
            {
                static_call_set_init(site);
            }

            let key = static_call_key(site);
            if key != prev_key {
                prev_key = key;

                if module.is_null() {
                    // Built-in keys store the direct sites pointer in the key.
                    (*key).__bindgen_anon_1.sites = site;
                    (*key).__bindgen_anon_1.type_ =
                        ((*key).__bindgen_anon_1.type_ as usize | 1) as c_ulong;
                } else {
                    let mut site_mod = alloc_static_call_mod();
                    if site_mod.is_null() {
                        return -ENOMEM;
                    }

                    let direct_sites = static_call_key_sites(key);
                    if !direct_sites.is_null() {
                        (*site_mod).mod_ = core::ptr::null_mut();
                        (*site_mod).next = core::ptr::null_mut();
                        (*site_mod).sites = direct_sites;
                        (*key).__bindgen_anon_1.mods = site_mod;

                        site_mod = alloc_static_call_mod();
                        if site_mod.is_null() {
                            return -ENOMEM;
                        }
                    }

                    (*site_mod).mod_ = module;
                    (*site_mod).sites = site;
                    (*site_mod).next = static_call_key_next(key);
                    (*key).__bindgen_anon_1.mods = site_mod;
                }
            }

            arch_static_call_transform(
                site_addr as *mut c_void,
                core::ptr::null_mut(),
                (*key).func,
                static_call_is_tail(site),
            );
            site = site.add(1);
        }

        0
    }
}

#[inline(always)]
unsafe fn addr_conflict(
    site: *mut bindings::static_call_site,
    start: usize,
    end: usize,
) -> c_int {
    let addr = unsafe { static_call_addr(site) };
    if addr <= end && addr.wrapping_add(CALL_INSN_SIZE) > start {
        1
    } else {
        0
    }
}

#[inline(never)]
#[no_mangle]
unsafe fn __static_call_text_reserved(
    iter_start: *mut bindings::static_call_site,
    iter_stop: *mut bindings::static_call_site,
    start: usize,
    end: usize,
    init: bool,
) -> c_int {
    unsafe {
        let mut iter = iter_start;
        while iter < iter_stop {
            if init || !static_call_is_init(iter) {
                if addr_conflict(iter, start, end) != 0 {
                    return 1;
                }
            }
            iter = iter.add(1);
        }
        0
    }
}

unsafe fn __static_call_mod_text_reserved(start: usize, end: usize) -> c_int {
    unsafe {
        rcu_read_lock();
        let mut module = __module_text_address(start as c_ulong);
        // WARN_ON_ONCE's condition remains an evaluated extern call; its
        // result is discarded because warning output is compiled out.
        let _same_module = __module_text_address(end as c_ulong) == module;
        let got = module.is_null() || (*module).state != MODULE_STATE_GOING;
        if !got {
            module = core::ptr::null_mut();
        }
        rcu_read_unlock();

        if module.is_null() {
            return 0;
        }

        let first = (*module).static_call_sites;
        let last = first.offset((*module).num_static_call_sites as isize);
        // CONFIG_MODULE_UNLOAD is unset, so module_put() is empty.
        __static_call_text_reserved(
            first,
            last,
            start,
            end,
            (*module).state == MODULE_STATE_COMING,
        )
    }
}

unsafe fn tramp_key_lookup(addr: usize) -> usize {
    unsafe {
        let mut tramp_key = &raw const start_static_call_tramp_key
            as *const bindings::static_call_tramp_key
            as *mut bindings::static_call_tramp_key;
        let stop = &raw const stop_static_call_tramp_key
            as *const bindings::static_call_tramp_key
            as *mut bindings::static_call_tramp_key;

        while tramp_key != stop {
            let tramp = rel32_target(tramp_key as usize, (*tramp_key).tramp);
            if tramp == addr {
                return rel32_target((tramp_key as usize).wrapping_add(4), (*tramp_key).key);
            }
            tramp_key = tramp_key.add(1);
        }
        0
    }
}

unsafe fn static_call_add_module(module: *mut bindings::module) -> c_int {
    unsafe {
        let start = (*module).static_call_sites;
        let stop = start.offset((*module).num_static_call_sites as isize);
        let mut site = start;

        while site != stop {
            let s_key = __static_call_key(site);
            let addr = s_key & !STATIC_CALL_SITE_FLAGS;

            if kernel_text_address(addr as c_ulong) != 0 {
                let mut key = tramp_key_lookup(addr);
                if key == 0 {
                    _printk(
                        &raw const sc_str_bad_raw_static_call,
                        static_call_addr(site),
                    );
                    return -EINVAL;
                }
                key |= s_key & STATIC_CALL_SITE_FLAGS;
                (*site).key = key.wrapping_sub((site as usize).wrapping_add(4)) as i32;
            }
            site = site.add(1);
        }

        __static_call_init(module, start, stop)
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn static_call_del_module(module: *mut bindings::module) {
    unsafe {
        let start = (*module).static_call_sites;
        let stop = start.offset((*module).num_static_call_sites as isize);
        let mut prev_key: *mut bindings::static_call_key = core::ptr::null_mut();
        let mut site = start;

        while site < stop {
            let key = static_call_key(site);

            if !static_call_key_has_mods(key) {
                break;
            }

            if key != prev_key {
                prev_key = key;

                let mut prev: *mut *mut bindings::static_call_mod =
                    core::ptr::addr_of_mut!((*key).__bindgen_anon_1.mods);
                let mut site_mod = (*key).__bindgen_anon_1.mods;
                while !site_mod.is_null() && (*site_mod).mod_ != module {
                    prev = core::ptr::addr_of_mut!((*site_mod).next);
                    site_mod = (*site_mod).next;
                }

                if !site_mod.is_null() {
                    *prev = (*site_mod).next;
                    kfree(site_mod.cast::<c_void>());
                }
            }
            site = site.add(1);
        }
    }
}

/// Module notifier callback stored in `static_call_module_nb`.
///
/// # Safety
///
/// Notifier-chain callback contract.
unsafe extern "C" fn static_call_module_notify_impl(
    _nb: *mut bindings::notifier_block,
    val: c_ulong,
    data: *mut c_void,
) -> c_int {
    unsafe {
        let module = data.cast::<bindings::module>();
        let mut ret: c_int = 0;

        cpus_read_lock();
        static_call_lock();

        if val == MODULE_STATE_COMING as c_ulong {
            ret = static_call_add_module(module);
            if ret != 0 {
                _printk(&raw const sc_str_alloc_modules);
                static_call_del_module(module);
            }
        } else if val == MODULE_STATE_GOING as c_ulong {
            static_call_del_module(module);
        }

        static_call_unlock();
        cpus_read_unlock();

        // notifier_from_errno(): NOTIFY_OK on success, otherwise
        // NOTIFY_STOP_MASK | (NOTIFY_OK - err).
        if ret != 0 {
            (0x8000 | (1i32.wrapping_sub(ret))) as c_int
        } else {
            1
        }
    }
}

/// Test whether a text range overlaps active static-call sites.
///
/// # Safety
///
/// Upstream static-call core interface contract.
#[no_mangle]
pub unsafe extern "C" fn static_call_text_reserved(start: *mut c_void, end: *mut c_void) -> c_int {
    unsafe {
        let init = core::ptr::read_volatile(&raw const system_state) < SYSTEM_RUNNING;
        let first = &raw const start_static_call_sites
            as *const bindings::static_call_site as *mut bindings::static_call_site;
        let last = &raw const stop_static_call_sites
            as *const bindings::static_call_site as *mut bindings::static_call_site;
        let ret = __static_call_text_reserved(first, last, start as usize, end as usize, init);
        if ret != 0 {
            return ret;
        }
        __static_call_mod_text_reserved(start as usize, end as usize)
    }
}

/// Force static-call initialization to run again before early initcalls.
///
/// # Safety
///
/// Upstream static-call core interface contract.
#[no_mangle]
pub unsafe extern "C" fn static_call_force_reinit() {
    unsafe {
        let value = core::ptr::read_volatile(&raw const static_call_initialized);
        // WARN_ON_ONCE(!initialized) contributes only its condition.
        if value != 0 {
            core::ptr::write_volatile(
                &raw const static_call_initialized as *mut c_int,
                value.wrapping_add(1),
            );
        }
    }
}

/// Early initialization of built-in static calls.
///
/// # Safety
///
/// initcall context only.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn static_call_init() -> c_int {
    unsafe {
        if core::ptr::read_volatile(&raw const static_call_initialized) == 1 {
            return 0;
        }

        cpus_read_lock();
        static_call_lock();
        let first = &raw const start_static_call_sites
            as *const bindings::static_call_site as *mut bindings::static_call_site;
        let last = &raw const stop_static_call_sites
            as *const bindings::static_call_site as *mut bindings::static_call_site;
        let ret = __static_call_init(core::ptr::null_mut(), first, last);
        static_call_unlock();
        cpus_read_unlock();

        if ret != 0 {
            _printk(&raw const sc_str_alloc_static_call);
            core::arch::asm!("ud2", options(att_syntax, nostack, noreturn));
        }

        if core::ptr::read_volatile(&raw const static_call_initialized) == 0 {
            register_module_notifier(
                (&raw const static_call_module_nb).cast_mut().cast::<bindings::notifier_block>(),
            );
        }
        core::ptr::write_volatile(&raw const static_call_initialized as *mut c_int, 1);
        0
    }
}

// .bss layout is object-verified: initialized(4) at +0, padding to +0x10,
// then the zeroed DEFINE_MUTEX storage (24 bytes), total 0x28.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 16",
    ".globl static_call_initialized",
    ".type static_call_initialized,@object",
    "static_call_initialized:",
    ".zero 4",
    ".size static_call_initialized,4",
    ".zero 12",
    ".type static_call_mutex,@object",
    "static_call_mutex:",
    ".zero 24",
    ".size static_call_mutex,24",
    ".previous",
);

// File-local ELF alias for the static notifier callback.
core::arch::global_asm!(
    ".type static_call_module_notify,@function",
    ".set static_call_module_notify, {static_call_module_notify_impl}",
    static_call_module_notify_impl = sym static_call_module_notify_impl,
);

// static_call_module_nb = { .notifier_call = static_call_module_notify }.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 16",
    ".type static_call_module_nb,@object",
    "static_call_module_nb:",
    ".quad static_call_module_notify",
    ".quad 0",
    ".long 0",
    ".long 0",
    ".size static_call_module_nb, .-static_call_module_nb",
    ".previous",
);

// Merged printk strings, object-verified order and contents.
core::arch::global_asm!(
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "__sc_str_alloc_modules:",
    ".ascii \"\\0014Failed to allocate memory for static calls\\n\\0\"",
    "__sc_str_bad_raw_static_call:",
    ".ascii \"\\0014Failed to fixup __raw_static_call() usage at: %ps\\n\\0\"",
    "__sc_str_alloc_static_call:",
    ".ascii \"\\0013Failed to allocate memory for static_call!\\n\\0\"",
    ".previous",
);

// EXPORT_SYMBOL_GPL(__static_call_update): plain 16-byte GPL export entry.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___static_call_update:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\\0\\0\\0\"",
    ".balign 8",
    ".quad __static_call_update",
    ".previous",
);

// early_initcall(static_call_init).
core::arch::global_asm!(
    ".section \".initcallearly.init\", \"a\"",
    "__initcall__kmod_static_call_inline__235_523_static_call_initearly:",
    ".long static_call_init - .",
    ".previous",
);

// __ADDRESSABLE entries: init function first, exported update second.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_static_call_init_236,@object",
    "__UNIQUE_ID_addressable_static_call_init_236:",
    ".quad static_call_init",
    ".size __UNIQUE_ID_addressable_static_call_init_236,8",
    ".type __UNIQUE_ID_addressable___static_call_update_233,@object",
    "__UNIQUE_ID_addressable___static_call_update_233:",
    ".quad __static_call_update",
    ".size __UNIQUE_ID_addressable___static_call_update_233,8",
    ".previous",
);
