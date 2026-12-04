#!/usr/bin/env python3
"""Idempotently integrate repository-owned Rust leaf modules into a Linux source tree."""

from __future__ import annotations

import argparse
import re
from pathlib import Path


def kconfig_block(config: str, module: str) -> str:
    return f'''config {config}
\tbool "KUnit tests for Rust {module} implementation" if !KUNIT_ALL_TESTS
\tdefault KUNIT_ALL_TESTS
\thelp
\t  This option enables KUnit tests for the safe Rust {module} implementation.

\t  If unsure, say N.

'''


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("kernel_tree", type=Path)
    parser.add_argument("integration_tree", type=Path)
    args = parser.parse_args()
    root = args.kernel_tree.resolve()
    integration = args.integration_tree.resolve()

    sources = sorted(integration.glob("*.rs"))
    if not sources:
        raise RuntimeError(f"no Rust integration sources in {integration}")
    modules = [path.stem for path in sources]

    lib = root / "rust" / "kernel" / "lib.rs"
    text = lib.read_text()
    missing = [module for module in modules if f"pub mod {module};" not in text]
    if missing:
        anchor = "pub mod cpumask;\n"
        if anchor not in text:
            raise RuntimeError(f"module insertion anchor not found in {lib}")
        insertion = "".join(f"pub mod {module};\n" for module in missing)
        lib.write_text(text.replace(anchor, anchor + insertion, 1))

    kconfig = root / "rust" / "kernel" / "Kconfig.test"
    text = kconfig.read_text()
    additions = []
    for path in sources:
        source = path.read_text()
        for config in sorted(set(re.findall(r"CONFIG_(RUST_[A-Z0-9_]+_KUNIT_TEST)", source))):
            if f"config {config}" not in text:
                additions.append(kconfig_block(config, path.stem))
    if additions:
        anchor = "config RUST_KUNIT_SELFTEST\n"
        if anchor not in text:
            raise RuntimeError(f"Kconfig insertion anchor not found in {kconfig}")
        kconfig.write_text(text.replace(anchor, "".join(additions) + anchor, 1))

    print(f"integrated modules: {' '.join(modules)}")


if __name__ == "__main__":
    main()
