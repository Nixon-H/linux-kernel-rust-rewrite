#!/bin/bash
cd /home/ubuntu/kernel2 || exit 1
tail -n +4001 /home/ubuntu/w18/pool8k.txt | head -4000 > /home/ubuntu/w18/wave4k2.txt
tar czf /home/ubuntu/w18/wave4k2.tgz -T /home/ubuntu/w18/wave4k2.txt
echo DONE > /home/ubuntu/w18/mk4k2-done
