// SPDX-License-Identifier: GPL-2.0-or-later
//! Exception table sorting, trimming, and searching.
//!
//! Pure Rust implementation of `lib/extable.c` for the architectures that
//! support Rust in the kernel. The structure layout and relative/absolute
//! entry encoding are architecture-dependent; the architecture-specific
//! behavior is preserved with compile-time architecture selection.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};
use kernel::prelude::*;

// `ARCH_HAS_RELATIVE_EXTABLE` architectures among those with `HAVE_RUST`.
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "loongarch64",
    target_arch = "powerpc",
    target_arch = "powerpc64",
    target_arch = "riscv32",
    target_arch = "riscv64",
    target_arch = "s390x",
    target_arch = "x86_64"
))]
#[inline]
fn ex_to_insn(x: *const bindings::exception_table_entry) -> c_ulong {
    // SAFETY: The caller provides a valid exception-table entry, as in the C
    // implementation. Relative encodings are unsigned arithmetic modulo the
    // machine word size; use wrapping arithmetic to preserve that behavior.
    unsafe { (core::ptr::addr_of!((*x).insn) as c_ulong).wrapping_add((*x).insn as c_ulong) }
}

// ARM is the only `HAVE_RUST` architecture using absolute exception-table
// entries. Rust is only enabled there for little-endian ARMv7, whose entries
// are the asm-generic absolute `unsigned long` encoding.
#[cfg(target_arch = "arm")]
#[inline]
fn ex_to_insn(x: *const bindings::exception_table_entry) -> c_ulong {
    // SAFETY: The caller provides a valid exception-table entry, as in the C
    // implementation.
    unsafe { (*x).insn }
}

#[cfg(not(any(
    target_arch = "aarch64",
    target_arch = "arm",
    target_arch = "loongarch64",
    target_arch = "powerpc",
    target_arch = "powerpc64",
    target_arch = "riscv32",
    target_arch = "riscv64",
    target_arch = "s390x",
    target_arch = "x86_64"
)))]
compile_error!("lib/extable.c semantics are not defined for this Rust target architecture");

#[cfg(any(
    target_arch = "aarch64",
    target_arch = "loongarch64",
    target_arch = "powerpc",
    target_arch = "powerpc64",
    target_arch = "riscv32",
    target_arch = "riscv64",
    target_arch = "s390x",
    target_arch = "x86_64"
))]
unsafe extern "C" fn swap_ex(a: *mut c_void, b: *mut c_void, _size: c_int) {
    let x = a.cast::<bindings::exception_table_entry>();
    let y = b.cast::<bindings::exception_table_entry>();

    // Preserve the C implementation's conversion of the byte difference to
    // `int`. Valid exception tables are small enough that no truncation
    // occurs; `as` also gives the kernel-toolchain behavior for the full
    // conversion domain.
    let delta = (b as isize).wrapping_sub(a as isize) as c_int;

    // SAFETY: `sort` invokes this callback with two valid entries from the
    // exception table being sorted. The field updates implement the relative
    // relocation adjustment exactly as the C implementation does. Wrapping
    // arithmetic is used because the C operation is modulo the machine word.
    unsafe {
        let tmp = core::ptr::read(x);

        (*x).insn = (*y).insn.wrapping_add(delta);
        (*y).insn = tmp.insn.wrapping_sub(delta);

        // Most relative-extable architectures use the generic fixup update.
        // x86 has a `swap_ex_entry_fixup` override, but it expands to this
        // same pair of operations.
        (*x).fixup = (*y).fixup.wrapping_add(delta);
        (*y).fixup = tmp.fixup.wrapping_sub(delta);

        // Architectures with additional entry fields copy those fields
        // unchanged. alpha is not a Rust target architecture; the hppa/ia64/
        // microblaze/mips/nios2/openrisc/sh/sparc variants likewise do not
        // have Rust support and are intentionally not approximated here.
        #[cfg(target_arch = "x86_64")]
        {
            (*x).data = (*y).data;
            (*y).data = tmp.data;
        }

        #[cfg(any(
            target_arch = "aarch64",
            target_arch = "loongarch64",
            target_arch = "riscv32",
            target_arch = "riscv64",
            target_arch = "s390x"
        ))]
        {
            (*x).type_ = (*y).type_;
            (*y).type_ = tmp.type_;
            (*x).data = (*y).data;
            (*y).data = tmp.data;
        }
    }
}

