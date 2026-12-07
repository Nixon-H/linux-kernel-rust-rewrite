#!/bin/bash
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
awk -F'\t' '$1=="PASS"{print $2}' /home/ubuntu/w18-evidence14/gK.tsv > /tmp/pass_K.txt
wc -l /tmp/pass_K.txt
python3 -I /home/ubuntu/w18/strip_k2.py
while read -r rs; do python3 -I /home/ubuntu/w18/swp_list.py "$rs"; done < /tmp/pass_K.txt > /home/ubuntu/w18/swap_K.log 2>&1
grep -c '^swapped' /home/ubuntu/w18/swap_K.log
cd /home/ubuntu/kernel2 || exit 1
make O=/home/ubuntu/k2-build LLVM=1 -j8 bzImage > /home/ubuntu/w18/bldK.log 2>&1; r1=$?
make O=/home/ubuntu/k2-build LLVM=1 -j8 modules > /home/ubuntu/w18/modK.log 2>&1; r2=$?
echo "bz=$r1 mod=$r2" > /home/ubuntu/w18/integK-done
