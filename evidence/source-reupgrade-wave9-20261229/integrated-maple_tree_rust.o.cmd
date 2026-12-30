savedcmd_lib/maple_tree_rust.o := OBJTREE=/home/nixon/kernel-build-env/build RUST_MODFILE=lib/maple_tree_rust rustc --edition=2021 -Zbinary_dep_depinfo=y -Astable_features -Aunused_features -Dnon_ascii_idents -Dunsafe_op_in_unsafe_fn -Wmissing_docs -Wrust_2018_idioms -Wunreachable_pub -Wclippy::all -Wclippy::as_ptr_cast_mut -Wclippy::as_underscore -Wclippy::cast_lossless -Aclippy::collapsible_if -Aclippy::collapsible_match -Wclippy::ignored_unit_patterns -Aclippy::incompatible_msrv -Wclippy::mut_mut -Wclippy::needless_bitwise_bool -Aclippy::needless_lifetimes -Wclippy::no_mangle_with_rust_abi -Wclippy::ptr_as_ptr -Wclippy::ptr_cast_constness -Wclippy::ref_as_ptr -Wclippy::undocumented_unsafe_blocks -Aclippy::uninlined_format_args -Wclippy::unnecessary_safety_comment -Wclippy::unnecessary_safety_doc -Aclippy::unwrap_or_default -Wrustdoc::missing_crate_level_docs -Wrustdoc::unescaped_backticks -Cpanic=abort -Cembed-bitcode=n -Clto=n -Cforce-unwind-tables=n -Ccodegen-units=1 -Csymbol-mangling-version=v0 -Crelocation-model=static -Zfunction-sections=n -Wclippy::float_arithmetic --target=./scripts/target.json -Ctarget-feature=-sse,-sse2,-sse3,-ssse3,-sse4.1,-sse4.2,-avx,-avx2 -Zcf-protection=branch -Cjump-tables=n -Ctarget-cpu=x86-64 -Ztune-cpu=generic -Cno-redzone=y -Ccode-model=kernel -Copt-level=s -Cdebug-assertions=n -Coverflow-checks=y --remap-path-prefix=/home/nixon/kernel-build-env/tree/= --remap-path-scope=macro    @./include/generated/rustc_cfg -Zallow-features=arbitrary_self_types,asm_goto,atomic_from_mut,c_variadic,generic_arg_infer,used_with_arg -Zcrate-attr=no_std -Zcrate-attr='feature(arbitrary_self_types,asm_goto,atomic_from_mut,c_variadic,generic_arg_infer,used_with_arg)' -Zunstable-options --extern pin_init --extern kernel --extern zerocopy --extern zerocopy_derive --crate-type rlib -L ./rust/ --sysroot=/dev/null --out-dir lib/ --emit=dep-info=lib/.maple_tree_rust.o.d --emit=obj=lib/maple_tree_rust.o /home/nixon/kernel-build-env/tree/lib/maple_tree_rust.rs ;objcopy --localize-symbols=./rust-localize/maple_tree_rust.list lib/maple_tree_rust.o  

source_lib/maple_tree_rust.o := /home/nixon/kernel-build-env/tree/lib/maple_tree_rust.rs

deps_lib/maple_tree_rust.o := \
    $(wildcard include/config/DEBUG_MAPLE_TREE) \
    $(wildcard include/config/BUG) \
  /home/nixon/kernel-build-env/tree/lib/maple_tree_encoding.rs \
  /home/nixon/kernel-build-env/tree/lib/maple_tree_core.rs \
  /home/nixon/kernel-build-env/tree/lib/maple_tree_write.rs \
  /home/nixon/kernel-build-env/tree/lib/maple_tree_walk.rs \
  /home/nixon/kernel-build-env/tree/lib/maple_tree_api.rs \
  ./rust/libcore.rmeta \
  ./rust/libcompiler_builtins.rmeta \

lib/maple_tree_rust.o: $(deps_lib/maple_tree_rust.o)

$(deps_lib/maple_tree_rust.o):
