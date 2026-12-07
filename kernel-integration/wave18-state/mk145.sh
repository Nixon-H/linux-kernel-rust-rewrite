#!/bin/bash
sed 's/_rust\.rs$//' /tmp/ph_all.txt > /tmp/ph_c.txt
bash /home/ubuntu/w18/mkpatch_list.sh /home/ubuntu/w18/0145-wave18-gateH-rust.patch $(cat /tmp/ph_c.txt)
