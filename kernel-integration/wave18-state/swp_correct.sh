#!/bin/bash
python3 -I /home/ubuntu/w18/rv_rsi.py
sed 's/$/_rust.rs/' /tmp/grp1.txt > /tmp/grp1rs.txt
python3 -I /home/ubuntu/w18/swp_list.py $(cat /tmp/grp1rs.txt)
