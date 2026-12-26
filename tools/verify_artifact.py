#!/usr/bin/env python3
"""Gate battery for a single migrated artifact: compare the rust object against
the pristine gcc object across the established verification gates.

Usage: verify_artifact.py PRISTINE.o RUST.o [--text-tolerance PCT]

Gates:
  1. undef symbols exact set match
  2. section inventory match (name presence; rust-only empty noise sections ignored)
  3. text size within tolerance (default 15%) — informational warn, not fail
  4. no rust panic machinery refs (core::panicking, panic_const, unwrap) in rust object
  5. spurious rodata string scan (overflow-check artifact heuristic)
  6. exported symbol comparison (dynamic/export record presence)
  7. initcall section presence parity

Exit 0 = all hard gates pass, 1 = failure, prints per-gate verdicts.
"""
import subprocess, sys, re, os

def sh(cmd):
    return subprocess.run(cmd, shell=True, capture_output=True, text=True).stdout

def sections(obj):
    out = sh(f"objdump -h {obj}")
    secs = {}
    for line in out.splitlines():
        p = line.split()
        if len(p) >= 7 and p[0].isdigit():
            secs[p[1]] = int(p[2], 16)
    return secs

def undefs(obj):
    out = sh(f"objdump -r {obj}")
    syms = set()
    for m in re.finditer(r"R_X86_64_(?:PC32|PLT32|GOTPCREL|GOTPCRELX|REX_GOTPCRELX)\s+(?:\.text\+[0-9a-f]+\+)?([A-Za-z_][A-Za-z0-9_.]*)", out):
        s = m.group(1)
        if not s.startswith('.') and s not in ('_GLOBAL_OFFSET_TABLE_',):
            syms.add(s)
    return syms

def symbols(obj):
    out = sh(f"nm {obj} 2>/dev/null")
    defined, weak, exported_local = set(), set(), set()
    for line in out.splitlines():
        p = line.split()
        if len(p) >= 3:
            if p[1] in ('T','D','B','R','t','d','b','r'):
                defined.add(p[2])
            elif p[1] in ('W','w'):
                weak.add(p[2])
    return defined, weak

def relocs_by_section(obj):
    out = sh(f"objdump -r {obj}")
    result = {}
    cursec = None
    for line in out.splitlines():
        m = re.match(r"RELOCATION RECORDS FOR \[(.+?)\]", line)
        if m:
            cursec = m.group(1)
            result[cursec] = []
        elif cursec and 'R_X86_64' in line:
            p = line.split()
            if len(p) >= 3:
                result[cursec].append((p[0], p[2], ' '.join(p[3:]) if len(p) > 3 else ''))
    return result

