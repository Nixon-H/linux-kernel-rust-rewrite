// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/user_alloc.c — KUnit userspace memory resources — exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y, CONFIG_MMU=y, CONFIG_X86_64=y,
//! CONFIG_IA32_EMULATION is unset. Object-verified immediates include
//! GFP_KERNEL=0xcc0, __GFP_ZERO=0x100, -ENOMEM=-12, sizeof(kunit_resource)=0x38,
//! sizeof(kunit_vm_mmap_resource)=0x10, task mm=0x3c8, signal=0x5d0,
//! mm.task_size=0x60, and rlim[RLIMIT_STACK]=signal+0x1b8. The x86 TASK_SIZE_MAX
//! alternative is emitted inline with cpuid feature LA57=528. The .modinfo
//! import namespace is one concatenated static.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;
const IA32_PAGE_OFFSET_DEFAULT: c_ulong = 0xffffe000;
const IA32_PAGE_OFFSET_3GB: c_ulong = 0xc0000000;
const KUNIT_RESOURCE_SIZE: usize = core::mem::size_of::<bindings::kunit_resource>();
const KUNIT_RESOURCE_KMALLOC_INDEX: usize = 6;

/// `vm_mmap()` arguments, exactly as in the C file.
#[repr(C)]
struct KunitVmMmapParams {
    file: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    prot: c_ulong,
    flag: c_ulong,
    offset: c_ulong,
}

/// Resource payload for a userspace mapping.
#[repr(C)]
struct KunitVmMmapResource {
    addr: c_ulong,
    size: usize,
}

/// Read the current task through the x86 `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    // SAFETY: this is the exact non-volatile per-cpu current-task read used by
    // x86 when CONFIG_USE_X86_SEG_SUPPORT=y. It reads the current CPU's
    // immutable-for-this-task pointer and does not mutate state.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// Compute the upstream x86-64 TASK_SIZE_MAX through its LA57 alternative.
