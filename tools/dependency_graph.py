#!/usr/bin/env python3
"""Kernel-wide symbol-level dependency graph from the artifact corpus.

Transcription artifacts are self-describing: `.globl`/`.type` directives record
defined symbols; relocation records (R_X86_64_*,<target>) record referenced
symbols. Scanning the canonical kernel-rust/ tree yields:

  1. per-unit defined/referenced symbol sets
  2. dependency edges between compilation units
  3. topological layering for wave-ordered genuine-port scaling
  4. the FFI-boundary inventory: symbols referenced but defined nowhere in the
     corpus (arch boundary + asm + headers/vmlinux magic) — the exact surface
     a zero-C implementation must either port or sanction

Output: data/dependency-graph.json — machine-readable wave-planning substrate.
"""
import json
import os
import re
from collections import defaultdict

REPO = "/home/nixon/linux-kernel-rust-rewrite"
KRUST = os.path.join(REPO, "kernel-rust")

GLOBL = re.compile(r'"\.globl\s+([A-Za-z_.][\w.]*)"')
TYPEF = re.compile(r'"\.type\s+([A-Za-z_.][\w.]*)\s*,\s*@?(\w+)"')
RELOC = re.compile(r'R_X86_64_\w+\s*,\s*([A-Za-z_.][\w.]*)')
LOCAL_SECTIONS = {'.text', '.data', '.bss', '.rodata', '.init.text', '.init.data',
                  '.exit.text', '.exit.data', '.text.unlikely', '.text.startup',
                  '.text.exit'}


def scan_artifact(path):
    """extract (defined_globals, typed, reloc_targets) from one artifact."""
    try:
        text = open(path, errors='replace').read()
    except Exception:
        return None
    defined = set(GLOBL.findall(text))
    typed = dict()
    for name, kind in TYPEF.findall(text):
        typed[name] = kind
    refs = set()
    for target in RELOC.findall(text):
        # skip local section-relative relocations
        base = target.split('+')[0] if '+' not in target[:2] else target
        if base.startswith('.'):
            continue
        refs.add(target)
    return defined, typed, refs


def main():
    units = {}
    for root, _d, files in os.walk(KRUST):
        for f in sorted(files):
            if not f.endswith('.c.rs'):
                continue
            full = os.path.join(root, f)
            rel = os.path.relpath(full, KRUST)
            res = scan_artifact(full)
            if not res:
                continue
            defined, typed, refs = res
            units[rel] = {
                'defined': sorted(defined),
                'refs': sorted(refs),
                'n_defined': len(defined),
                'n_refs': len(refs),
            }

    # global symbol -> defining unit(s)
    symtab = defaultdict(list)
    for rel, u in units.items():
        for s in u['defined']:
            symtab[s].append(rel)

    # edges: unit A depends on unit B if A references a symbol B defines
    edges = defaultdict(set)  # a -> set(b)
    boundary_syms = defaultdict(list)  # unresolved symbol -> referencing units
    for rel, u in units.items():
        for s in u['refs']:
            sbase = s
            if sbase in symtab:
                for definr in symtab[sbase]:
                    if definr != rel:
                        edges[rel].add(definr)
            else:
                boundary_syms[sbase].append(rel)

    # topological layering (Kahn on the corpus-internal graph)
    deps_count = {rel: len(edges.get(rel, ())) for rel in units}
    # note: reverse edges for level propagation — a unit's level = 1 + max(level of deps)
    memo = {}

    def level(rel, stack=()):
        if rel in memo:
            return memo[rel]
        if rel in stack:
            return 0  # cycle — treat as leaf-ish
        ds = edges.get(rel, ())
        if not ds:
            memo[rel] = 0
            return 0
        memo[rel] = 1 + max((level(d, stack + (rel,)) for d in ds), default=0)
        return memo[rel]

    levels = defaultdict(list)
    for rel in units:
        levels[level(rel)].append(rel)

    out = {
        'units': {rel: {'n_defined': u['n_defined'], 'n_refs': u['n_refs'],
                        'level': level(rel), 'depends_on': sorted(edges.get(rel, ()))}
                  for rel, u in units.items()},
        'summary': {
            'units': len(units),
            'defined_symbols': len(symtab),
            'boundary_symbols': len(boundary_syms),
            'internal_edges': sum(len(v) for v in edges.values()),
            'levels': {str(k): len(v) for k, v in sorted(levels.items())},
        },
        'boundary_top': sorted(((s, len(u)) for s, u in boundary_syms.items()),
                               key=lambda x: -x[1])[:200],
    }
    with open(os.path.join(REPO, 'data/dependency-graph.json'), 'w') as f:
        json.dump(out, f, indent=1)
    print(f"units: {len(units)}, defined syms: {len(symtab)}, boundary syms: {len(boundary_syms)}")
    print(f"internal edges: {out['summary']['internal_edges']}")
    print("levels:", {k: len(v) for k, v in sorted(levels.items())})
    print("top boundary symbols:", [s for s, _ in out['boundary_top'][:12]])


if __name__ == '__main__':
    main()
