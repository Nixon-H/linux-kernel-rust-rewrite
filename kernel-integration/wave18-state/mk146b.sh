#!/bin/bash
grep '^swapped ' /home/ubuntu/w18/swap_I.log | awk '{print $2}' | sed 's/\.c$//' | grep -vE '^(crypto/lzo|crypto/lzo-rle|drivers/acpi/acpica/pswalk|drivers/rtc/test_rtc_lib|drivers/of/of_kunit_helpers|drivers/gpu/drm/tests/drm_fixp_test)$' > /tmp/okI.txt
wc -l /tmp/okI.txt
bash /home/ubuntu/w18/mkpatch_list.sh /home/ubuntu/w18/0146-wave18-gateI-rust.patch $(cat /tmp/okI.txt)
grep -c '+++ b/.*_rust.rs' /home/ubuntu/w18/0146-wave18-gateI-rust.patch
