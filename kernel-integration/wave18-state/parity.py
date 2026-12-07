#!/usr/bin/env python3
"""Structural 1:1 parity: C exports/functions vs Rust exports/functions.

Usage: parity.py <srcroot> <listfile> <out.json>
For each <path>_rust.rs in the list, compares:
  - EXPORT_SYMBOL[_GPL][_NS] names vs export_c_symbol[_gpl]! targets
  - count of non-static C function definitions vs Rust extern "C" fn definitions
Reports exact sets/defects.
"""
import json
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
listfile = Path(sys.argv[2])
out = Path(sys.argv[3])

c_func = re.compile(r"^[A-Za-z_][A-Za-z0-9_ \t\*]*\b([A-Za-z_][A-Za-z0-9_]*)\s*\([^;]*\)\s*\{", re.M)
c_static = re.compile(r"^\s*static\b", re.M)
c_export = re.compile(r"EXPORT_SYMBOL(?:_GPL|_NS_GPL|_NS|_FOR_MODULES)?\s*\(\s*([A-Za-z_][A-Za-z0-9_]*)\s*(?:,\s*\"[^\"]*\")?\s*\)")
c_gpl = re.compile(r"EXPORT_SYMBOL_GPL\s*\(")
r_fn = re.compile(r"pub\s+(?:unsafe\s+)?extern\s+\"C\"\s+fn\s+([A-Za-z_][A-Za-z0-9_]*)")
r_export = re.compile(r"export_c_symbol(?:_ns)?(?:_gpl)?!\s*\(\s*([A-Za-z_][A-Za-z0-9_]*)")
r_mangle = re.compile(r"#\[no_mangle\]\s*\n\s*(?:pub\s+)?(?:unsafe\s+)?extern\s+\"C\"\s+fn\s+([A-Za-z_][A-Za-z0-9_]*)")

records = []
for rs in listfile.read_text().split():
    c = Path(str(rs)[: -len("_rust.rs")] + ".c")
    rfile = root / rs
    cfile = root / c
    if not cfile.is_file() or not rfile.is_file():
        continue
    ct, rt = cfile.read_text(errors="replace"), rfile.read_text(errors="replace")
    c_exports = set(c_export.findall(ct))
    r_exports = set(r_export.findall(rt))
    # non-static function definitions (rough)
    c_funcs = set()
    for m in c_func.finditer(ct):
        line_start = ct.rfind("\n", 0, m.start()) + 1
        if "static" in ct[line_start:m.start()]:
            continue
        c_funcs.add(m.group(1))
    r_funcs = set(r_fn.findall(rt)) | set(r_mangle.findall(rt))
    missing_exports = sorted(c_exports - r_exports)
    extra_exports = sorted(r_exports - c_exports)
    missing_funcs = sorted(c_funcs - r_funcs)
    records.append({
        "path": str(c),
        "c_exports": sorted(c_exports),
        "r_exports": sorted(r_exports),
        "missing_exports": missing_exports,
        "extra_exports": extra_exports,
        "c_funcs": sorted(c_funcs),
        "missing_funcs": missing_funcs,
        "exports_ok": not missing_exports and not extra_exports,
        "funcs_ok": not missing_funcs,
    })

out.write_text(json.dumps(records, indent=1) + "\n")
ok = sum(1 for r in records if r["exports_ok"] and r["funcs_ok"])
print("files", len(records), "parity_ok", ok,
      "exports_bad", sum(1 for r in records if not r["exports_ok"]),
      "funcs_bad", sum(1 for r in records if not r["funcs_ok"]))
