#!/usr/bin/env python3
"""Apply the CRC8 Option-B Rust integration experiment onto a Linux 7.3.7 source tree."""

from __future__ import annotations

import shutil
import sys
from pathlib import Path

KCONFIG_BLOCK = """
config SAMPLE_RUST_CRC8
\ttristate "CRC8 differential experiment"
\tselect CRC8
\thelp
\t  Safe Rust CRC8 implementation compared against the exported C implementation
\t  during module initialisation.

"""

MAKEFILE_LINE = "obj-$(CONFIG_SAMPLE_RUST_CRC8)\t\t+= rust_crc8.o\n"


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: apply_integration.py <linux-source-tree>")
    tree = Path(sys.argv[1]).resolve()
    samples = tree / "samples" / "rust"
    if not (samples / "Kconfig").exists():
        raise SystemExit(f"not a Linux source tree: {tree}")

    source = Path(__file__).with_name("rust_crc8.rs")
    shutil.copyfile(source, samples / "rust_crc8.rs")

    kconfig = samples / "Kconfig"
    text = kconfig.read_text()
    if "SAMPLE_RUST_CRC8" not in text:
        marker = "config SAMPLE_RUST_MINIMAL"
        if marker not in text:
            raise SystemExit("unexpected samples/rust/Kconfig layout")
        kconfig.write_text(text.replace(marker, KCONFIG_BLOCK.lstrip("\n") + marker, 1))

    makefile = samples / "Makefile"
    text = makefile.read_text()
    if "SAMPLE_RUST_CRC8" not in text:
        makefile.write_text(text + MAKEFILE_LINE)

    print(f"applied rust_crc8 integration to {samples}")


if __name__ == "__main__":
    main()
