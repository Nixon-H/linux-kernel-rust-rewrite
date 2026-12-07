#!/bin/bash
PD=/home/ubuntu/zcode-parallel/kernel-integration/linux-7.3.7
: > /tmp/verified_rs.txt
for p in $PD/*.patch; do awk '/^\+\+\+ b\/.*_rust\.rs$/{print substr($2,3)}' "$p" >> /tmp/verified_rs.txt; done
sort -u /tmp/verified_rs.txt -o /tmp/verified_rs.txt
wc -l /tmp/verified_rs.txt
