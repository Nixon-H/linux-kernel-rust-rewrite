#!/bin/bash
cp /tmp/p2b.txt /tmp/okP2.txt
bash /home/ubuntu/w18/mkpatch_list.sh /home/ubuntu/w18/0151-wave18-gateP2-rust.patch $(cat /tmp/okP2.txt)
grep -c '+++ b/.*_rust.rs' /home/ubuntu/w18/0151-wave18-gateP2-rust.patch
