#!/usr/bin/env python3
"""Regenerate C oracle objects for wired rust units lacking them.

The oracle objects in kernel-build-env/build were produced Dec-24 by compiling
the (then-present) C files in the integrated tree with clang, using the exact
commands preserved in the kbuild .cmd files. When a unit's C file was fully
replaced by its rust port, both the C source and its oracle object vanished,
leaving the artifact unvalidatable.

This tool reconstructs those oracles: it takes the .cmd template of a sibling
object in the same directory (same Makefile flags), substitutes the pristine
upstream source (extracted from the release tarball), and compiles with cwd
set to the build dir so generated headers resolve identically.

Usage: regen_oracle.py UNIT_PATH [UNIT_PATH...]
  e.g. regen_oracle.py lib/idr kernel/notifier
Output: build/<unit>.o plus a verification report.
"""
import os, re, subprocess, sys

BUILD = '/home/nixon/kernel-build-env/build'
PRISTINE = '/home/nixon/pristine-7.3.7-extract/linux-7.3.7'
TREE = '/home/nixon/kernel-build-env/tree'

# Units whose own implementation self-expands a migration-tree inline-reduction
# alias must be compiled with pristine source-header precedence.  In particular,
# migration-tree include/linux/bsearch.h defines __inline_bsearch as bsearch;
# using that header for lib/bsearch.c makes the implementation infinitely
# recursive and produces the degenerate endbr64/jmp-self oracle root-caused in
# commit 331b4f3d.  Consumer units still use migration headers deliberately so
# composition restructurings such as objpool.h remain visible to their oracles.
PRISTINE_HEADER_PRECEDENCE_UNITS = frozenset({
    'lib/bsearch',
})

def find_template(unit):
    """Find a sibling .cmd file in the same directory to use as flag template."""
    d = os.path.dirname(unit)
    cmddir = os.path.join(BUILD, d)
    if not os.path.isdir(cmddir):
        return None
    cands = []
    for f in sorted(os.listdir(cmddir)):
        if f.startswith('.') and f.endswith('.o.cmd') and '_rust' not in f:
            cands.append(os.path.join(cmddir, f))
    # prefer templates whose first pipeline stage is an actual C compile
    def is_compile(c):
        try:
            line = open(c).readline()
            if ':=' not in line: return False
            comp = line.split(':=',1)[1].strip().split(';')[0].strip()
            return bool(re.search(r'-c -o \S+ \S+\.c\s*$', comp))
        except: return False
    for c in cands:
        if not c.endswith('.mod.o.cmd') and is_compile(c):
            return c
    for c in cands:
        if is_compile(c):
            return c
    if cands:
        return cands[0]
    # fallback: nearest ancestor directory with a compile template — kernel
    # lib/crypto flags are uniform enough within a subtree for oracle synthesis
    dd = d
    while '/' in dd:
        dd = os.path.dirname(dd)
        pdir = os.path.join(BUILD, dd)
        if not os.path.isdir(pdir):
            continue
        for f in sorted(os.listdir(pdir)):
            if f.startswith('.') and f.endswith('.o.cmd') and '_rust' not in f and not f.endswith('.mod.o.cmd'):
                c = os.path.join(pdir, f)
                if is_compile(c):
                    return c
    return None

