savedcmd_mm/mmap_rust.o := OBJTREE=/home/nixon/kernel-build-env/build RUST_MODFILE=mm/mmap_rust rustc --edition=2021 -Zbinary_dep_depinfo=y -Astable_features -Aunused_features -Dnon_ascii_idents -Dunsafe_op_in_unsafe_fn -Wmissing_docs -Wrust_2018_idioms -Wunreachable_pub -Wclippy::all -Wclippy::as_ptr_cast_mut -Wclippy::as_underscore -Wclippy::cast_lossless -Aclippy::collapsible_if -Aclippy::collapsible_match -Wclippy::ignored_unit_patterns -Aclippy::incompatible_msrv -Wclippy::mut_mut -Wclippy::needless_bitwise_bool -Aclippy::needless_lifetimes -Wclippy::no_mangle_with_rust_abi -Wclippy::ptr_as_ptr -Wclippy::ptr_cast_constness -Wclippy::ref_as_ptr -Wclippy::undocumented_unsafe_blocks -Aclippy::uninlined_format_args -Wclippy::unnecessary_safety_comment -Wclippy::unnecessary_safety_doc -Aclippy::unwrap_or_default -Wrustdoc::missing_crate_level_docs -Wrustdoc::unescaped_backticks -Cpanic=abort -Cembed-bitcode=n -Clto=n -Cforce-unwind-tables=n -Ccodegen-units=1 -Csymbol-mangling-version=v0 -Crelocation-model=static -Zfunction-sections=n -Wclippy::float_arithmetic --target=./scripts/target.json -Ctarget-feature=-sse,-sse2,-sse3,-ssse3,-sse4.1,-sse4.2,-avx,-avx2 -Zcf-protection=branch -Cjump-tables=n -Ctarget-cpu=x86-64 -Ztune-cpu=generic -Cno-redzone=y -Ccode-model=kernel -Copt-level=s -Cdebug-assertions=n -Coverflow-checks=y --remap-path-prefix=/home/nixon/kernel-build-env/tree/= --remap-path-scope=macro    @./include/generated/rustc_cfg -Zallow-features=arbitrary_self_types,asm_goto,atomic_from_mut,c_variadic,generic_arg_infer,used_with_arg -Zcrate-attr=no_std -Zcrate-attr='feature(arbitrary_self_types,asm_goto,atomic_from_mut,c_variadic,generic_arg_infer,used_with_arg)' -Zunstable-options --extern pin_init --extern kernel --extern zerocopy --extern zerocopy_derive --crate-type rlib -L ./rust/ --sysroot=/dev/null --out-dir mm/ --emit=dep-info=mm/.mmap_rust.o.d --emit=obj=mm/mmap_rust.o /home/nixon/kernel-build-env/tree/mm/mmap_rust.rs ;objcopy --localize-symbols=./rust-localize/mmap_rust.list mm/mmap_rust.o  

source_mm/mmap_rust.o := /home/nixon/kernel-build-env/tree/mm/mmap_rust.rs

deps_mm/mmap_rust.o := \
  /home/nixon/kernel-build-env/tree/mm/mmap_abi.rs \
    $(wildcard include/config/SMP) \
    $(wildcard include/config/PER_VMA_LOCK) \
    $(wildcard include/config/X86_INTEL_MEMORY_PROTECTION_KEYS) \
    $(wildcard include/config/ARCH_PKEY_BITS) \
    $(wildcard include/config/PGTABLE_LEVELS) \
    $(wildcard include/config/X86_5LEVEL) \
    $(wildcard include/config/HAVE_ARCH_MMAP_RND_BITS) \
    $(wildcard include/config/COMPAT_BRK) \
    $(wildcard include/config/MEMFD_CREATE) \
    $(wildcard include/config/HUGETLBFS) \
    $(wildcard include/config/SHMEM) \
    $(wildcard include/config/SWAP) \
    $(wildcard include/config/SYSCTL) \
    $(wildcard include/config/MEMORY_HOTPLUG) \
    $(wildcard include/config/TRANSPARENT_HUGEPAGE) \
    $(wildcard include/config/USERFAULTFD) \
    $(wildcard include/config/NUMA) \
    $(wildcard include/config/KSM) \
    $(wildcard include/config/UPROBES) \
    $(wildcard include/config/MULTIUSER) \
    $(wildcard include/config/AUDIT) \
    $(wildcard include/config/PROC_FS) \
    $(wildcard include/config/X86_USER_SHADOW_STACK) \
    $(wildcard include/config/STACK_GROWSUP) \
    $(wildcard include/config/LOCKDEP) \
    $(wildcard include/config/DEBUG_VM) \
    $(wildcard include/config/BUG) \
    $(wildcard include/config/MEM_SOFT_DIRTY) \
    $(wildcard include/config/ADDRESS_MASKING) \
  /home/nixon/kernel-build-env/tree/mm/mmap_core.rs \
  /home/nixon/kernel-build-env/tree/mm/mmap_lifecycle.rs \
  ./rust/libcore.rmeta \
  ./rust/libkernel.rmeta \
  ./rust/libffi.rmeta \
  ./rust/libcompiler_builtins.rmeta \
  ./rust/libpin_init.rmeta \
  ./rust/libpin_init_internal.so \
  ./rust/libmacros.so \
  ./rust/libzerocopy.rmeta \
  ./rust/libbindings.rmeta \
  ./rust/libzerocopy_derive.so \
  ./rust/libuapi.rmeta \
  ./rust/libbuild_error.rmeta \

mm/mmap_rust.o: $(deps_mm/mmap_rust.o)

$(deps_mm/mmap_rust.o):
