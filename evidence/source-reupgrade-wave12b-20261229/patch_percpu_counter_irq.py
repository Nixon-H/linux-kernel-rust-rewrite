#!/usr/bin/env python3
"""Validation-only patching of privileged cli/sti instructions.

The harness runs oracle and Rust object machine code in userspace.  Linux
userspace cannot execute privileged cli/sti.  This script NOPs exactly those
decoded instruction bytes in copied objects; originals are never modified.
It fails unless the expected cli/sti counts are patched, preventing silent
misclassification of the memory/interrupt composition.
"""
import re
import subprocess
import sys
from pathlib import Path


def patch_object(path: Path) -> tuple[int, int]:
    objdump = subprocess.check_output(["objdump", "-d", str(path)], text=True)
    patches: list[tuple[int, int]] = []
    in_text = False
    for line in objdump.splitlines():
        if line.startswith("Disassembly of section "):
            in_text = line.strip() == "Disassembly of section .text:"
            continue
        if not in_text:
            continue
        match = re.match(r"^\s*([0-9a-f]+):\s+((?:[0-9a-f]{2} )+)\s*(cli|sti)\s*$", line)
        if match:
            addr = int(match.group(1), 16)
            byte = int(match.group(2).split()[0], 16)
            expected = 0xFA if match.group(3) == "cli" else 0xFB
            if byte != expected:
                raise RuntimeError(f"{path}: decoded byte mismatch at {addr:#x}")
            patches.append((addr, byte))

    cli_count = sum(1 for _, byte in patches if byte == 0xFA)
    sti_count = sum(1 for _, byte in patches if byte == 0xFB)
    if cli_count != 1 or sti_count != 2:
        raise RuntimeError(
            f"{path}: expected 1 cli and 2 sti in .text, got {cli_count}/{sti_count}"
        )

    readelf = subprocess.check_output(["readelf", "-SW", str(path)], text=True)
    text_offset = None
    for line in readelf.splitlines():
        match = re.match(
            r"^\s*\[\s*\d+\]\s+\.text\s+PROGBITS\s+[0-9a-f]+\s+([0-9a-f]+)\s+",
            line,
        )
        if match:
            text_offset = int(match.group(1), 16)
            break
    if text_offset is None:
        raise RuntimeError(f"{path}: unable to locate .text file offset")

    # Patch in place at the section's file offset.  Unlike objcopy
    # --update-section, this preserves every relocation record in the object.
    with path.open("r+b") as stream:
        for addr, byte in patches:
            stream.seek(text_offset + addr)
            actual = stream.read(1)
            if len(actual) != 1 or actual[0] != byte:
                raise RuntimeError(f"{path}: byte mismatch while patching {addr:#x}")
            stream.seek(text_offset + addr)
            stream.write(b"\x90")
    return cli_count, sti_count


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: patch_percpu_counter_irq.py OBJECT...", file=sys.stderr)
        return 2
    for arg in sys.argv[1:]:
        cli_count, sti_count = patch_object(Path(arg))
        print(f"{arg}: patched cli={cli_count} sti={sti_count}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
