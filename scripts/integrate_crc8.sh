#!/bin/sh
# Backward-compatible entry point; integration is now generic over kernel-integration/rust/kernel.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
exec "$ROOT/scripts/integrate_kernel_rust.sh" "$@"