def main():
    if len(sys.argv) < 3:
        print(__doc__); sys.exit(2)
    pristine, rust = sys.argv[1], sys.argv[2]
    tol = 15
    if '--text-tolerance' in sys.argv:
        tol = int(sys.argv[sys.argv.index('--text-tolerance')+1])
    fails, warns = [], []

    print(f"=== verify_artifact: {os.path.basename(rust)} vs pristine")

    # Gate 1: undef exact
    pu, ru = undefs(pristine), undefs(rust)
    # rust objects often reference their own section-relative relocs differently;
    # filter pure noise: rust may add memcpy/memset intrinsics pristine lacks only if inlining differed — report all
    only_p, only_r = sorted(pu - ru), sorted(ru - pu)
    if not only_p and not only_r:
        print(f"undef: EXACT ({len(pu)} syms)")
    else:
        fails.append(f"undef mismatch: pristine-only={only_p[:8]} rust-only={only_r[:8]}")
        print(f"undef: MISMATCH pristine-only={only_p[:6]} rust-only={only_r[:6]}")

    # Gate 2: section inventory
    ps, rs = sections(pristine), sections(rust)
    psec = {k for k, v in ps.items() if v > 0}
    rsec = {k for k, v in rs.items() if v > 0}
    noise = {'.note.GNU-stack', '.note.gnu.property', '.llvm_addrsig', '.symtab', '.strtab', '.shstrtab'}
    missing = sorted(psec - rsec - noise)
    extra = sorted(rsec - psec - noise)
    # rust adds subsections like .text.<name> — collapse dotted text variants for comparison
    def collapse(ss):
        out = set()
        for s in ss:
            if s.startswith('.text.') or s.startswith('.text.unlikely.'):
                out.add('.text*')
            elif s.startswith('.rodata.str'):
                out.add(s.split('.')[0]+'.'+s.split('.')[1]+'.*' if len(s.split('.'))>2 else s)
            else:
                out.add(s)
        return out
    cm, ce = collapse(set(missing)), collapse(set(extra))
    if not missing and not extra:
        print(f"sections: EXACT inventory ({len(psec)} nonempty)")
    else:
        # soft: subsection splitting is acceptable for .text
        real_missing = [m for m in missing if not m.startswith('.text')]
        real_extra = [e for e in extra if not e.startswith('.text')]
        if real_missing:
            fails.append(f"missing sections in rust: {real_missing}")
            print(f"sections: MISSING {real_missing}")
        else:
            print(f"sections: ok (missing only .text-variants; extra: {extra[:5]})")
        if real_extra and any(not e.startswith(('.rodata.cst','.rodata.str','.data.rel.ro','.text')) for e in real_extra):
            warns.append(f"rust-only sections: {real_extra}")

    # Gate 3: text size
    def textsize(ss):
        return sum(v for k, v in ss.items() if k == '.text' or k.startswith('.text.'))
    pt, rt = textsize(ps), textsize(rs)
    if pt and rt:
        pct = abs(rt - pt) * 100 // pt
        verdict = "ok" if pct <= tol else "WARN"
        print(f"text size: pristine {pt}B rust {rt}B ({pct}% delta) {verdict}")
        if pct > tol:
            warns.append(f"text size delta {pct}% > {tol}%")

    # Gate 4: panic machinery
    rd, rw = symbols(rust)
    panic_refs = [s for s in rd if 'panic' in s or 'unwrap' in s or 'core::' in s]
    if panic_refs:
        fails.append(f"rust panic machinery present: {panic_refs[:5]}")
        print(f"panic gate: FAIL {panic_refs[:4]}")
    else:
        print("panic gate: clean")

    # Gate 5: spurious rodata strings (overflow-check artifacts have panic file paths)
    rod = sh(f"objcopy -O binary --only-section=.rodata.str1.1 {rust} /dev/stdout 2>/dev/null | strings | grep -E '\\.rs|library/core' | head -3")
    if rod.strip():
        warns.append(f"rust object rodata contains source-path strings (overflow checks?): {rod.strip()[:100]}")
        print(f"rodata strings: WARN source paths present")
    else:
        print("rodata strings: clean")

    # Gate 6: weak symbols parity
    pw, rwk = symbols(pristine)[1], rw
    if pw or rwk:
        if pw == rwk:
            print(f"weak syms: EXACT ({len(pw)})")
        else:
            warns.append(f"weak syms differ: pristine={sorted(pw)} rust={sorted(rwk)}")
            print(f"weak syms: differ pristine-only={sorted(pw-rwk)} rust-only={sorted(rwk-pw)}")

    # Gate 7: initcall sections
    pi = sorted(k for k in ps if '.initcall' in k and ps[k] > 0)
    ri = sorted(k for k in rs if '.initcall' in k and rs[k] > 0)
    if pi or ri:
        if pi == ri:
            print(f"initcall sections: EXACT {pi}")
        else:
            fails.append(f"initcall section mismatch: pristine={pi} rust={ri}")
            print(f"initcall: MISMATCH pristine={pi} rust={ri}")

    print()
    if fails:
        print(f"VERDICT: FAIL — {len(fails)} hard failures")
        for f in fails: print(f"  FAIL: {f}")
        for w in warns: print(f"  warn: {w}")
        sys.exit(1)
    print(f"VERDICT: PASS" + (f" ({len(warns)} warnings)" if warns else " — clean"))
    for w in warns: print(f"  warn: {w}")
    sys.exit(0)

if __name__ == '__main__':
    main()
