#!/usr/bin/env python3
"""Idempotently integrate the CRC8 Rust module into a Linux kernel source tree."""

from __future__ import annotations

import argparse
from pathlib import Path

KCONFIG_BLOCK = '''config RUST_CRC8_KUNIT_TEST
	bool "KUnit tests for Rust CRC8 implementation" if !KUNIT_ALL_TESTS
	default KUNIT_ALL_TESTS
	help
	  This option enables KUnit tests for the safe Rust CRC8 implementation.

	  If unsure, say N.

'''


def insert_once(path: Path, anchor: str, insertion: str, before: bool = False) -> bool:
    text = path.read_text()
    if insertion.strip() in text:
        return False
    if anchor not in text:
        raise RuntimeError(f"anchor not found in {path}: {anchor!r}")
    replacement = insertion + anchor if before else anchor + insertion
    path.write_text(text.replace(anchor, replacement, 1))
    return True


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("kernel_tree", type=Path)
    args = parser.parse_args()
    root = args.kernel_tree.resolve()

    lib = root / "rust" / "kernel" / "lib.rs"
    kconfig = root / "rust" / "kernel" / "Kconfig.test"
    changed = []
    if insert_once(lib, "pub mod cpumask;\n", "pub mod crc8;\n"):
        changed.append(str(lib))
    if insert_once(kconfig, "config RUST_KUNIT_SELFTEST\n", KCONFIG_BLOCK, before=True):
        changed.append(str(kconfig))
    print("integrated" if changed else "already integrated")


if __name__ == "__main__":
    main()
