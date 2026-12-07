#!/bin/bash
# Independent harvest loop: drafts and repair applications, never blocked by a build.
set -u
while true; do
  bash /home/ubuntu/w18/harvest.sh
  bash /home/ubuntu/w18/repair_harvest.sh
  sleep 20
done
