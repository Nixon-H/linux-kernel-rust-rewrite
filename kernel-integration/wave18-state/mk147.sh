#!/bin/bash
sed 's/_rust\.rs$//' /tmp/new_survivors.txt > /tmp/new30_c.txt
bash /home/ubuntu/w18/mkpatch_list.sh /home/ubuntu/w18/0147-wave18-gateJ-rust.patch $(cat /tmp/new30_c.txt)
grep -c '+++ b/.*_rust.rs' /home/ubuntu/w18/0147-wave18-gateJ-rust.patch
