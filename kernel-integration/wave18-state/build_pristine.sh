#!/bin/bash
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
SRC=/home/ubuntu/linux-7.3.7
BUILD=/home/ubuntu/zcode-pristine-build
mkdir -p "$BUILD"
cd "$SRC" || exit 1
if [ ! -f "$BUILD/.config" ]; then cp /home/ubuntu/zcode-batch14-build/.config "$BUILD/.config"; fi
make O="$BUILD" LLVM=1 olddefconfig > "$BUILD/olddef.log" 2>&1
make O="$BUILD" LLVM=1 -j8 bzImage > "$BUILD/build.log" 2>&1
echo "RC=$?" > /home/ubuntu/w18/pristine-done
grep -m1 "Kernel: arch" "$BUILD/build.log" >> /home/ubuntu/w18/pristine-done
