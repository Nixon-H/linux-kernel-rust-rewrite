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

def oracle_local_symbols(oracle_obj):
    """Return the set of symbol names that are LOCAL (lowercase nm class) in the oracle."""
    out = subprocess.run(['nm', oracle_obj], capture_output=True, text=True).stdout
    locs = set()
    for line in out.splitlines():
        parts = line.split()
        if len(parts) >= 3 and parts[1] in ('t', 'd', 'b', 'r'):
            locs.add(parts[2])
    return locs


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
    env = 'source /home/nixon/kernel-build-env/local-scripts/env.sh && export RUSTC_BOOTSTRAP=1 RUSTUP_TOOLCHAIN=1.100.1'
    r = subprocess.run(['bash', '-c', f'{env} && cd {BUILD} && {cmd}'], capture_output=True, text=True)
    warnings = [l for l in (r.stdout + r.stderr).splitlines() if 'warning' in l.lower()]
    if verbose or r.returncode != 0 or warnings:
        sys.stdout.write(r.stdout[-3000:])
        sys.stderr.write(r.stderr[-3000:])
    ok = r.returncode == 0 and not warnings

    # Oracle-driven symbol localization (composition doctrine 22): GCC emits
    # static functions as LOCAL symbols per-TU. Rust no_mangle/extern emissions
    # are always GLOBAL, causing vmlinux link collisions when multiple rust
    # objects emit the same upstream-static name (proven: refcount_inc in
    # cred/user/nsproxy). Correct composition: after compile, any defined
    # global in the rust object whose oracle counterpart is LOCAL gets
    # objcopy --localize-symbol treatment — exact name preserved, binding class
    # corrected, collision eliminated. Oracle path convention:
    # <build>/<unitpath>.o — derived from the artifact's kernel-rust/ path.
    if r.returncode == 0:
        obj = f'{outdir}/{base}.o'
        unit_rel = os.path.relpath(os.path.abspath(port_rs)).split('kernel-rust/')[-1]
        oracle = os.path.join(BUILD, unit_rel.replace('.c.rs', '.o'))
        if os.path.exists(obj) and os.path.exists(oracle):
            try:
                loc = oracle_local_symbols(oracle)
                if loc:
                    defined = subprocess.run(['nm', obj], capture_output=True, text=True).stdout
                    targets = []
                    for line in defined.splitlines():
                        parts = line.split()
                        if len(parts) >= 3 and parts[1] in ('T', 'D', 'B', 'R') and parts[2] in loc:
                            targets.append(parts[2])
                    if targets:
                        args = ['objcopy'] + [f'--localize-symbol={t}' for t in targets] + [obj]
                        lr = subprocess.run(args, capture_output=True, text=True)
                        if lr.returncode == 0 and verbose:
                            print(f'localized {len(targets)} oracle-local symbols: {targets[:6]}')
            except Exception as e:
                if verbose:
                    print(f'localization pass skipped: {e}')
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
