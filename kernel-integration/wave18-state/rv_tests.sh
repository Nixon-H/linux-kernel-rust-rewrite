#!/bin/bash
for f in drivers/rtc/test_rtc_lib drivers/of/of_kunit_helpers drivers/gpu/drm/tests/drm_fixp_test; do
  bash /home/ubuntu/w18/rv_sw.sh "$(dirname $f)/Makefile" "$(basename $f)"
done
