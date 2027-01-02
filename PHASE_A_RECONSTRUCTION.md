# Phase A — reconstruction

Recipe used for the genuine batch:

1. Fetch `linux-7.3.7.tar.xz` from cdn.kernel.org into `.cache/`.
2. Install `flex bison bc libelf-dev libssl-dev lld llvm qemu-system-x86
   busybox-static cpio`, the `rust-src` component and `bindgen-cli`.
3. Extract pristine source into `~/.capy/work/pristine/linux-7.3.7`, copy it to
   `~/.capy/work/mtree`, and apply `kernel-integration/linux-7.3.7/series` in
   order with `patch -p1 -N --fuzz=5` (238 patches, zero failures).
4. Copy `evidence/baseline-137/config` to the build directory and run
   `make O=<build> LLVM=1 olddefconfig`.
5. Build unit objects with `make O=<build> LLVM=1 <path>_rust.o`; build the C
   oracle objects from the pristine tree with the same configuration.
