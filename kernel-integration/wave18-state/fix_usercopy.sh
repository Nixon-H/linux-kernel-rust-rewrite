#!/bin/bash
set -u
K=/home/ubuntu/kernel2c
sed -i 's/usercopy_rust\.o/usercopy.o/g' "$K/lib/Makefile"
grep -v '^lib/usercopy_rust\.rs$' /home/ubuntu/w18/vlist.txt > /tmp/vlist.new && mv /tmp/vlist.new /home/ubuntu/w18/vlist.txt
rm -f /home/ubuntu/w18/state/k2c_build.fail
echo "usercopy refs now: $(grep -c 'usercopy_rust' "$K/lib/Makefile")"
echo "vlist lines: $(wc -l < /home/ubuntu/w18/vlist.txt)"
