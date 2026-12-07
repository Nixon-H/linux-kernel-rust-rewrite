#!/bin/bash
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
SRC=/home/ubuntu/linux-7.3.7
BUILD=/home/ubuntu/zcode-pristine-build
cd "$SRC" || exit 1
[ -f "$BUILD/.config" ] || cp /home/ubuntu/zcode-wave-build/.config "$BUILD/.config"
make O="$BUILD" LLVM=1 olddefconfig > "$BUILD/olddef2.log" 2>&1
make O="$BUILD" LLVM=1 -j8 bzImage > "$BUILD/broad.log" 2>&1
echo "RC=$?" > /home/ubuntu/w18/broad-done
grep -m1 "Kernel: arch" "$BUILD/broad.log" >> /home/ubuntu/w18/broad-done