def regen(unit, module=False, outdir=None):
    base = os.path.basename(unit)
    src = os.path.join(PRISTINE, unit + '.c')
    if not os.path.exists(src):
        return ('no-pristine-source', None)
    tmpl = find_template(unit)
    if not tmpl:
        return ('no-template', None)
    line = open(tmpl).readline()
    if ':=' not in line:
        return ('bad-template', None)
    cmd = line.split(':=', 1)[1].strip()
    # oracle-era clang is the custom LLVM build, not the system compiler
    cmd = re.sub(r'^clang\b', '/home/nixon/kernel-build-env/llvm/bin/clang', cmd)
    tbase = os.path.basename(tmpl)[1:-len('.o.cmd')]
    # substitute per-file parameters: dep output, modfile/basename/modname, output, source
    if outdir:
        depout = os.path.join(outdir, os.path.dirname(unit), f'.{base}.o.d')
    else:
        depout = f'{os.path.dirname(unit)}/.{base}.o.d'
    cmd = re.sub(r'-Wp,-MMD,\S+', f'-Wp,-MMD,{depout}', cmd)
    cmd = re.sub(r"""-DKBUILD_MODFILE='"[^"]*"'""", f"""-DKBUILD_MODFILE='"{unit}"'""", cmd)
    cmd = re.sub(r"""-DKBUILD_BASENAME='"[^"]*"'""", f"""-DKBUILD_BASENAME='"{base}"'""", cmd)
    cmd = re.sub(r"""-DKBUILD_MODNAME='"[^"]*"'""", f"""-DKBUILD_MODNAME='"{base}"'""", cmd)
    cmd = re.sub(r'-D__KBUILD_MODNAME=\S+', f'-D__KBUILD_MODNAME={base}', cmd)
    # the .cmd line is `compile ; objtool` — split the stages
    stages = [st.strip() for st in cmd.split(';')]
    comp = stages[0]
    outpath = os.path.join(outdir, unit + '.o') if outdir else unit + '.o'
    if outdir:
        os.makedirs(os.path.dirname(outpath), exist_ok=True)
    comp = re.sub(r'-c -o \S+ \S+\.c\s*$', f'-c -o {outpath} {src}', comp)
    if unit in PRISTINE_HEADER_PRECEDENCE_UNITS:
        # Replace only source-tree include/-include/macro-prefix paths.  The
        # generated objtree include paths (./include, ./arch/.../generated)
        # intentionally still resolve from BUILD.
        comp = comp.replace(TREE, PRISTINE)
    if module and '-DMODULE' not in comp:
        comp = comp.replace(' -c -o ', ' -DMODULE -c -o ')
    if src not in comp:
        return ('substitution-failed', None)
    r = subprocess.run(comp, shell=True, cwd=BUILD, capture_output=True, text=True)
    if r.returncode != 0:
        return ('compile-failed', r.stderr[-300:])
    # apply objtool with the original arguments if the pipeline used it
    if len(stages) > 1 and 'objtool' in stages[1]:
        ot = stages[1]
        ot = re.sub(r'\S+\.(mod\.)?o\s*$', outpath, ot)
        ot = re.sub(r'(\S*objtool\S*)\s+', lambda m: os.path.join(BUILD, 'tools/objtool/objtool') + ' ', ot, count=1) if 'objtool/objtool' not in ot else ot
        r2 = subprocess.run(ot, shell=True, cwd=BUILD, capture_output=True, text=True)
        # objtool failure is non-fatal for interface validation
    out = os.path.join(outdir, unit + '.o') if outdir else os.path.join(BUILD, unit + '.o')
    if os.path.exists(out):
        return ('ok', out)
    return ('output-missing', None)

def config_is_module(unit):
    """Heuristic: unit is built as a module if any CONFIG whose Makefile entry
    names this object is =m. Cheap approximation: scan .config for the basename
    uppercased."""
    import re as _re
    base = os.path.basename(unit).upper().replace('-', '_')
    try:
        cfg = open(os.path.join(BUILD, '.config')).read()
    except Exception:
        return False
    # direct hit e.g. CONFIG_TEST_OBJPOOL=m when unit is test_objpool
    for line in cfg.splitlines():
        if line.endswith('=m') and base in line:
            return True
    return False

def main():
    results = {}
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    force_module = '--module' in sys.argv
    for unit in args:
        use_module = force_module or config_is_module(unit)
        st, info = regen(unit, module=use_module)
        results[unit] = st
        print(f"{unit}: {st}" + (' [module]' if use_module else '') + (f" — {info}" if info and st != 'ok' else ''))
    return results

if __name__ == '__main__':
    main()
