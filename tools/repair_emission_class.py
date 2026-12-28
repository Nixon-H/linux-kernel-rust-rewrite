#!/usr/bin/env python3
"""repair_emission_class.py — automated emission-class repair: oracle emits a
function as a local out-of-line; the artifact implements it inline/private so
it vanishes or rust-mangles. Repair: flip to inline(never)+no_mangle+extern-C
with exact oracle name; the compile harness's localization pass then corrects
the binding to LOCAL — oracle-exact in both name and binding class.

Usage: repair_emission_class.py <unit-rel-path>   e.g. mm/mlock
"""
import subprocess, sys, os, re

REPO = '/home/nixon/linux-kernel-rust-rewrite'
BUILD = '/home/nixon/kernel-build-env/build'

def compile_and_diff(unit):
    base = os.path.basename(unit)
    outdir = f'/tmp/emr-{base}'
    subprocess.run(['rm', '-rf', outdir])
    c = subprocess.run(['python3', f'{REPO}/tools/compile_genuine_port.py',
                        f'{REPO}/kernel-rust/{unit}.c.rs', outdir], capture_output=True, text=True)
    obj = f'{outdir}/{os.path.basename(unit)}.c.o'
    oracle = f'{BUILD}/{unit}.o'
    if not os.path.exists(obj):
        return None, 'compile-failed'
    d = subprocess.run(['python3', f'{REPO}/tools/oracle_interface_diff.py', oracle, obj, '--json'],
                       capture_output=True, text=True)
    import json
    try:
        return json.loads(d.stdout), 'ok'
    except Exception:
        return None, 'diff-failed'

def repair(unit):
    p = f'{REPO}/kernel-rust/{unit}.c.rs'
    s = open(p).read()
    diff, st = compile_and_diff(unit)
    if diff is None:
        return st
    missing = [m for m in diff['missing_defined'] if not m.startswith('__initcall')]
    flipped = []
    for fn in missing:
        # already correct? skip special machinery names
        if fn.startswith('__') and fn not in ('__rcu_read_unlock',):
            continue
        # find `unsafe fn FN(params) [-> ret] {` possibly with pub
        pat = rf'(?:pub )?unsafe fn {re.escape(fn)}\((.*?)\)(\s*->\s*[^{{]+?)?\s*\{{'
        m = re.search(pat, s, re.DOTALL)
        if not m:
            continue
        # don't double-flip
        start = m.start()
        prefix = s[max(0, start-120):start]
        if 'no_mangle' in prefix:
            continue
        params = m.group(1)
        ret = (m.group(2) or '')
        old = m.group(0)
        # strip any leading pub
        newfn = f'#[inline(never)]\n#[no_mangle]\nunsafe extern "C" fn {fn}({params}){ret} {{'
        s = s[:start] + newfn + s[start+len(old):]
        flipped.append(fn)
    if flipped:
        open(p, 'w').write(s)
    # re-verify
    diff2, st2 = compile_and_diff(unit)
    if diff2 is None:
        return f'flipped {flipped} but reverify-{st2}'
    return f'flipped {flipped} → md:{len(diff2["missing_defined"])} mu:{len(diff2["missing_undefined"])} xd:{len(diff2["extra_defined_flagged"])} match:{diff2["match"]}'

if __name__ == '__main__':
    print(sys.argv[1], repair(sys.argv[1]))
