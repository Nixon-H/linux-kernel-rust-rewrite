#!/bin/bash
cd /home/ubuntu/kernel2 || exit 1
tail -n +2001 /home/ubuntu/w18/pool_now.txt | head -1000 > /home/ubuntu/w18/wave1k.txt
tar czf /home/ubuntu/w18/wave1k.tgz -T /home/ubuntu/w18/wave1k.txt
echo DONE > /home/ubuntu/w18/mk1k-done
