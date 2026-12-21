#!/usr/bin/env python3
"""Probe whether additional bindgen header inputs expose requested symbols.

This tool is intended to run inside the Devin cloud build environment against a
reconstructed kernel tree.  It temporarily edits ``rust/bindings_helper.h``,
regenerates bindings, records the result, and always restores the source tree
and prior generated file before exiting.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

SYMBOL_RE = {
    "functions": lambda s: re.compile(rf"^\s*pub fn {re.escape(s)}\s*\(", re.M),
    "types": lambda s: re.compile(rf"^pub (?:struct|union|enum) {re.escape(s)}\b|^pub type {re.escape(s)}\s*=", re.M),
    "constants": lambda s: re.compile(rf"^pub const {re.escape(s)}\s*:", re.M),
    "statics": lambda s: re.compile(rf"^\s*pub static(?: mut)? {re.escape(s)}\s*:", re.M),
}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tree", type=Path)
    parser.add_argument("build", type=Path)
    parser.add_argument("--include", action="append", required=True)
    parser.add_argument("--symbol", action="append", default=[])
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--timeout", type=int, default=240)
    args = parser.parse_args()

    tree = args.tree.resolve()
    build = args.build.resolve()
    header = tree / "rust/bindings/bindings_helper.h"
    generated = build / "rust/bindings/bindings_generated.rs"
    if not header.is_file():
        raise SystemExit(f"missing {header}")
    args.output.mkdir(parents=True, exist_ok=True)

    original_header = header.read_bytes()
    original_generated = generated.read_bytes() if generated.is_file() else None
    addition = "".join(f"#include <{item}>\n" for item in args.include)
    started = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    rc = None
    log = b""
    try:
        with header.open("ab") as handle:
            handle.write(addition.encode())
        if generated.exists():
            generated.unlink()
        env = os.environ.copy()
        env.pop("RUST_LOG", None)
        proc = subprocess.run(
            ["make", f"O={build}", "LLVM=1", "rust/"],
            cwd=tree,
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=args.timeout,
            check=False,
        )
        rc = proc.returncode
        log = proc.stdout
        probed = generated.read_bytes() if generated.is_file() else b""
        if probed:
            (args.output / "bindings_generated.rs").write_bytes(probed)
        text = probed.decode("utf-8", errors="replace")
        symbols = {}
        for symbol in args.symbol:
            symbols[symbol] = [kind for kind, make_re in SYMBOL_RE.items() if make_re(symbol).search(text)]
        result = {
            "format": 1,
            "started_utc": started,
            "tree": str(tree),
            "build": str(build),
            "includes": args.include,
            "make_rc": rc,
            "generated_sha256": sha256_bytes(probed) if probed else None,
            "original_generated_sha256": sha256_bytes(original_generated) if original_generated else None,
            "symbols": symbols,
            "log_sha256": sha256_bytes(log),
        }
    except subprocess.TimeoutExpired as exc:
        rc = 124
        log = (exc.stdout or b"") + f"\nTIMEOUT after {args.timeout}s\n".encode()
        result = {
            "format": 1,
            "started_utc": started,
            "tree": str(tree),
            "build": str(build),
            "includes": args.include,
            "make_rc": rc,
            "symbols": {symbol: [] for symbol in args.symbol},
            "log_sha256": sha256_bytes(log),
        }
    finally:
        header.write_bytes(original_header)
        if original_generated is not None:
            generated.write_bytes(original_generated)
        elif generated.exists():
            generated.unlink()

    (args.output / "probe.log").write_bytes(log)
    (args.output / "probe.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0 if rc == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
