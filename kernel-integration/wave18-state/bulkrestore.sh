#!/bin/bash
cd /home/ubuntu/zcode-lockdep-src || exit 1
find . -name '*_rust.rs' | while read -r f; do
  dst=/home/ubuntu/kernel2/$f
  mkdir -p "$(dirname "$dst")"
  cp "$f" "$dst"
done
echo "copied $(find . -name '*_rust.rs' | wc -l)"
python3 -I /home/ubuntu/w18/restore_all.py
