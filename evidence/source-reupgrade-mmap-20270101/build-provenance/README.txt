Build provenance for final mm/mmap_rust.o
=========================================

mmap_rust.o.cmd is the authoritative kbuild command/dependency file copied from
build/mm/.mmap_rust.o.cmd after the final correct-toolchain object rebuild.  It
shows the exact kernel rustc invocation, the crate root tree/mm/mmap_rust.rs,
sibling module dependencies, config wildcard dependency edges, the output
object path, and the objcopy localization step using rust-localize/
mmap_rust.list.

mmap_rust-localize.list is the exact 24-symbol localization list applied to the
integrated object.  These are translation-unit-local production helpers/state
in the C oracle as well; localization is part of normal interface parity, not
hiding extra API.

mmap-object-rebuild.log is the raw locked correct-toolchain make log ending rc
0 with "RUSTC     mm/mmap_rust.o".  The rebuild used
RUSTUP_TOOLCHAIN=1.100.1 / rustc 1.100.1 (20ddd0171 2026-11-25), and repeating
that object rebuild reproduced the final object byte-for-byte.  The final
object hash is d45269a6fc716d0067ef4a3c78a0a35ae2a1a9bc082d4add3597ec2759cfe93f
and the same bytes are copied as ../oracle-objects/mmap-rust-integrated.o.
The complete final bzImage link log is ../final-bzimage-build.log, ending rc 0
with "Kernel: arch/x86/boot/bzImage is ready (#193)"; ../final-fullmake.log
and ../final-fullmake.rc prove that the following full make, including the
small active module set, also completed rc 0.  ../rust-toolchain-scan.txt proves that the final
build tree contains zero rustc-1.95 Rust objects after the accidental host
stable-toolchain drift was corrected.
