#!/bin/bash
set -e
K=/home/ubuntu/kernel2
T=/tmp/patchbase; rm -rf $T; mkdir -p $T/crypto/asymmetric_keys
sed 's/signature_rust\.o/signature.o/' $K/crypto/asymmetric_keys/Makefile > $T/crypto/asymmetric_keys/Makefile
mkdir -p /tmp/patchnew/crypto/asymmetric_keys
cp $K/crypto/asymmetric_keys/Makefile /tmp/patchnew/crypto/asymmetric_keys/Makefile
cp $K/crypto/asymmetric_keys/signature_rust.rs /tmp/patchnew/crypto/asymmetric_keys/signature_rust.rs
cd /tmp
(diff -u patchbase/crypto/asymmetric_keys/Makefile patchnew/crypto/asymmetric_keys/Makefile | sed -e 's|patchbase/|a/|' -e 's|patchnew/|b/|') > /home/ubuntu/w18/0129-signature-rust.patch || true
(diff -u /dev/null patchnew/crypto/asymmetric_keys/signature_rust.rs | sed -e '1s|.*|--- /dev/null|' -e '2s|.*|+++ b/crypto/asymmetric_keys/signature_rust.rs|') >> /home/ubuntu/w18/0129-signature-rust.patch || true
echo DONE > /home/ubuntu/w18/patch-done
