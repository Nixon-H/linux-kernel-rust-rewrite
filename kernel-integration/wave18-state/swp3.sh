#!/bin/bash
cd /home/ubuntu/kernel2 || exit 1
while read -r p; do python3 -I /home/ubuntu/w18/swp_list.py "${p}_rust.rs"; done < /tmp/grp3.txt
