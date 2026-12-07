#!/bin/bash
grep '^swapped ' /home/ubuntu/w18/swap_N.log | awk '{print $2}' | sed 's/\.c$//' > /tmp/swN.txt
: > /tmp/swN_built.txt
while read -r p; do [ -f "/home/ubuntu/k2-build/$p.o" ] && echo "$p" >> /tmp/swN_built.txt; done < /tmp/swN.txt
echo "swapped=$(wc -l < /tmp/swN.txt) built=$(wc -l < /tmp/swN_built.txt)"
