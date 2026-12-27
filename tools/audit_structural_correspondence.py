#!/usr/bin/env python3
"""Stage-1 structural verification at inventory scale: for every verified
artifact in the manifest, extract the upstream C source's implementation
surface (function definitions, exports) and the Rust artifact's implemented
surface, then measure correspondence. This is the machine audit of previous
migration work mandated by the project goal: superficial or partial
implementations surface as coverage gaps; exact transcription discipline
surfaces as high correspondence.

Output: per-artifact coverage rows + summary, machine-readable.
"""
import json, re, os, sys, gzip

REPO = '/home/nixon/linux-kernel-rust-rewrite'
PRISTINE = '/home/nixon/kernel-build-env/pristine-7.3.7'

def c_function_surface(path):
    """extract defined function names + exports from a C source file."""
    if not os.path.exists(path):
        return None
    text = open(path, errors='replace').read()
    # strip comments conservatively (line comments and block comments)
    text = re.sub(r'/\*.*?\*/', '', text, flags=re.S)
    text = re.sub(r'//[^\n]*', '', text)
    funcs = set()
    # function definitions: type-specifier sequence then name( at line start region
    for m in re.finditer(r'^(?:[\w\s\*]+\s)?([A-Za-z_]\w*)\s*\([^;{}]*\)\s*(?:__[^\s]+\s*)?\{', text, re.M):
        name = m.group(1)
        if name not in ('if', 'for', 'while', 'switch', 'return', 'sizeof'):
            funcs.add(name)
    exports = set(re.findall(r'EXPORT_SYMBOL(?:_GPL)?\s*\(\s*([A-Za-z_]\w*)\s*\)', text))
    return {'functions': funcs, 'exports': exports}

def rust_surface(path, _depth=0):
    """extract implemented fn names + export registrations from a Rust artifact,
    following `mod x;` sibling includes one level (modular artifact components
    like the xarray migration carry the implementation surface)."""
    if not os.path.exists(path):
        return None
    text = open(path, errors='replace').read()
    if _depth == 0:
        for mod in set(re.findall(r'^\s*mod\s+(\w+)\s*;', text, re.M)):
            for cand in (os.path.join(os.path.dirname(path), mod + '.rs'),):
                sub = rust_surface(cand, _depth + 1)
                if sub:
                    text += '\n' + open(cand, errors='replace').read()
                    break
    funcs = set()
    for m in re.finditer(r'(?:pub\s+)?(?:unsafe\s+)?(?:extern\s+"C"\s+)?fn\s+([A-Za-z_]\w*)', text):
        funcs.add(m.group(1))
    exports = set(re.findall(r'export_c_symbol(?:_gpl)?!\s*\(\s*([A-Za-z_]\w*)\s*\)', text))
    no_mangle = set()
    for m in re.finditer(r'#\[no_mangle\][^f]*?fn\s+([A-Za-z_]\w*)', text, re.S):
        no_mangle.add(m.group(1))
    return {'functions': funcs, 'exports': exports, 'no_mangle': no_mangle}

def main():
    m = json.load(open(os.path.join(REPO, 'data/current-verified-manifest.json')))
    rows = []
    for a in m['artifacts']:
        canon = os.path.join(REPO, a['artifact_path'])
        src = os.path.join(PRISTINE, a['source_path'])
        c = c_function_surface(src)
        r = rust_surface(canon)
        if not c or not r:
            rows.append({'artifact': a['artifact_path'], 'status': 'missing-inputs'})
            continue
        # correspondence: which C functions have a same-named Rust fn
        covered = c['functions'] & r['functions']
        missing = c['functions'] - r['functions']
        # static inline / macro compositions legitimately absent — measure raw
        # export correspondence: which C exports are registered in Rust
        exp_covered = c['exports'] & (r['exports'] | r['no_mangle'])
        exp_missing = c['exports'] - (r['exports'] | r['no_mangle'])
        rows.append({
            'artifact': a['artifact_path'],
            'kind': a.get('kind', 'integrated'),
            'c_functions': len(c['functions']),
            'covered': len(covered),
            'missing_names': sorted(missing)[:12],
            'c_exports': len(c['exports']),
            'exports_covered': len(exp_covered),
            'exports_missing': sorted(exp_missing)[:8],
            'status': 'analyzed',
        })
    analyzed = [x for x in rows if x['status'] == 'analyzed']
    total_c = sum(x['c_functions'] for x in analyzed)
    total_cov = sum(x['covered'] for x in analyzed)
    exp_total = sum(x['c_exports'] for x in analyzed)
    exp_cov = sum(x['exports_covered'] for x in analyzed)
    gap_rows = [x for x in analyzed if x['missing_names'] or x['exports_missing']]
    genuine = [x for x in analyzed if x.get('kind') != 'bulk-transcription']
    g_c = sum(x['c_functions'] for x in genuine)
    g_cov = sum(x['covered'] for x in genuine)
    g_e = sum(x['c_exports'] for x in genuine)
    g_ec = sum(x['exports_covered'] for x in genuine)
    out = {
        'generated': 'audit_structural_correspondence',
        'artifacts_analyzed': len(analyzed),
        'c_functions_total': total_c,
        'functions_covered': total_cov,
        'coverage_pct': round(100.0 * total_cov / max(total_c, 1), 1),
        'exports_total': exp_total,
        'exports_covered': exp_cov,
        'export_pct': round(100.0 * exp_cov / max(exp_total, 1), 1),
        'rows_with_gaps': len(gap_rows),
        'genuine_artifacts_analyzed': len(genuine),
        'genuine_coverage_pct': round(100.0 * g_cov / max(g_c, 1), 1),
        'genuine_export_pct': round(100.0 * g_ec / max(g_e, 1), 1),
        'genuine_rows_with_gaps': len([x for x in genuine if x['missing_names'] or x['exports_missing']]),
        'rows': rows,
    }
    with open(os.path.join(REPO, 'data/stage1-structural-audit.json'), 'w') as f:
        json.dump(out, f, indent=1)
    print(f"analyzed {len(analyzed)} artifacts")
    print(f"function coverage: {total_cov}/{total_c} ({out['coverage_pct']}%)")
    print(f"export coverage: {exp_cov}/{exp_total} ({out['export_pct']}%)")
    print(f"rows with gaps: {len(gap_rows)}")
    print(f"GENUINE-only: {len(genuine)} artifacts, function coverage {out['genuine_coverage_pct']}%, export coverage {out['genuine_export_pct']}%, gap rows {out['genuine_rows_with_gaps']}")

if __name__ == '__main__':
    main()
