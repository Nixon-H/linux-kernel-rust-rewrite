#!/usr/bin/env python3
"""Wire a transcribed artifact into the kernel build: Makefile substitution,
canonical copy, C-source deletion — with verification at each step.

Usage: wire_artifact.py TREE REPO PATH [--member-of COMPOSITE] [--makefile MF]

  PATH is tree-relative without extension, e.g. fs/open or lib/crypto/gf128hash
  Default: replace X.o with X_rust.o in the directory's Makefile (exact token
  match on whitespace boundaries), copy artifact to kernel-rust/X.c.rs,
  delete X.c. Fails hard if substitution doesn't take.
"""
import sys, os, re, shutil

def main():
    if len(sys.argv) < 4:
        print(__doc__); sys.exit(2)
    tree, repo, path = sys.argv[1], sys.argv[2], sys.argv[3]
    member_of = None
    makefile = None
    if '--member-of' in sys.argv:
        member_of = sys.argv[sys.argv.index('--member-of')+1]
    if '--makefile' in sys.argv:
        makefile = sys.argv[sys.argv.index('--makefile')+1]
    base = os.path.basename(path)
    dirn = os.path.dirname(path)
    mf = makefile or os.path.join(tree, dirn, 'Makefile')
    art = os.path.join(tree, dirn, base + '_rust.rs')
    csrc = os.path.join(tree, dirn, base + '.c')
    canon = os.path.join(repo, 'kernel-rust', dirn, base + '.c.rs')
    for f, label in [(art,'artifact'), (mf,'makefile')]:
        if not os.path.isfile(f):
            print(f'FATAL: {label} missing: {f}'); sys.exit(1)
    if not os.path.isfile(csrc):
        print(f'WARN: C source already absent: {csrc}')
    # substitution
    src = open(mf).read()
    if member_of:
        # member substitution inside composite: token base.o -> base_rust.o anywhere
        pat = re.compile(r'(?<![\w./-])' + re.escape(base) + r'\.o(?![\w-])')
    else:
        pat = re.compile(r'(?<![\w./-])' + re.escape(base) + r'\.o(?![\w-])')
    if not pat.search(src):
        print(f'FATAL: token {base}.o not found in {mf}'); sys.exit(1)
    out = pat.sub(base + '_rust.o', src, count=1)
    open(mf,'w').write(out)
    # verify
    if base + '_rust.o' not in open(mf).read():
        print(f'FATAL: substitution did not take in {mf}'); sys.exit(1)
    print(f'wired: {base}_rust.o in {mf}')
    # canonical copy
    os.makedirs(os.path.dirname(canon), exist_ok=True)
    shutil.copyfile(art, canon)
    print(f'canonical: {canon}')
    # delete C
    if os.path.isfile(csrc):
        os.remove(csrc)
        print(f'deleted: {csrc}')

if __name__ == '__main__':
    main()
