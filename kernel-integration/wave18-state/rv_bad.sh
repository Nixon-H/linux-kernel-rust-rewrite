#!/bin/bash
for f in crypto/lzo crypto/lzo-rle drivers/acpi/acpica/pswalk; do
  bash /home/ubuntu/w18/rv_sw.sh "$(dirname $f)/Makefile" "$(basename $f)"
done
