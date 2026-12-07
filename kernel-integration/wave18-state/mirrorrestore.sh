#!/bin/bash
cd /home/ubuntu/zcode-parallel/kernel-rust || exit 1
n=0
while read -r f; do
  rel=${f#./}
  dst=/home/ubuntu/kernel2/${rel%.c.rs}_rust.rs
  mkdir -p "$(dirname "$dst")"
  cp "$f" "$dst"; n=$((n+1))
done < <(find . -name '*.c.rs')
echo "mirrored $n"
python3 -I /home/ubuntu/w18/restore_all.py