unsafe extern "C" fn cmp_ex_sort(a: *const c_void, b: *const c_void) -> c_int {
    let x = a.cast::<bindings::exception_table_entry>();
    let y = b.cast::<bindings::exception_table_entry>();
    let x_insn = ex_to_insn(x);
    let y_insn = ex_to_insn(y);

    if x_insn > y_insn {
        1
    } else if x_insn < y_insn {
        -1
    } else {
        0
    }
}

unsafe extern "C" fn cmp_ex_search(key: *const c_void, element: *const c_void) -> c_int {
    let key = key.cast::<c_ulong>();
    let element = element.cast::<bindings::exception_table_entry>();

    // SAFETY: `bsearch` supplies a valid key pointer and a valid entry
    // pointer. Read the key exactly once, as the C comparator does.
    let key_value = unsafe { *key };
    let element_insn = ex_to_insn(element);

    if key_value > element_insn {
        1
    } else if key_value < element_insn {
        -1
    } else {
        0
    }
}

/// Sort the exception table entries in `[start, finish)`.
///
/// This is the Rust implementation of the C `sort_extable` ABI.
#[export]
pub unsafe extern "C" fn sort_extable(
    start: *mut bindings::exception_table_entry,
    finish: *mut bindings::exception_table_entry,
) {
    // SAFETY: `start` and `finish` delimit one object or array by contract,
    // so `offset_from` has the same result as the C pointer subtraction.
    let num = unsafe { finish.offset_from(start) } as usize;

    #[cfg(any(
        target_arch = "aarch64",
        target_arch = "loongarch64",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "s390x",
        target_arch = "x86_64"
    ))]
    let swap: bindings::swap_func_t = Some(swap_ex);

    #[cfg(target_arch = "arm")]
    let swap: bindings::swap_func_t = None;

    // SAFETY: The caller supplies a valid extable range. The comparison and
    // swap callbacks have the exact signatures required by the C `sort` ABI.
    unsafe {
        bindings::sort(
            start.cast::<c_void>(),
            num,
            core::mem::size_of::<bindings::exception_table_entry>(),
            Some(cmp_ex_sort),
            swap,
        );
    }
}

#[cfg(CONFIG_MODULES = "y")]
fn within_module_mem_type(
    addr: c_ulong,
    module: *const bindings::module,
    mem_type: bindings::mod_mem_type,
) -> bool {
    // SAFETY: The caller passes a valid module object. This is the same
    // memory-window predicate used by the C `within_module_mem_type` macro.
    unsafe {
        let memory = &(*module).mem[mem_type as usize];
        let base = memory.base as c_ulong;
        addr.wrapping_sub(base) < memory.size as c_ulong
    }
}

#[cfg(CONFIG_MODULES = "y")]
fn within_module_init(addr: c_ulong, module: *const bindings::module) -> bool {
    within_module_mem_type(addr, module, bindings::mod_mem_type_MOD_INIT_TEXT)
        || within_module_mem_type(addr, module, bindings::mod_mem_type_MOD_INIT_DATA)
        || within_module_mem_type(addr, module, bindings::mod_mem_type_MOD_INIT_RODATA)
}

/// Trim init exception-table entries from a module after initialization.
///
/// This is the Rust implementation of the C `trim_init_extable` ABI.
#[cfg(CONFIG_MODULES = "y")]
#[export]
pub unsafe extern "C" fn trim_init_extable(module: *mut bindings::module) {
    // SAFETY: The module loader passes a valid, mutable module object whose
    // extable pointer/count pair describes the module exception table. This
    // is the same invariant relied on by the C implementation.
    unsafe {
        while (*module).num_exentries != 0
            && within_module_init(ex_to_insn((*module).extable), module)
        {
            (*module).extable = (*module).extable.add(1);
            (*module).num_exentries -= 1;
        }

        while (*module).num_exentries != 0
            && within_module_init(
                ex_to_insn((*module).extable.add((*module).num_exentries as usize - 1)),
                module,
            )
        {
            (*module).num_exentries -= 1;
        }
    }
}

