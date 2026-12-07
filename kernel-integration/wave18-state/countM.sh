#!/bin/bash
grep '^swapped ' /home/ubuntu/w18/swap_M.log | awk '{print $2}' | sed 's/\.c$//' > /tmp/swM.txt
: > /tmp/swM_built.txt
while read -r p; do [ -f "/home/ubuntu/k2-build/$p.o" ] && echo "$p" >> /tmp/swM_built.txt; done < /tmp/swM.txt
echo "swapped=$(wc -l < /tmp/swM.txt) built=$(wc -l < /tmp/swM_built.txt)"
