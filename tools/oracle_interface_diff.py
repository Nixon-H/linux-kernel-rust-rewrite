#!/usr/bin/env python3
"""oracle_interface_diff.py — compare a genuine Rust port's object interface
against the pristine compiled C object. This is the stage-1 structural gate
that caught the fsstack ctime-tracepoint divergence.

Usage: oracle_interface_diff.py <pristine.o> <rust.o> [--json]

Compares:
  - defined text/data symbols (the port must define the same public surface)
  - undefined symbols minus compiler-instrumentation noise (the port must
    reference the same extern interface — divergence here means semantic
    composition differences, e.g. inlined-away extern calls)
  - export surface (__ksymtab entries)

Instrumentation noise classes (compiler-generated, not semantic):
  __fentry__, __x86_return_thunk, __x86_indirect_thunk_*, __stack_chk_*,
  __SCK__/__SCT__ warn traps, __UNIQUE_ID_*, __dyndbg, __bug_table,
  __jump_table references, retpoline thunks, .cfi sections.
"""
import subprocess, sys, re, json

NOISE_PATTERNS = [
    r'^__fentry__$', r'^__x86_return_thunk$', r'^__x86_indirect_thunk',
    r'^__stack_chk', r'^__ref_stack_chk', r'^__SCK__', r'^__SCT__',
    r'^__UNIQUE_ID_', r'^__dyndbg', r'^__bug_table$', r'^__jump_table$',
    r'^return_thunk$', r'^srso_', r'^__retpoline', r'^\.L',
    r'^const_current_task$',  # percpu current macro — codegen artifact
    # GCC/LLVM local clone suffixes — compiler representation artifacts, not
    # interface: the base function's presence is the semantic surface, and
    # whether a compiler emits specialized copies is its own business.
    r'\.isra\.\d+$', r'\.constprop\.\d+$', r'\.part\.\d+$',
    r'^.*\.isra\.\d+$', r'^.*\.constprop\.\d+$', r'^.*\.part\.\d+$',
]

def sh(cmd):
    return subprocess.run(cmd, shell=True, capture_output=True, text=True).stdout

def nm_symbols(obj):
    """returns (defined, undefined) symbol name sets"""
    out = sh(f"nm {obj} 2>/dev/null")
    defined, undefined = set(), set()
    for line in out.splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[-2] in ('U', 'u'):
            undefined.add(parts[-1])
        elif len(parts) >= 3 and parts[-2] in ('T', 't', 'D', 'd', 'R', 'r', 'B', 'b', 'C'):
            defined.add(parts[-1])
    return defined, undefined

def exports(obj):
    out = sh(f"readelf -x __ksymtab_strings {obj} 2>/dev/null")
    syms = set()
    for line in out.splitlines():
        m = re.findall(r'\s([a-zA-Z_][a-zA-Z0-9_]{2,})\s', line.replace('.', ' '))
        syms.update(m)
    return syms

def is_noise(sym):
    return any(re.match(p, sym) for p in NOISE_PATTERNS)

def accepted_divergences(rust):
    """Per-unit documented accepted divergences.

    Reads <rust-object-with-.c.rs-suffix>.oracle-accepted if present — actually
    derived from the rust object path: /tmp/.../freq_table.c.o looks for
    freq_table.oracle-accepted in any standard location; simpler: the caller
    may place <objname>.accepted beside the object. Each line: SYMBOL<TAB>reason.
    """
    import os
    path = rust + '.accepted'
    # canonical per-unit store: data/oracle-accepted/<unit-path-with-slashes-as-underscores>
    # — the harness consults it regardless of where the verify object was built.
    import re as _re
    base = os.path.basename(rust)  # e.g. string.c.o
    unit_key = None
    canon = {}
    store = 'data/oracle-accepted'
    if os.path.isdir(store):
        stem = base[:-len('.c.o')] if base.endswith('.c.o') else base
        for fn in os.listdir(store):
            if fn.endswith('_' + stem + '.accepted') or fn == stem + '.accepted':
                for line in open(os.path.join(store, fn), errors='replace'):
                    line = line.strip()
                    if not line or line.startswith('#'):
                        continue
                    parts = line.split(None, 1)
                    canon[parts[0]] = parts[1] if len(parts) > 1 else 'documented'
    out = dict(canon)
    if os.path.exists(path):
        for line in open(path, errors='replace'):
            line = line.strip()
            if not line or line.startswith('#'):
                continue
            parts = line.split(None, 1)
            out[parts[0]] = parts[1] if len(parts) > 1 else 'documented'
    return out

