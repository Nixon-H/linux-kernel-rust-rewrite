#!/bin/bash
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
awk -F'\t' '$1=="PASS"{print $2}' /home/ubuntu/w18-evidence12/gI.tsv > /tmp/pass_I.txt
wc -l /tmp/pass_I.txt
python3 -I /home/ubuntu/w18/strip_k2.py
while read -r rs; do python3 -I /home/ubuntu/w18/swp_list.py "$rs"; done < /tmp/pass_I.txt > /home/ubuntu/w18/swap_I.log 2>&1
grep -c '^swapped' /home/ubuntu/w18/swap_I.log
cd /home/ubuntu/kernel2 || exit 1
make O=/home/ubuntu/k2-build LLVM=1 -j8 bzImage > /home/ubuntu/w18/bldI2.log 2>&1; r1=$?
make O=/home/ubuntu/k2-build LLVM=1 -j8 modules > /home/ubuntu/w18/modI2.log 2>&1; r2=$?
echo "bz=$r1 mod=$r2" > /home/ubuntu/w18/integI2-done
