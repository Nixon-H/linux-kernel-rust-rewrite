#!/usr/bin/env python3
"""Harness-only patch: neutralize the conditional jump to the BUG_ON ud2 in
irq_work_run_list so the extraction/iteration machine can execute in
userspace (where IF is always set).  Applied byte-identically in logic to
BOTH the oracle copy and the Rust object copy, preserving the differential
property; the trap itself is validated by exact-disassembly comparison and
the in-kernel boot/soak evidence.  Neither patched object participates in
the kernel build.

The patch scans the object's .text for the pushf/pop/bt/jb prologue byte
pattern (9c 59 0f ba e1 09 72 xx) and replaces the two bytes of the
conditional jump (72 xx) with two NOPs (90 90).  Exactly one match must
exist; the script fails otherwise.
"""
import sys
import subprocess

def patch(objpath):
    data = bytearray(open(objpath, 'rb').read())
    # locate .text section file offset and size
    out = subprocess.run(['readelf', '-SW', objpath], capture_output=True, text=True).stdout
    text_off = text_size = None
    for line in out.splitlines():
        # [ 2] .text  PROGBITS  0000000000000000 000040 000300 ...
        parts = line.split()
        if len(parts) >= 7 and parts[2] == '.text' and parts[3] == 'PROGBITS':
            text_off = int(parts[5], 16)
            text_size = int(parts[6], 16)
            break
    if text_off is None:
        # readelf wide format can split across lines; fall back to non-wide
        out = subprocess.run(['readelf', '-S', objpath], capture_output=True, text=True).stdout
        lines = out.splitlines()
        for idx, line in enumerate(lines):
            if '] .text ' in line and 'PROGBITS' in line:
                parts = line.split()
                hexes = [p for p in parts if all(c in '0123456789abcdef' for c in p.lower()) and len(p) >= 4]
                # addr, offset, size are the trailing hex fields
                if len(hexes) >= 3:
                    text_off = int(hexes[-2], 16)
                    text_size = int(hexes[-1], 16)
                    break
    if text_off is None:
        print(f'patch: no .text found in {objpath}', file=sys.stderr)
        return 1

    pattern = bytes([0x9c, 0x59, 0x0f, 0xba, 0xe1, 0x09, 0x72])
    text = bytes(data[text_off:text_off + text_size])
    matches = []
    start = 0
    while True:
        pos = text.find(pattern, start)
        if pos < 0:
            break
        matches.append(pos)
        start = pos + 1
    if len(matches) != 1:
        print(f'patch: expected exactly 1 trap-prologue match in {objpath}, found {len(matches)}', file=sys.stderr)
        return 1
    pos = matches[0]
    jb_off = text_off + pos + 6   # the 0x72 byte itself
    disp_off = jb_off + 1
    assert data[jb_off] == 0x72
    data[jb_off] = 0x90
    data[disp_off] = 0x90
    open(objpath, 'wb').write(bytes(data))
    print(f'patched {objpath}: jb at .text+0x{pos+6:x} (file off 0x{jb_off:x}) -> nop nop')
    return 0

if __name__ == '__main__':
    rc = 0
    for path in sys.argv[1:]:
        rc |= patch(path)
    sys.exit(rc)
