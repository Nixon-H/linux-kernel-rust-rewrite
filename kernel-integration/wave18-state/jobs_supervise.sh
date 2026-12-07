#!/bin/bash
set -u
W=/home/ubuntu/w18; S=$W/state
mkdir -p "$S"
while true; do
  if [ ! -f "$S/cleanbuild.wanted" ] && [ ! -f "$S/k2c_build.done" ] && [ ! -f "$S/k2c_build.fail" ]; then bash "$W/k2c_job.sh" >> "$W/k2c_job.out" 2>&1; fi
  if [ -f "$S/k2c_build.done" ] && [ ! -f "$S/k2c_boot.done" ]; then bash "$W/k2c_boot.sh" >> "$W/k2c_boot.out" 2>&1; fi
  sleep 20
done
