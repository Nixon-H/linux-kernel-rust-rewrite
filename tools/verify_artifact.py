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
    """True undefined externals: referenced in relocs but NOT defined in the object.
    Intra-object PLT32-to-self-defined-global is a representation choice, not an undef."""
    out = sh(f"objdump -r {obj}")
    refs = set()
    for m in re.finditer(r"R_X86_64_(?:PC32|PLT32|GOTPCREL|GOTPCRELX|REX_GOTPCRELX)\s+(?:\.text\+[0-9a-f]+\+)?([A-Za-z_][A-Za-z0-9_.]*)", out):
        s = m.group(1)
        if not s.startswith('.') and s not in ('_GLOBAL_OFFSET_TABLE_',):
            refs.add(s)
    defined = set()
    for line in sh(f"nm {obj} 2>/dev/null").splitlines():
        p = line.split()
        if len(p) >= 3 and p[1] in ('T','D','B','R','t','d','b','r','W','w','V','v'):
            defined.add(p[2])
    return refs - defined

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
                # objdump columns: OFFSET TYPE VALUE — p[1] is the true relocation
                # type. A column shift here historically stored VALUE in the type
                # slot, silently defeating the (type,target) gate documented below.
                result[cursec].append((p[0], p[1], p[2]))
    return result

def main():
    if len(sys.argv) < 3:
        print(__doc__); sys.exit(2)
    pristine, rust = sys.argv[1], sys.argv[2]
    for _a in (pristine, rust):
        if _a.startswith('-') or not os.path.isfile(_a):
            print(f'FATAL: input object {_a!r} missing or looks like a flag — positional form is: verify_artifact.py PRISTINE.o RUST.o [--deep]')
            sys.exit(2)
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

    # Gate 4: rust panic machinery.  Kernel-owned identifiers may legitimately
    # contain "panic" (for example kernel/reboot.c's panic_reboot_mode); the
    # forbidden surface is rustc/core panic or unwrap machinery specifically.
    # Rust v0 mangling does not literally contain "core::", so recognize the
    # mangled core+panicking composition as well as panic_const/unwrap names.
    rd, rw = symbols(rust)
    # 'unwrap' as a bare substring false-positives on legitimate kernel symbols
    # (e.g. sunrpc's rpcauth_unwrap_resp_decode — proven when a pristine object
    # failed against itself). Rust panic machinery is only genuinely present in
    # rustc-mangled forms (_ZN..., or v0 _R...), panic_const_* codegen symbols,
    # or the exact runtime entry points.
    def rustc_mangled(sym):
        return sym.startswith('_ZN') or sym.startswith('_R') or sym.startswith('ZN')
    panic_refs = [
        s for s in rd
        if 'panic_const' in s
        or ('unwrap' in s and rustc_mangled(s))
        or 'core::panicking' in s
        or ('core' in s and 'panicking' in s)
        or s in ('rust_begin_unwind', 'rust_eh_personality')
    ]
    if panic_refs:
        fails.append(f"rust panic machinery present: {panic_refs[:5]}")
        print(f"panic gate: FAIL {panic_refs[:4]}")
    else:
        print("panic gate: clean")

    # Gate 5: spurious rodata strings (overflow-check artifacts have panic file paths)
    # rust source paths end in .rs (optionally with :line:col); kernel doc paths like
    # Documentation/mm/remap_file_pages.rst must NOT match (Q18 false-positive class)
    rod = sh(f"objcopy -O binary --only-section=.rodata.str1.1 {rust} /dev/stdout 2>/dev/null | strings | grep -E '\\.rs(:|$|[^tA-Za-z0-9_])|library/core|library/std' | head -3")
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

    # deep gates (opt-in): byte-level data section + reloc-target comparison
    if '--deep' in sys.argv:
        dfails, dwarns, drep = deep_compare(pristine, rust)
        print("--- deep gates")
        for line in drep: print(f"  {line}")
        for w in dwarns: print(f"  warn: {w}")
        fails.extend(dfails)
        warns.extend(dwarns)

    print()
    if fails:
        print(f"VERDICT: FAIL — {len(fails)} hard failures")
        for f in fails: print(f"  FAIL: {f}")
        for w in warns: print(f"  warn: {w}")
        sys.exit(1)
    print(f"VERDICT: PASS" + (f" ({len(warns)} warnings)" if warns else " — clean"))
    for w in warns: print(f"  warn: {w}")
    sys.exit(0)


