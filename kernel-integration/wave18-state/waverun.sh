#!/bin/bash
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
cd /home/ubuntu/zcode-lockdep-src || exit 1
make O=/home/ubuntu/zcode-wave-build LLVM=1 -j8 bzImage > /home/ubuntu/w18/wave-build.log 2>&1
echo "RC=$?" > /home/ubuntu/w18/wave-build-done
grep -m1 "Kernel: arch/x86/boot/bzImage is ready" /home/ubuntu/w18/wave-build.log >> /home/ubuntu/w18/wave-build-done
