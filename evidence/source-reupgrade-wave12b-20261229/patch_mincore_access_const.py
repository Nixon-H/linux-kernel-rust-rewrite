#!/usr/bin/env python3
"""Validation-only patching of mincore's runtime-constant USER_PTR_MAX.

The kernel patches the movabs immediate in the outlined static __access_ok
helper during boot through runtime_ptr_USER_PTR_MAX metadata.  Host harness
object copies have no runtime-const patcher, so this script performs the same
immediate replacement byte-identically in oracle and Rust copies.  Original
objects are never modified.  The replacement preserves all relocation records
because bytes are patched in place.
"""
import sys
from pathlib import Path

OLD = bytes.fromhex("efcdab8967452301")  # little-endian 0x0123456789abcdef


def patch(path: Path, user_ptr_max: int) -> int:
    data = bytearray(path.read_bytes())
    positions = []
    start = 0
    while True:
        pos = data.find(OLD, start)
        if pos < 0:
            break
        positions.append(pos)
        start = pos + 1
    if len(positions) != 1:
        raise RuntimeError(f"{path}: expected one USER_PTR_MAX placeholder, found {len(positions)}")
    pos = positions[0]
    data[pos:pos + 8] = user_ptr_max.to_bytes(8, "little")
    path.write_bytes(data)
    return pos


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: patch_mincore_access_const.py USER_PTR_MAX_HEX OBJECT...", file=sys.stderr)
        return 2
    limit = int(sys.argv[1], 16)
    for arg in sys.argv[2:]:
        pos = patch(Path(arg), limit)
        print(f"{arg}: patched USER_PTR_MAX immediate at file offset {pos:#x}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
