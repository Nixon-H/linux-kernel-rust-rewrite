#!/bin/bash
set -e
K=/home/ubuntu/kernel2
OUT=/home/ubuntu/w18/0155-rtc-lib-inline-fix.patch
bash /home/ubuntu/w18/mkpatch_list.sh "$OUT" drivers/rtc/lib
rm -rf /tmp/hb3; mkdir -p /tmp/hb3/a/rust/bindings /tmp/hb3/b/rust/bindings
sed -e '/#include <linux\/rtc.h>/d' -e '/#include <linux\/pps_kernel.h>/d' "$K/rust/bindings/bindings_helper.h" > /tmp/hb3/a/rust/bindings/bindings_helper.h
cp "$K/rust/bindings/bindings_helper.h" /tmp/hb3/b/rust/bindings/bindings_helper.h
(cd /tmp/hb3 && diff -u a/rust/bindings/bindings_helper.h b/rust/bindings/bindings_helper.h) >> "$OUT" || true
grep -c '^+++ b/' "$OUT"
