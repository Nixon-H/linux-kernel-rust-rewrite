#!/bin/bash
grep '^swapped ' /home/ubuntu/w18/swap_K.log | awk '{print $2}' | sed 's/\.c$//' > /tmp/okK.txt
wc -l /tmp/okK.txt
bash /home/ubuntu/w18/mkpatch_list.sh /home/ubuntu/w18/0148-wave18-gateK-rust.patch $(cat /tmp/okK.txt)
grep -c '+++ b/.*_rust.rs' /home/ubuntu/w18/0148-wave18-gateK-rust.patch