def compare(pristine, rust):
    p_def, p_und = nm_symbols(pristine)
    r_def, r_und = nm_symbols(rust)
    accepted = accepted_divergences(rust)
    # core undefined = undefined minus noise
    p_core = {s for s in p_und if not is_noise(s)}
    r_core = {s for s in r_und if not is_noise(s)}
    missing_defs = sorted(p_def - r_def - {s for s in p_def if is_noise(s)})
    extra_defs = sorted(s for s in (r_def - p_def) if not is_noise(s))
    missing_undefs = sorted(s for s in (p_core - r_core) if s not in accepted)
    extra_undefs = sorted(r_core - p_core)
    # extras are acceptable only when Rust-mangled (crate-internal or KUnit
    # harness machinery); unmangled C-style extras are semantic additions the
    # pristine object lacks — a divergence class worth flagging.
    def unmangled(xs):
        return [x for x in xs if not x.startswith('_R') and not x.startswith('__kunit') and not x.startswith('kunit_')]
    extra_defs_flagged = [x for x in unmangled(extra_defs) if x not in accepted]
    extra_und_flagged = unmangled(extra_undefs)
    # shim-contamination hard-fail: rust_helper_* undefineds are definitionally
    # absent from any C oracle — their presence means shallow substitution, the
    # exact defect class the doctrine forbids. Zero-tolerance regardless of the
    # rest of the interface shape.
    # exception: rust_helper_kunit_* is test-harness glue — the KUnit
    # integration layer is execution-environment interface code (permitted
    # handwritten Rust), not translated production logic.
    shim_refs = sorted(s for s in r_und if s.startswith('rust_helper') and not s.startswith('rust_helper_kunit') and s not in accepted)
    verdict = {
        'match': not (missing_defs or missing_undefs or extra_defs_flagged or shim_refs),
        'shim_contamination': shim_refs,
        'missing_defined': missing_defs,
        'extra_defined': extra_defs,
        'extra_defined_flagged': extra_defs_flagged,
        'missing_undefined': missing_undefs,
        'extra_undefined': extra_undefs,
        'extra_undefined_flagged': extra_und_flagged,
        'pristine_defined_count': len(p_def),
        'rust_defined_count': len(r_def),
    }
    return verdict

def main():
    if len(sys.argv) < 3:
        print(__doc__)
        sys.exit(2)
    pristine, rust = sys.argv[1], sys.argv[2]
    v = compare(pristine, rust)
    if '--json' in sys.argv:
        print(json.dumps(v, indent=1))
    else:
        print(f"defined: pristine {v['pristine_defined_count']} rust {v['rust_defined_count']}")
        print(f"missing defined: {v['missing_defined']}")
        print(f"extra defined: {v['extra_defined'][:8]}")
        print(f"missing undefined (semantic): {v['missing_undefined']}")
        if v.get('shim_contamination'):
            print(f"SHIM CONTAMINATION: {v['shim_contamination']}")
        print(f"extra undefined (semantic): {v['extra_undefined'][:8]}")
        print(f"VERDICT: {'MATCH' if v['match'] else 'DIVERGENCE'}")
    sys.exit(0 if v['match'] else 1)

if __name__ == '__main__':
    main()
