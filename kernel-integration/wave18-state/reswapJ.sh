#!/bin/bash
set -u
python3 -I /home/ubuntu/w18/clean_refs2.sh 2>/dev/null || bash /home/ubuntu/w18/clean_refs2.sh
bash /home/ubuntu/w18/ft_fix2.sh
awk -F'\t' '$1=="PASS"{print $2}' /home/ubuntu/w18-evidence13/gJ.tsv | grep -vE '/acpica/|/nouveau/|processor_pdc|/lzo' > /tmp/passJ_safe.txt
wc -l /tmp/passJ_safe.txt
while read -r rs; do python3 -I /home/ubuntu/w18/swp_list.py "$rs"; done < /tmp/passJ_safe.txt > /home/ubuntu/w18/swapJ2.log 2>&1
grep -c '^swapped' /home/ubuntu/w18/swapJ2.log
