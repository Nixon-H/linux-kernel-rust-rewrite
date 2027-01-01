#!/usr/bin/env python3
"""relcmp3.py — extern-only per-function relocation comparison.
Only differences in EXTERN (undefined) symbol references are reported —
these cannot be explained by intra-unit inlining choices and are the
highest-value semantic divergence signals."""
import subprocess, re, sys
from collections import Counter, defaultdict

def undefined_symbols(obj):
    out = subprocess.run(f"nm {obj}", shell=True, capture_output=True, text=True).stdout
    und = set()
    for line in out.splitlines():
        p = line.split()
        if len(p) >= 2 and p[-2] in ('U','u'):
            und.add(p[-1])
    return und

def defined_symbols(obj):
    out = subprocess.run(f"nm {obj}", shell=True, capture_output=True, text=True).stdout
    d = set()
    for line in out.splitlines():
        p = line.split()
        if len(p) >= 3 and p[-2] not in ('U','u','w'):
            d.add(p[-1])
    return d

def parse_objdump(obj):
    out = subprocess.run(f"objdump -dr --no-show-raw-insn {obj}", shell=True, capture_output=True, text=True).stdout
    funcs = defaultdict(list)
    cur = None
    for line in out.splitlines():
        m = re.match(r'^[0-9a-f]+ <([^>]+)>:', line)
        if m:
            cur = m.group(1); continue
        mr = re.match(r'^\s+([0-9a-f]+):\s+R_X86_64_(\S+)\s+(\S+)\s*$', line)
        if mr and cur and funcs[cur]:
            funcs[cur][-1].append((mr.group(2), mr.group(3)))
            continue
        m = re.match(r'^\s+([0-9a-f]+):\s+(\S+)\s*(.*?)\s*$', line)
        if m and cur:
            funcs[cur].append([m.group(2), m.group(3)])
    return funcs

def norm(t):
    t = re.sub(r'[+-]0x[0-9a-f]+$', '', t)
    t = re.sub(r'\.(isra|constprop|part)\.\d+$', '', t)
    return t

def multiset(funcs, fn, pred):
    c = Counter()
    for insn in funcs[fn]:
        for reltype, tgt in insn[2:] if len(insn) > 2 else []:
            n = norm(tgt)
            if pred(n):
                c[n] += 1
    return c

def main(oracle, rust):
    ofuncs = parse_objdump(oracle)
    rfuncs = parse_objdump(rust)
    # extern = undefined in EITHER object (kernel extern interface)
    ou = undefined_symbols(oracle); ru = undefined_symbols(rust)
    externs = ou | ru
    noise = re.compile(r'^(__x86_return_thunk|__fentry__|return_thunk|__stack_chk|\.L)')
    externs = {e for e in externs if not noise.match(e)}
    common = sorted(set(ofuncs) & set(rfuncs))
    print(f"extern universe: {len(externs)} symbols; common functions: {len(common)}")
    n = 0
    for fn in common:
        oc = multiset(ofuncs, fn, lambda t: t in externs)
        rc = multiset(rfuncs, fn, lambda t: t in externs)
        oo = {k: oc[k] for k in oc if k not in rc}
        orr = {k: rc[k] for k in rc if k not in oc}
        if oo or orr:
            n += 1
            print(f"\n### {fn}")
            if oo: print(f"  oracle-only extern refs: {dict(oo)}")
            if orr: print(f"  rust-only   extern refs: {dict(orr)}")
    print(f"\nTOTAL functions with extern-ref diffs: {n}")

if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
