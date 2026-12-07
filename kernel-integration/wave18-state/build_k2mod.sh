#!/bin/bash
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
SRC=/home/ubuntu/kernel2; BUILD=/home/ubuntu/k2-build
cd "$SRC" || exit 1
make O="$BUILD" LLVM=1 -j8 bzImage > "$BUILD/build.log" 2>&1; r1=$?
make O="$BUILD" LLVM=1 -j8 modules > "$BUILD/modules.log" 2>&1; r2=$?
echo "BZ=$r1 MOD=$r2" > /home/ubuntu/w18/k2mod-done
grep -m1 "Kernel: arch" "$BUILD/build.log" >> /home/ubuntu/w18/k2mod-done
