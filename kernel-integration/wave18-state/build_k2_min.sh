#!/bin/bash
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
SRC=/home/ubuntu/kernel2
BUILD=/home/ubuntu/k2min-build
mkdir -p "$BUILD"
[ -f "$BUILD/.config" ] || cp /home/ubuntu/zcode-batch14-build/.config "$BUILD/.config"
cd "$SRC" || exit 1
make O="$BUILD" LLVM=1 olddefconfig > "$BUILD/olddef.log" 2>&1
make O="$BUILD" LLVM=1 -j8 bzImage > "$BUILD/build.log" 2>&1
echo "RC=$?" > /home/ubuntu/w18/k2min-done
grep -m1 "Kernel: arch" "$BUILD/build.log" >> /home/ubuntu/w18/k2min-done
