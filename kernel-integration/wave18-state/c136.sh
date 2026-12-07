#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0136-drm-buddy-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0136 $R/kernel-integration/linux-7.3.7/series || echo "0136-drm-buddy-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0136-drm-buddy-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 8: migrate drivers/gpu/drm/drm_buddy.c to Rust

Verified: bzImage #22, all modules link, boots to initramfs completion, no panic.
The first draft declared three header inlines as externs; this version ports them
literally: offset = header & GENMASK(63,12), order = header & GENMASK(5,0),
size = chunk_size << order."
git log --oneline -1
