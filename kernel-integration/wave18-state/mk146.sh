#!/bin/bash
grep '^swapped ' /home/ubuntu/w18/swap_I.log | awk '{print $2}' | sed 's/\.c$//' > /tmp/swapI_c.txt
wc -l /tmp/swapI_c.txt
bash /home/ubuntu/w18/mkpatch_list.sh /home/ubuntu/w18/0146-wave18-gateI-rust.patch $(cat /tmp/swapI_c.txt)
grep -c '+++ b/.*_rust.rs' /home/ubuntu/w18/0146-wave18-gateI-rust.patch
