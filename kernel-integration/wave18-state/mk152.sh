#!/bin/bash
cp /tmp/qb.txt /tmp/okQ.txt
bash /home/ubuntu/w18/mkpatch_list.sh /home/ubuntu/w18/0152-wave18-gateQ-rust.patch $(cat /tmp/okQ.txt)
grep -c '+++ b/.*_rust.rs' /home/ubuntu/w18/0152-wave18-gateQ-rust.patch
