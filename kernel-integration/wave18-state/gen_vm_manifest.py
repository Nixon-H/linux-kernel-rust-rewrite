#!/usr/bin/env python3
"""Generate manifest on the VM.

Usage: gen_vm_manifest.py <listfile> <out.json> <model> <srctree>
Paths in listfile are relative to srctree.
"""
import json
import re
import sys
from pathlib import Path

listfile, out, model = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
src = Path(sys.argv[4])

TEMPLATE = """You are a meticulous Linux 7.3.7 kernel Rust migration engineer.

TASK: port this C file to 1:1 pure Rust. Output a complete, compilable translation.

HARD RULES
- Pure Rust. No C fallback, no delegation to the original C implementation.
- Preserve behaviour, exported symbol names, export type (GPL vs non-GPL), struct layout,
  locking, and every error/short-circuit path.
- Use kernel::bindings::* for kernel types. If a symbol is not in bindings, check
  kernel::bindings::rust_helper_* variants, otherwise declare it locally with the exact
  C prototype. Never invent names.
- Exported C functions: `#[no_mangle] pub unsafe extern "C" fn name(...)`; wrap unsafe ops
  in explicit `unsafe {}`.
- Export macros: kernel::export_c_symbol!(sym) / kernel::export_c_symbol_gpl!(sym).
- `#[cfg(CONFIG_X)]` for `#ifdef CONFIG_X`.
- Static initcall: `#[used] #[link_section = ".initcall6.init"] static X: unsafe extern "C" fn() -> c_int = f;`
- C strings: `c"text".as_ptr()`; cast to `*const u8` when the binding expects u8.
- No explanatory comments. Add `///` docs only where `-W missing-docs` would fire.
- Structs, unions, enums, function pointers and macros private to the driver are NOT a
  blocker: mirror them in Rust (repr(C), repr(u32), const fn or plain fn).
- Only if the file is include-only or has no executable statements, reply only `STATUS: BLOCKED`
  and one line why. Never refuse because kernel::bindings lacks a driver-local type.
- If a needed header inline is unavailable (e.g. kref_init, list_empty, list_del_init,
  kzalloc), use kernel::bindings::rust_helper_<name> when present; otherwise port the
  inline body locally in Rust.

FORMAT
STATUS: READY
```rust
<complete file>
```
MAPPING: <C symbol -> Rust symbol, one line each>
RISKS: <at most 4 lines>

Never claim build or test results you did not run.

FILE: {path} ({size} bytes)
C SOURCE:
```c
{source}
```
"""

jobs = []
for i, rel in enumerate([l.strip() for l in listfile.read_text().splitlines() if l.strip()]):
    f = src / rel
    if not f.is_file():
        continue
    jobs.append({
        "name": "vm-%04d-%s" % (i, re.sub(r"[^A-Za-z0-9]+", "-", rel).strip("-")),
        "worker": "w%02d" % (i % 100 + 1),
        "model": model,
        "prompt": TEMPLATE.replace("{path}", rel).replace("{size}", str(f.stat().st_size)).replace("{source}", f.read_text(errors="replace")),
    })
out.write_text(json.dumps(jobs, indent=1) + "\n")
print("jobs", len(jobs), "model", model)
