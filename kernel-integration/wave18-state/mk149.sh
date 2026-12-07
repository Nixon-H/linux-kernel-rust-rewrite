#!/bin/bash
cat /tmp/swM_built.txt > /tmp/okM.txt
cat /tmp/okM.txt
bash /home/ubuntu/w18/mkpatch_list.sh /home/ubuntu/w18/0149-wave18-gateM-rust.patch $(cat /tmp/okM.txt)
grep -c '+++ b/.*_rust.rs' /home/ubuntu/w18/0149-wave18-gateM-rust.patch
