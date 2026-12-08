#!/usr/bin/env python3
"""Build a repair manifest from parity_bad.json for drafts missing <= N funcs.

usage: repair_manifest.py <parity_bad.json> <srcroot> <model> <out.json> <limit> <offset>
Only files whose .c and _rust.rs both exist are considered. Files already
repaired (present in repaired.txt) are skipped.
"""
import json
import re
import sys
from pathlib import Path

pb, src, model, out = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], Path(sys.argv[4])
limit = int(sys.argv[5]) if len(sys.argv) > 5 else 500
shard = int(sys.argv[6]) if len(sys.argv) > 6 else 0
mod = int(sys.argv[7]) if len(sys.argv) > 7 else 1
repaired = set()
rp = Path('/nonexistent/repaired.txt')
if rp.is_file():
    repaired = set(l.strip() for l in rp.read_text().splitlines() if l.strip())

TEMPLATE = """You are repairing an existing Linux 7.3.7 kernel Rust port so it is a 1:1
translation of the C file. The current Rust file below is INCOMPLETE: the following
C functions are not present (or not exported) in the Rust port:

{missing}

TASK: output the COMPLETE repaired Rust file. Keep every existing correct part of
the current file; add the missing functions with identical semantics, signatures,
locking, error paths and exported symbol names. Port static inlines locally in Rust
when no kernel::bindings::rust_helper_* exists; never invent kernel symbols.

HARD RULES
- Pure Rust, no C fallback, no calls to the original C implementation.
- Preserve exported symbol names and export macros (export_c_symbol! /
  export_c_symbol_gpl!) exactly as the C EXPORT_SYMBOL* directives require.
- `#[no_mangle] pub unsafe extern "C" fn` for C entry points.
- `#[cfg(CONFIG_X)]` mirrors `#ifdef CONFIG_X`.
- No explanatory comments in the code.

FORMAT
STATUS: READY
```rust
<complete file>
```
NOTES: <one line per added function>

FILE: {path} ({size} bytes)
C SOURCE:
```c
{csrc}
```
CURRENT RUST PORT:
```rust
{rsrc}
```
"""

SKIP_PREFIX = ('tools/', 'scripts/', 'samples/', 'Documentation/', 'arch/x86/boot/', 'arch/arm', 'arch/arm64', 'arch/mips', 'arch/powerpc', 'arch/s390', 'arch/riscv', 'arch/loongarch', 'arch/m68k', 'arch/parisc', 'arch/sparc', 'arch/alpha', 'arch/ia64', 'arch/csky', 'arch/hexagon', 'arch/openrisc', 'arch/sh', 'arch/xtensa', 'arch/nios2', 'arch/microblaze', 'arch/arc')
items = []
for rec in json.loads(pb.read_text()):
    p = rec['p']
    if p in repaired or p.startswith(SKIP_PREFIX):
        continue
    missing = list(rec.get('mf') or []) + list(rec.get('me') or []) + list(rec.get('missing_functions') or [])
    if not missing:
        continue
    c = src / p
    rs = src / (p[:-2] + '_rust.rs')
    if not c.is_file() or not rs.is_file():
        continue
    # exports (ABI) first, then by size
    pri = 0 if rec.get('me') else 1
    items.append((pri, c.stat().st_size, p, missing, c, rs))
items.sort(key=lambda x: (x[0], x[1]))
items = [it for i, it in enumerate(items) if i % mod == shard][:limit]
jobs = []
for i, (pri, size, p, missing, c, rs) in enumerate(items):
    prompt = (TEMPLATE.replace('{missing}', '\n'.join('- ' + m for m in missing))
              .replace('{path}', p).replace('{size}', str(size))
              .replace('{csrc}', c.read_text(errors='replace'))
              .replace('{rsrc}', rs.read_text(errors='replace')))
    jobs.append({'name': 'repair-%04d-%s' % (i, re.sub(r'[^A-Za-z0-9]+', '-', p).strip('-')),
                 'worker': 'w%02d' % (i % 40 + 1), 'model': model, 'prompt': prompt})
out.write_text(json.dumps(jobs, indent=1) + '\n')
print('jobs', len(jobs), 'of remaining', len(items))
