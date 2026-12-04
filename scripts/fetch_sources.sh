#!/bin/sh
# Fetch pinned public/free upstream inputs into .cache for reproducible analysis.
set -eu

mkdir -p .cache

KERNEL_VERSION=7.3.7
KERNEL_ARCHIVE="linux-${KERNEL_VERSION}.tar.xz"
KERNEL_URL="https://cdn.kernel.org/pub/linux/kernel/v7.x/${KERNEL_ARCHIVE}"
KERNEL_SHA256=c4cbb90c12f90d59e49320b9ab0b5e7b7de0c15dd56ede5bc0c81ba16b30e59d
VULNS_COMMIT=7e33dc624cf04166e2b418caa504da7e68401a4b

if [ ! -f ".cache/${KERNEL_ARCHIVE}" ]; then
    curl -L --fail --retry 2 -o ".cache/${KERNEL_ARCHIVE}" "$KERNEL_URL"
fi
printf '%s  %s\n' "$KERNEL_SHA256" ".cache/${KERNEL_ARCHIVE}" | sha256sum -c -

if [ ! -d ".cache/linux-${KERNEL_VERSION}" ]; then
    tar -xJf ".cache/${KERNEL_ARCHIVE}" -C .cache
fi

if [ ! -d .cache/kernel-vulns/.git ]; then
    rm -rf .cache/kernel-vulns
    git clone --filter=blob:none https://git.kernel.org/pub/scm/linux/security/vulns.git .cache/kernel-vulns
fi
git -C .cache/kernel-vulns fetch --depth 1 origin "$VULNS_COMMIT"
git -C .cache/kernel-vulns checkout --detach "$VULNS_COMMIT"

echo "Pinned sources are ready under .cache/"
