#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0129-signature-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0129 $R/kernel-integration/linux-7.3.7/series || echo "0129-signature-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R
git add kernel-integration/linux-7.3.7/0129-signature-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 1: migrate crypto/asymmetric_keys/signature.c to Rust

Verified: compiles in the broad build (bzImage #13) and the kernel boots to
initramfs completion with no panic. Export set matches C exactly
(public_key_signature_free, query_asymmetric_key, verify_signature).
Two other candidates from the same gate (crypto/lzo, crypto/lzo-rle) were
rejected: the kernel panics with SIGSEGV in init when either is built in."
git log --oneline -1
