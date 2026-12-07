#!/bin/bash
cd /home/ubuntu/kernel2 || exit 1
find . -name '*.c' -size -3001c -print | sed 's|^\./||' | grep -vE '^(tools|scripts|arch)/' | sort > /home/ubuntu/w18/all_small.txt
find . -name '*_rust.rs' | sed 's|^\./||; s|_rust\.rs$||' | sort > /home/ubuntu/w18/have_rust.txt
comm -23 /home/ubuntu/w18/all_small.txt /home/ubuntu/w18/have_rust.txt > /home/ubuntu/w18/pool_now.txt
head -2000 /home/ubuntu/w18/pool_now.txt > /home/ubuntu/w18/wave2k.txt
tar czf /home/ubuntu/w18/wave2k.tgz -T /home/ubuntu/w18/wave2k.txt
echo DONE > /home/ubuntu/w18/mk2k-done
