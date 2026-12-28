#!/usr/bin/env python3
"""compile_genuine_port.py — compile a genuine Rust port standalone by
replicating the exact kbuild rustc invocation harvested from the migration
build's .cmd files. Stage-2 compile gate for tier-upgrade batches.

Usage: compile_genuine_port.py <port.rs> <outdir> [--verbose]

Exit 0 on warning-free success; nonzero otherwise. Requires the migration
build tree (/home/nixon/kernel-build-env/build) with at least one compiled
Rust unit whose .cmd file provides the canonical invocation template.
"""
import subprocess, sys, os

BUILD = '/home/nixon/kernel-build-env/build'
TEMPLATE_CMD = 'net/core/.dev_rust.o.cmd'  # canonical template — any compiled rust unit works

def harvest_template():
    path = os.path.join(BUILD, TEMPLATE_CMD)
    for line in open(path, errors='replace'):
        if line.startswith('savedcmd_net/core/dev_rust.o'):
            return line.split(' := ', 1)[1].strip()
    raise RuntimeError('template invocation not found — build tree missing dev_rust.o.cmd')

def compile_port(port_rs, outdir, verbose=False):
    os.makedirs(outdir, exist_ok=True)
    base = os.path.splitext(os.path.basename(port_rs))[0]
    cmd = harvest_template()
    cmd = cmd.replace('--out-dir net/core/', f'--out-dir {outdir}/')
    cmd = cmd.replace('--emit=dep-info=net/core/.dev_rust.o.d', f'--emit=dep-info={outdir}/.{base}.d')
    cmd = cmd.replace('--emit=obj=net/core/dev_rust.o', f'--emit=obj={outdir}/{base}.o')
    cmd = cmd.replace('/home/nixon/kernel-build-env/tree/net/core/dev_rust.rs', os.path.abspath(port_rs))
    # artifact filenames like stack.c.rs produce invalid crate names (dot);
    # rustc derives the crate name from the input filename — inject explicit
    # sanitized crate-name, same fix as the bulk pipeline
    crate = base.replace('.', '_').replace('-', '_').replace(',', '_')
    if crate in ('core', 'std', 'alloc', 'test'):
        crate = crate + '_unit'
    cmd = cmd.replace(' --crate-name ', f' --crate-name-unused ')  # preserve any existing flag harmlessly
    cmd = cmd.replace('rustc ', f'rustc --crate-name {crate} ', 1)
    env = 'source /home/nixon/kernel-build-env/local-scripts/env.sh && export RUSTC_BOOTSTRAP=1'
    r = subprocess.run(['bash', '-c', f'{env} && cd {BUILD} && {cmd}'], capture_output=True, text=True)
    warnings = [l for l in (r.stdout + r.stderr).splitlines() if 'warning' in l.lower()]
    if verbose or r.returncode != 0 or warnings:
        sys.stdout.write(r.stdout[-3000:])
        sys.stderr.write(r.stderr[-3000:])
    ok = r.returncode == 0 and not warnings
    # canonical per-unit accepted-divergence documentation travels with the artifact
    import shutil
    canonical = os.path.abspath(port_rs) + '.accepted'
    if os.path.exists(canonical):
        shutil.copy(canonical, f'{outdir}/{base}.o.accepted')
    objpath = f'{outdir}/{base}.o'
    if ok and os.path.exists(objpath):
        print(f'COMPILE CLEAN: {objpath}')
        return objpath
    status = 'FAILED' if r.returncode else 'WARNINGS'
    print(f'COMPILE {status}: {len(warnings)} warnings rc={r.returncode}')
    return None

if __name__ == '__main__':
    if len(sys.argv) < 3:
        print(__doc__)
        sys.exit(2)
    result = compile_port(sys.argv[1], sys.argv[2], '--verbose' in sys.argv)
    sys.exit(0 if result else 1)
