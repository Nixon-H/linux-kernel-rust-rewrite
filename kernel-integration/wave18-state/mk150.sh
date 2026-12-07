#!/bin/bash
bash /home/ubuntu/w18/mkpatch_list.sh /home/ubuntu/w18/0150-x86-pc-conf-reg-rust.patch arch/x86/lib/pc-conf-reg
grep -c '+++ b/.*_rust.rs' /home/ubuntu/w18/0150-x86-pc-conf-reg-rust.patch
