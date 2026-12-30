#!/usr/bin/env python3
"""gen_localize_lists.py — generate per-unit objcopy localization lists for
kbuild-integrated rust objects. Composition doctrine 22: oracle-local statics
that rust artifacts emit as exact-name globals must be localized post-compile
to (a) match oracle binding class, (b) avoid vmlinux link collisions.

For each wired unit: scan the canonical artifact for exact-name no_mangle /
export_name emissions, compare against oracle binding classes, emit the
intersection list
to <objtree>/rust-localize/<unit-basename>.list
"""
import os, re, subprocess, sys, json

REPO = '/home/nixon/linux-kernel-rust-rewrite'
TREE = '/home/nixon/kernel-build-env/tree'
BUILD = '/home/nixon/kernel-build-env/build'
OUT = os.path.join(BUILD, 'rust-localize')  # objtree — where kbuild looks
os.makedirs(OUT, exist_ok=True)

def localization_exclusions():
    """Exact-name symbols that must remain cross-object visible.

    The normal rule is unambiguous: oracle-local statics must be localized in
    the Rust object.  A small number of migration execution-environment edges
    currently share such storage with handwritten helpers; localizing those
    symbols makes the vmlinux link fail.  Keep that exception explicit and
    data-backed rather than rediscovering it as a linker error.
    """
    path = os.path.join(REPO, 'data', 'localize-exclusions.json')
    try:
        return set(json.load(open(path)))
    except FileNotFoundError:
        return set()

EXCLUSIONS = localization_exclusions()

def oracle_locals(oracle):
    if not os.path.exists(oracle):
        return set()
    out = subprocess.run(['nm', oracle], capture_output=True, text=True).stdout
    locs = set()
    for line in out.splitlines():
        parts = line.split()
        if len(parts) >= 3 and parts[1] in ('t', 'd', 'b', 'r'):
            locs.add(parts[2])
    return locs

def artifact_globals(path, _seen=None):
    """extract exact-name emissions from the artifact crate.

    Most artifacts are one file.  The xarray migration is deliberately
    composed as a crate root plus sibling implementation modules, so follow
    external `mod name;` declarations recursively.  Inline modules are already
    part of the same source text and need no special handling.
    """
    if _seen is None:
        _seen = set()
    path = os.path.abspath(path)
    if path in _seen:
        return []
    _seen.add(path)
    try:
        s = open(path, errors='replace').read()
    except Exception:
        return []
    names = []
    # Remove full-line Rust doc/comments before looking for item attributes;
    # otherwise prose phrases such as "this static function" can be mistaken
    # for a static item named "function".
    scan = re.sub(r'(?m)^\s*//.*$', '', s)
    # transcription paradigm: .globl directives inside global_asm!
    for m in re.finditer(r'\.globl\s+([A-Za-z_.$][\w.$]*)', scan):
        names.append(m.group(1))
    # export_name emissions: #[export_name = "sym"].  Compiler-generated
    # upstream static names may contain dots (for example CSWTCH.58 or
    # distfix.0), so do not restrict this to a Rust identifier.
    for m in re.finditer(r'#\[export_name = "([^"]+)"\]', scan):
        names.append(m.group(1))
    # fn emissions: #[no_mangle] ... fn NAME.  Exact-name helpers may use
    # either extern-C or Rust ABI; binding class is independent of ABI.
    for m in re.finditer(r'#\[no_mangle\][^;{]{0,200}?\bfn (\w+)', scan):
        names.append(m.group(1))
    # static emissions, including static mut.
    for m in re.finditer(r'#\[no_mangle\][^;{]{0,120}?static(?:\s+mut)?\s+(\w+)', scan):
        names.append(m.group(1))

    # External crate modules belong to the same object.  Rust's conventional
    # sibling layouts are name.rs and name/mod.rs.
    base = os.path.dirname(path)
    for m in re.finditer(r'(?m)^\s*(?:pub(?:\(crate\))?\s+)?mod\s+(\w+)\s*;', scan):
        mod = m.group(1)
        for candidate in (os.path.join(base, mod + '.rs'),
                          os.path.join(base, mod, 'mod.rs')):
            if os.path.exists(candidate):
                names.extend(artifact_globals(candidate, _seen))
                break
    # global_asm labels are already local-by-default — skip
    return names

results = {}
base_targets = {}
seen_bases = set()
for root, _, files in os.walk(f'{REPO}/kernel-rust'):
    for f in files:
        if not f.endswith('.c.rs'):
            continue
        rel = os.path.relpath(os.path.join(root, f), f'{REPO}/kernel-rust')
        unit = rel[:-5]  # strip .c.rs
        oracle = os.path.join(BUILD, unit + '.o')
        locs = oracle_locals(oracle)
        if not locs:
            continue
        globals_ = artifact_globals(os.path.join(root, f))
        targets = sorted((set(globals_) & locs) - EXCLUSIONS)
        # builtin wiring can never expose module entry points — every module-style
        # object emits init_module/cleanup_module as global; linked builtin they
        # collide across objects. Force-localize them whenever the artifact emits.
        for ep in ('init_module', 'cleanup_module'):
            if ep in globals_ and ep not in targets:
                targets.append(ep)
        # list filename must match the kbuild object basename: <base>_rust.o → <base>_rust.list
        base = os.path.basename(unit) + '_rust'
        seen_bases.add(base)
        if targets:
            results[unit] = targets
            base_targets.setdefault(base, set()).update(targets)

# kbuild indexes localization lists only by object basename.  Several upstream
# directories contain same-named units (devres and namespace are real cases).
# Write the deterministic union for that basename: objcopy ignores symbols not
# defined by a given object, while writing/removing per unit in walk order is
# nondeterministic and can erase every list.  This is still a compatibility
# mechanism, not a substitute for future path-keyed kbuild dependencies.
for base in sorted(seen_bases):
    p = os.path.join(OUT, base + '.list')
    targets = sorted(base_targets.get(base, ()))
    if targets:
        with open(p, 'w') as fh:
            fh.write('\n'.join(targets) + '\n')
    elif os.path.exists(p):
        os.remove(p)
print(f"generated lists for {len(results)} units")
for u, t in sorted(results.items())[:10]:
    print(f"  {u}: {len(t)} syms")
json.dump(results, open('/tmp/localize-manifest.json', 'w'), indent=1)
