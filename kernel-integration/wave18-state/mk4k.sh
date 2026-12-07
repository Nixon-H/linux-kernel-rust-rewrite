#!/bin/bash
cd /home/ubuntu/kernel2 || exit 1
find . -name '*.c' -size -8001c -print | sed 's|^\./||' | grep -vE '^(tools|scripts|arch)/' | sort > /home/ubuntu/w18/all8k.txt
find . -name '*_rust.rs' | sed 's|^\./||; s|_rust\.rs$||' | sort > /home/ubuntu/w18/have2.txt
comm -23 /home/ubuntu/w18/all8k.txt /home/ubuntu/w18/have2.txt > /home/ubuntu/w18/pool8k.txt
head -4000 /home/ubuntu/w18/pool8k.txt > /home/ubuntu/w18/wave4k.txt
tar czf /home/ubuntu/w18/wave4k.tgz -T /home/ubuntu/w18/wave4k.txt
echo DONE > /home/ubuntu/w18/mk4k-done
