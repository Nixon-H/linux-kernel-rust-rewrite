#!/bin/bash
cd /home/ubuntu
curl -sSL -o linux-7.3.7.tar.xz https://cdn.kernel.org/pub/linux/kernel/v7.x/linux-7.3.7.tar.xz
echo "dl=$? size=$(stat -c %s linux-7.3.7.tar.xz 2>/dev/null)" > /home/ubuntu/w18/dl-done
tar xf linux-7.3.7.tar.xz
echo "extract=$?" >> /home/ubuntu/w18/dl-done