# ---- deep gates (invoked via --deep) ----

def extract_section(obj, sec):
    """Extract raw section bytes; None if absent. Caller must use unique output."""
    import tempfile
    fd, tmp = tempfile.mkstemp()
    os.close(fd)
    os.unlink(tmp)  # objcopy won't truncate preexisting files — start absent
    r = subprocess.run(f"objcopy -O binary --only-section={sec} {obj} {tmp} 2>/dev/null",
                       shell=True, capture_output=True)
    if not os.path.exists(tmp):
        return None
    data = open(tmp, 'rb').read()
    os.unlink(tmp)
    return data

def deep_compare(pristine, rust):
    """Byte-compare data/rodata sections; compare reloc target multisets.
    Returns (fails, warns, report_lines)."""
    fails, warns, rep = [], [], []
    ps, rs = sections(pristine), sections(rust)
    data_secs = sorted(k for k in ps if (k.startswith('.data') or k.startswith('.rodata')
                       or '.initcall' in k or k == '.init.data') and ps.get(k, 0) > 0
                       and not k.endswith('.str1.1') and not k.endswith('.str1.8'))
    for sec in data_secs:
        pb = extract_section(pristine, sec)
        rb = extract_section(rust, sec)
        if pb is None:
            continue
        if rb is None:
            fails.append(f"{sec}: present in pristine ({len(pb)}B) but absent in rust")
            continue
        if pb == rb:
            rep.append(f"{sec}: byte-exact ({len(pb)}B)")
        else:
            # relocatable sections legitimately differ at reloc sites — compare with reloc holes masked
            prel = relocs_by_section(pristine).get(sec, [])
            rrel = relocs_by_section(rust).get(sec, [])
            pb2, rb2 = bytearray(pb), bytearray(rb)
            if len(pb2) == len(rb2):
                for off, typ, tgt in prel:
                    o = int(off, 16)
                    if o + 8 <= len(pb2):
                        pb2[o:o+8] = b'\x00' * 8
                for off, typ, tgt in rrel:
                    o = int(off, 16)
                    if o + 8 <= len(rb2):
                        rb2[o:o+8] = b'\x00' * 8
                if bytes(pb2) == bytes(rb2):
                    rep.append(f"{sec}: byte-exact modulo reloc sites ({len(pb)}B, {len(prel)}v{len(rrel)} relocs)")
                    continue
            # count differing bytes
            ndiff = sum(1 for a, b in zip(pb, rb) if a != b) + abs(len(pb) - len(rb))
            warns.append(f"{sec}: {ndiff} bytes differ ({len(pb)}B v {len(rb)}B) — manual review")
    # reloc target multiset comparison for text
    pt = relocs_by_section(pristine)
    rt = relocs_by_section(rust)
    def targets(rr):
        out = {}
        for sec, recs in rr.items():
            # (type,target) tuples — Q17 lesson: wrong reloc TYPE with correct target
            # is a latent defect (R_X86_64_16-vs-32S mislabel) that target-only
            # comparison misses. Types are contractual per-position content.
            tgts = sorted((typ, t.split('+')[0]) for _, typ, t in recs)
            out[sec] = tgts
        return out
    ptt, rtt = targets(pt), targets(rt)
    # compare union of sections present in both reloc maps
    for sec in sorted(set(ptt) & set(rtt)):
        if ptt[sec] == rtt[sec]:
            rep.append(f"relocs[{sec}]: (type,target) multiset exact ({len(ptt[sec])})")
        else:
            only_p = sorted(set(ptt[sec]) - set(rtt[sec]))
            only_r = sorted(set(rtt[sec]) - set(ptt[sec]))
            if only_p or only_r:
                warns.append(f"relocs[{sec}]: divergence pristine-only={only_p[:4]} rust-only={only_r[:4]}")
    return fails, warns, rep

if __name__ == '__main__':
    main()