#[inline(always)]
unsafe fn task_size_max() -> c_ulong {
    let out: u64;
    // SAFETY: this is the exact alternative_io composition from
    // arch/x86/include/asm/page_64.h. The normal instruction is the 47-bit
    // limit; the .altinstructions entry patches in the 56-bit limit when the
    // LA57 CPU feature (528) is present. Both instructions have length 10.
    unsafe {
        core::arch::asm!(
            "# ALT: oldinstr\n\t",
            "771:\n\t",
            "movq $0x7ffffffff000, {out}\n",
            "772:\n",
            "# ALT: padding\n\t",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90\n",
            "773:\n\t",
            ".pushsection .altinstructions, \"aM\", @progbits, 14\n\t",
            ".long 771b - .\n\t",
            ".long 774f - .\n\t",
            ".4byte 528\n\t",
            ".byte 773b-771b\n\t",
            ".byte 775f-774f\n\t",
            ".popsection\n\t",
            ".pushsection .altinstr_replacement, \"ax\"\n",
            "912:\n\t",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8\n\t",
            ".long 912b - ., 1\n\t",
            ".popsection\n",
            "# ALT: replacement\n",
            "774:\n\t",
            "movq $0xfffffffffff000, {out}\n",
            "775:\n\t",
            ".popsection",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as c_ulong
}

/// Allocate a zeroed constant-size kunit_resource through the exact kmalloc fast path.
#[inline(always)]
unsafe fn kzalloc_kunit_resource(gfp: bindings::gfp_t) -> *mut bindings::kunit_resource {
    // SAFETY: `kmalloc_caches` is the upstream cache table. For a constant
    // 0x38-byte normal allocation, kmalloc_index() is 6 and kmalloc_type() is
    // KMALLOC_NORMAL (0); row zero is contiguous at the table base.
    unsafe {
        let table = core::ptr::addr_of!(bindings::kmalloc_caches) as *const *mut bindings::kmem_cache;
        let cache = *table.add(KUNIT_RESOURCE_KMALLOC_INDEX);
        bindings::__kmalloc_cache_noprof(
            cache,
            gfp | bindings::__GFP_ZERO,
            KUNIT_RESOURCE_SIZE,
        ) as *mut bindings::kunit_resource
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn kunit_vm_mmap_free(res: *mut bindings::kunit_resource) {
    // SAFETY: the resource core supplies a live resource object. `data` is
    // either null or a kmemdup allocation owned by this resource.
    unsafe {
        let vres = (*res).data as *mut KunitVmMmapResource;
        bindings::kfree(vres as *mut c_void);
        (*res).data = core::ptr::null_mut();
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn kunit_vm_mmap_init(
    res: *mut bindings::kunit_resource,
    context: *mut c_void,
) -> c_int {
    let p = context as *mut KunitVmMmapParams;
    let mut vres = KunitVmMmapResource { addr: 0, size: 0 };

    // SAFETY: KUnit passes a live resource and the vm_mmap parameter block
    // whose address was supplied to kunit_alloc_resource. All extern calls use
    // the pointer/length contracts of their upstream C declarations.
    unsafe {
        let ret = kunit_attach_mm();
        if ret != 0 {
            return ret;
        }

        vres.size = (*p).len;
        vres.addr = bindings::vm_mmap(
            (*p).file,
            (*p).addr,
            (*p).len,
            (*p).prot,
            (*p).flag,
            (*p).offset,
        );
        if vres.addr == 0 {
            return -ENOMEM;
        }

        (*res).data = bindings::kmemdup_noprof(
            core::ptr::addr_of!(vres) as *const c_void,
            core::mem::size_of::<KunitVmMmapResource>(),
            bindings::GFP_KERNEL,
        );
        if (*res).data.is_null() {
            bindings::vm_munmap(vres.addr, vres.size);
            return -ENOMEM;
        }
    }

    0
}

/// Attach an mm_struct to the current kernel thread when needed.
///
/// # Safety
///
/// This mutates the current task's memory-management state exactly like the C
/// API and must only be called in a thread context where that mutation is valid.
#[no_mangle]
pub unsafe extern "C" fn kunit_attach_mm() -> c_int {
    // SAFETY: the per-cpu current pointer is valid. If an mm is allocated by
    // mm_alloc(), it is a live object whose task_size field may be initialized;
    // the arch and kthread externs receive the same arguments as upstream.
    unsafe {
        let current = get_current();
        if !(*current).mm.is_null() {
            return 0;
        }

        /* CONFIG_MMU=y, so this compile-time-false branch is eliminated. */
        if !true {
            return -EINVAL;
        }

        let mm = bindings::mm_alloc();
        if mm.is_null() {
            return -ENOMEM;
        }

        /* Define the task size. */
        let task_size = if ((*current).thread_info.flags
            & (1usize << bindings::TIF_ADDR32))
            != 0
        {
            if ((*current).personality & bindings::ADDR_LIMIT_3GB) != 0 {
                IA32_PAGE_OFFSET_3GB
            } else {
                IA32_PAGE_OFFSET_DEFAULT
            }
        } else {
            task_size_max()
        };
        (*mm).__bindgen_anon_1.task_size = task_size;

        /* Make sure we can allocate new VMAs. */
        let rlim_stack = core::ptr::addr_of_mut!((*(*current).signal).rlim)
            .cast::<bindings::rlimit>()
            .add(bindings::RLIMIT_STACK as usize);
        bindings::arch_pick_mmap_layout(mm, rlim_stack);

        /* Attach the mm. It will be cleaned up when the process dies. */
        bindings::kthread_use_mm(mm);
    }

    0
}

/// Allocate a test-managed userspace mapping.
///
/// # Safety
///
/// All pointer and mapping arguments must satisfy the upstream C API contract;
/// `test` must be a live KUnit test object.
#[no_mangle]
pub unsafe extern "C" fn kunit_vm_mmap(
    test: *mut bindings::kunit,
    file: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    prot: c_ulong,
    flag: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    let mut params = KunitVmMmapParams {
        file,
        addr,
        len,
        prot,
        flag,
        offset,
    };

    // SAFETY: `params` lives until __kunit_add_resource has consumed it. The
    // resource allocation and callbacks have exactly the upstream C types and
    // ownership rules.
    unsafe {
        let res = kzalloc_kunit_resource(bindings::GFP_KERNEL);
        if res.is_null() {
            return 0;
        }

        (*res).should_kfree = true;
        if bindings::__kunit_add_resource(
            test,
            Some(kunit_vm_mmap_init),
            Some(kunit_vm_mmap_free),
            res,
            core::ptr::addr_of_mut!(params) as *mut c_void,
        ) == 0
        {
            let vres = (*res).data as *mut KunitVmMmapResource;
            if !vres.is_null() {
                return (*vres).addr;
            }
        }
    }

    0
}

// Emit modinfo, export, and addressable records in one ordered block rather
// than relying on the relative order of independent global_asm items.
core::arch::global_asm!(
    ".section \".modinfo\", \"a\"",
    ".type __UNIQUE_ID_modinfo_350, @object",
    "__UNIQUE_ID_modinfo_350:",
    ".asciz \"kunit.import_ns=EXPORTED_FOR_KUNIT_TESTING\"",
    ".size __UNIQUE_ID_modinfo_350, 43",
    ".previous",
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kunit_attach_mm:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_attach_mm",
    "__export_symbol_kunit_vm_mmap:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_vm_mmap",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_kunit_vm_mmap_349, @object",
    "__UNIQUE_ID_addressable_kunit_vm_mmap_349:",
    ".quad kunit_vm_mmap",
    ".size __UNIQUE_ID_addressable_kunit_vm_mmap_349, 8",
    ".type __UNIQUE_ID_addressable_kunit_attach_mm_348, @object",
    "__UNIQUE_ID_addressable_kunit_attach_mm_348:",
    ".quad kunit_attach_mm",
    ".size __UNIQUE_ID_addressable_kunit_attach_mm_348, 8",
    ".previous",
);