/// Search a sorted exception table for `value`.
///
/// This is the Rust implementation of the C `search_extable` ABI.
#[export]
pub unsafe extern "C" fn search_extable(
    base: *const bindings::exception_table_entry,
    num: usize,
    value: c_ulong,
) -> *const bindings::exception_table_entry {
    // `bsearch` expects the address of a key object. Keep the key in a local
    // object with the exact C key type, as in `lib/extable.c`.
    let key = value;

    // SAFETY: The caller supplies a sorted table of `num` entries. `key`
    // outlives the call, and the comparator implements the same ordering as
    // the C implementation.
    unsafe {
        bindings::bsearch(
            core::ptr::addr_of!(key).cast::<c_void>(),
            base.cast::<c_void>(),
            num,
            core::mem::size_of::<bindings::exception_table_entry>(),
            Some(cmp_ex_search),
        )
        .cast::<bindings::exception_table_entry>()
    }
}

struct ExtableRust;

impl kernel::Module for ExtableRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: ExtableRust,
    name: "extable",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Exception table sorting, trimming, and searching implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(extable_rust)]
mod tests {
    use super::*;

    #[cfg(any(
        target_arch = "aarch64",
        target_arch = "loongarch64",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "s390x",
        target_arch = "x86_64"
    ))]
    fn encode_relative(field: *mut c_int, target: c_ulong) -> c_int {
        target.wrapping_sub(field as c_ulong) as c_int
    }

    unsafe fn write_insn_target(entry: *mut bindings::exception_table_entry, target: c_ulong) {
        #[cfg(target_arch = "arm")]
        // SAFETY: the test passes a valid, writable entry object.
        unsafe {
            (*entry).insn = target;
        }

        #[cfg(any(
            target_arch = "aarch64",
            target_arch = "loongarch64",
            target_arch = "powerpc",
            target_arch = "powerpc64",
            target_arch = "riscv32",
            target_arch = "riscv64",
            target_arch = "s390x",
            target_arch = "x86_64"
        ))]
        unsafe {
            let field = core::ptr::addr_of_mut!((*entry).insn);
            *field = encode_relative(field, target);
        }
    }

    unsafe fn write_fixup_target(entry: *mut bindings::exception_table_entry, target: c_ulong) {
        #[cfg(target_arch = "arm")]
        // SAFETY: the test passes a valid, writable entry object.
        unsafe {
            (*entry).fixup = target;
        }

        #[cfg(any(
            target_arch = "aarch64",
            target_arch = "loongarch64",
            target_arch = "powerpc",
            target_arch = "powerpc64",
            target_arch = "riscv32",
            target_arch = "riscv64",
            target_arch = "s390x",
            target_arch = "x86_64"
        ))]
        unsafe {
            let field = core::ptr::addr_of_mut!((*entry).fixup);
            *field = encode_relative(field, target);
        }
    }

    unsafe fn decode_fixup_target(entry: *const bindings::exception_table_entry) -> c_ulong {
        #[cfg(target_arch = "arm")]
        // SAFETY: the test passes a valid entry object.
        unsafe {
            (*entry).fixup
        }

        #[cfg(any(
            target_arch = "aarch64",
            target_arch = "loongarch64",
            target_arch = "powerpc",
            target_arch = "powerpc64",
            target_arch = "riscv32",
            target_arch = "riscv64",
            target_arch = "s390x",
            target_arch = "x86_64"
        ))]
        unsafe {
            (core::ptr::addr_of!((*entry).fixup) as c_ulong).wrapping_add((*entry).fixup as c_ulong)
        }
    }

    #[cfg(target_arch = "x86_64")]
    unsafe fn metadata_data(entry: *const bindings::exception_table_entry) -> c_int {
        // SAFETY: the test passes a valid entry object.
        unsafe { (*entry).data }
    }

    #[cfg(any(
        target_arch = "aarch64",
        target_arch = "loongarch64",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "s390x"
    ))]
    unsafe fn metadata_data(entry: *const bindings::exception_table_entry) -> c_int {
        // SAFETY: the test passes a valid entry object.
        unsafe { (*entry).data as c_int }
    }

    #[cfg(any(
        target_arch = "aarch64",
        target_arch = "loongarch64",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "s390x"
    ))]
    unsafe fn metadata_type(entry: *const bindings::exception_table_entry) -> c_int {
        // SAFETY: the test passes a valid entry object.
        unsafe { (*entry).type_ as c_int }
    }

    unsafe fn write_metadata(entry: *mut bindings::exception_table_entry, marker: c_int) {
        #[cfg(not(any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "loongarch64",
            target_arch = "riscv32",
            target_arch = "riscv64",
            target_arch = "s390x"
        )))]
        let _ = (entry, marker);

        #[cfg(target_arch = "x86_64")]
        // SAFETY: the test passes a valid, writable entry object.
        unsafe {
            (*entry).data = marker;
        }

        #[cfg(any(
            target_arch = "aarch64",
            target_arch = "loongarch64",
            target_arch = "riscv32",
            target_arch = "riscv64",
            target_arch = "s390x"
        ))]
        unsafe {
            (*entry).type_ = marker as kernel::ffi::c_short;
            (*entry).data = marker as kernel::ffi::c_short;
        }
    }

    fn fill_entries(
        entries: &mut [bindings::exception_table_entry],
        insn_targets: &[c_ulong],
        fixup_targets: &[c_ulong],
    ) {
        for i in 0..entries.len() {
            entries[i] = bindings::exception_table_entry::default();
            // SAFETY: `entries[i]` is a live, writable entry owned by the test.
            unsafe {
                write_insn_target(&mut entries[i], insn_targets[i]);
                write_fixup_target(&mut entries[i], fixup_targets[i]);
                write_metadata(&mut entries[i], i as c_int + 1);
            }
        }
    }

    #[test]
    fn sort_extable_sorts_and_preserves_entry_identity() {
        let mut entries = [bindings::exception_table_entry::default(); 5];
        let base = entries.as_mut_ptr() as c_ulong;
        let insn_targets = [
            base.wrapping_add(0x100),
            base.wrapping_add(0x80),
            base.wrapping_add(0x140),
            base.wrapping_add(0xc0),
            base.wrapping_add(0x120),
        ];
        let fixup_targets = [
            base.wrapping_add(0x280),
            base.wrapping_add(0x200),
            base.wrapping_add(0x2c0),
            base.wrapping_add(0x220),
            base.wrapping_add(0x260),
        ];

        fill_entries(&mut entries, &insn_targets, &fixup_targets);

        // SAFETY: the pointer pair covers the complete live test array.
        unsafe {
            sort_extable(
                entries.as_mut_ptr(),
                entries.as_mut_ptr().add(entries.len()),
            );
        }

        for i in 0..entries.len() {
            let insn = ex_to_insn(&entries[i]);
            // SAFETY: `entries[i]` is a live entry after sorting.
            let fixup = unsafe { decode_fixup_target(&entries[i]) };

            if i != 0 {
                assert!(ex_to_insn(&entries[i - 1]) < insn);
            }

            let mut matched = false;
            let mut original_index = 0usize;
            for j in 0..entries.len() {
                if insn_targets[j] == insn && fixup_targets[j] == fixup {
                    matched = true;
                    original_index = j;
                }
            }
            assert!(matched);

            #[cfg(any(
                target_arch = "x86_64",
                target_arch = "aarch64",
                target_arch = "loongarch64",
                target_arch = "riscv32",
                target_arch = "riscv64",
                target_arch = "s390x"
            ))]
            unsafe {
                assert_eq!(metadata_data(&entries[i]), original_index as c_int + 1);
            }

            #[cfg(any(
                target_arch = "aarch64",
                target_arch = "loongarch64",
                target_arch = "riscv32",
                target_arch = "riscv64",
                target_arch = "s390x"
            ))]
            unsafe {
                assert_eq!(metadata_type(&entries[i]), original_index as c_int + 1);
            }
        }
    }

    #[cfg(any(
        target_arch = "aarch64",
        target_arch = "loongarch64",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "s390x",
        target_arch = "x86_64"
    ))]
    #[test]
    fn swap_ex_adjusts_relative_offsets() {
        let mut x = bindings::exception_table_entry::default();
        let mut y = bindings::exception_table_entry::default();
        let base = core::ptr::addr_of_mut!(x) as c_ulong;
        let x_insn = base.wrapping_add(0x100);
        let x_fixup = base.wrapping_add(0x180);
        let y_insn = base.wrapping_add(0x200);
        let y_fixup = base.wrapping_add(0x280);

        // SAFETY: `x` and `y` are live, writable entries owned by the test, and
        // the swap callback is invoked with their valid addresses.
        unsafe {
            write_insn_target(&mut x, x_insn);
            write_fixup_target(&mut x, x_fixup);
            write_metadata(&mut x, 11);
            write_insn_target(&mut y, y_insn);
            write_fixup_target(&mut y, y_fixup);
            write_metadata(&mut y, 22);

            swap_ex(
                core::ptr::addr_of_mut!(x).cast::<c_void>(),
                core::ptr::addr_of_mut!(y).cast::<c_void>(),
                core::mem::size_of::<bindings::exception_table_entry>() as c_int,
            );

            assert_eq!(ex_to_insn(&x), y_insn);
            assert_eq!(decode_fixup_target(&x), y_fixup);
            assert_eq!(ex_to_insn(&y), x_insn);
            assert_eq!(decode_fixup_target(&y), x_fixup);
        }

        #[cfg(any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "loongarch64",
            target_arch = "riscv32",
            target_arch = "riscv64",
            target_arch = "s390x"
        ))]
        // SAFETY: `x` and `y` remain live entries after the swap.
        unsafe {
            assert_eq!(metadata_data(&x), 22);
            assert_eq!(metadata_data(&y), 11);
        }
    }

    #[test]
    fn search_extable_finds_exact_values_only() {
        let mut entries = [bindings::exception_table_entry::default(); 5];
        let base = entries.as_mut_ptr() as c_ulong;
        let insn_targets = [
            base.wrapping_add(0x100),
            base.wrapping_add(0x80),
            base.wrapping_add(0x140),
            base.wrapping_add(0xc0),
            base.wrapping_add(0x120),
        ];
        let fixup_targets = [base; 5];

        fill_entries(&mut entries, &insn_targets, &fixup_targets);

        // SAFETY: the pointer pair covers the complete live test array.
        unsafe {
            sort_extable(
                entries.as_mut_ptr(),
                entries.as_mut_ptr().add(entries.len()),
            );
        }

        for target in insn_targets {
            // SAFETY: the sorted test array is live for the duration of the search.
            let found = unsafe { search_extable(entries.as_ptr(), entries.len(), target) };
            assert!(!found.is_null());
            assert_eq!(ex_to_insn(found), target);
        }

        let absent = base.wrapping_add(0x81);
        // SAFETY: the sorted test array is live for the duration of the search.
        let found = unsafe { search_extable(entries.as_ptr(), entries.len(), absent) };
        assert!(found.is_null());
    }

    #[cfg(CONFIG_MODULES = "y")]
    #[test]
    fn trim_init_extable_trims_sorted_init_ranges() {
        let mut entries = [bindings::exception_table_entry::default(); 6];
        let base = entries.as_mut_ptr() as c_ulong;
        let insn_targets = [
            base.wrapping_add(0x80),
            base.wrapping_add(0xa0),
            base.wrapping_add(0xc0),
            base.wrapping_add(0xe0),
            base.wrapping_add(0x100),
            base.wrapping_add(0x120),
        ];
        let fixup_targets = [base; 6];

        fill_entries(&mut entries, &insn_targets, &fixup_targets);

        let mut module = bindings::module::default();
        let text = bindings::mod_mem_type_MOD_INIT_TEXT as usize;
        let data = bindings::mod_mem_type_MOD_INIT_DATA as usize;

        module.mem[text].base = insn_targets[0] as *mut c_void;
        module.mem[text].size = (insn_targets[1] - insn_targets[0] + 1) as kernel::ffi::c_uint;
        module.mem[data].base = insn_targets[4] as *mut c_void;
        module.mem[data].size = (insn_targets[5] - insn_targets[4] + 1) as kernel::ffi::c_uint;
        module.extable = entries.as_mut_ptr();
        module.num_exentries = entries.len() as kernel::ffi::c_uint;

        // SAFETY: the mock module points at the live sorted test array and its
        // memory windows satisfy the module-memory contract for this arithmetic test.
        unsafe {
            trim_init_extable(&mut module);
        }

        assert_eq!(module.num_exentries, 2);
        // SAFETY: index 2 is inside the six-entry test array.
        assert!(module.extable == unsafe { entries.as_mut_ptr().add(2) });
        // SAFETY: trimming leaves two valid entries starting at `module.extable`.
        assert_eq!(ex_to_insn(unsafe { &*module.extable }), insn_targets[2]);
        assert_eq!(
            // SAFETY: the second remaining entry is inside the test array.
            ex_to_insn(unsafe { &*module.extable.add(1) }),
            insn_targets[3]
        );
    }
}
