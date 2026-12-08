#!/bin/bash
# keep the VM from filling: bodies and old harvested outputs are disposable
W=/home/ubuntu/w18
find "$W/waves" -type d -name bodies -mmin +60 -prune -exec rm -rf {} + 2>/dev/null
find "$W/waves" -maxdepth 4 -type d -name '20*' -mmin +180 -exec rm -rf {} + 2>/dev/null
find "$W/waves" -name manifest.json -mmin +180 -delete 2>/dev/null
