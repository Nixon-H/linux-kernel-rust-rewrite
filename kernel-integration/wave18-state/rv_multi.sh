#!/bin/bash
while read -r f; do bash /home/ubuntu/w18/rv_sw.sh "$(dirname $f)/Makefile" "$(basename $f)"; done <<'LIST'
drivers/acpi/acpica/utlock
drivers/clk/at91/clk-system
drivers/gpu/drm/nouveau/nvkm/falcon/qmgr
drivers/gpu/drm/nouveau/nvif/fifo
crypto/krb5/krb5_kdf
LIST
