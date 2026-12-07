#!/bin/bash
cd /home/ubuntu/kernel2 || exit 1
while read -r p; do
  stem=$(basename "$p")
  mk=$(dirname "$p")/Makefile
  python3 -I /home/ubuntu/w18/swp_list.py "${p}_rust.rs"
done < /tmp/grp2.txt
