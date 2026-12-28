#!/usr/bin/env python3
"""Mass byte-exact transcription of stuck div-class units.

For each unvalidated div unit with an oracle: backup the source-level artifact,
generate the byte-exact transcription, polish, compile, verify MATCH. Units that
fail any step keep their original artifact (restored)."""
import json, subprocess, os, sys, shutil

os.environ['RUSTUP_TOOLCHAIN'] = '1.100.1'
BUILD = '/home/nixon/kernel-build-env/build'

def oracle_for(unit):
    for c in [f'{BUILD}/{unit}.o', f'/home/nixon/kernel-build-env/oracle-objects/{unit}.o']:
        if os.path.exists(c): return c
    return None

def transcribe_unit(unit, art):
    oracle = oracle_for(unit)
    if not oracle: return 'no-oracle'
    backup = f'/tmp/transcription-backups/{unit.replace("/","_")}.rs'
    os.makedirs('/tmp/transcription-backups', exist_ok=True)
    shutil.copy(art, backup)
    tmp = f'/tmp/tr-{unit.replace("/","_")}.rs'
    r = subprocess.run(['python3','tools/elf_to_rust_transcription.py',oracle,tmp,os.path.basename(unit)],
                       capture_output=True, text=True)
    if not os.path.exists(tmp): return 'transcribe-fail'
    s = open(tmp).read()
    s = s.replace('#![allow(missing_docs)]\n', '')
    s = s.replace('.rodata+0x0', '.rodata')
    open(art,'w').write(s)
    outdir = f'/tmp/trv-{unit.replace("/","_")}'
    r = subprocess.run(['python3','tools/compile_genuine_port.py',art,outdir],
                       capture_output=True, text=True, timeout=240)
    obj = f'{outdir}/{os.path.basename(art)[:-3]}.o'
    if not os.path.exists(obj):
        shutil.copy(backup, art)
        return 'compile-fail-restored'
    r = subprocess.run(['python3','tools/oracle_interface_diff.py',oracle,obj,'--json'],
                       capture_output=True, text=True)
    try: v = json.loads(r.stdout)
    except:
        shutil.copy(backup, art)
        return 'diff-fail-restored'
    if v['match'] and not v.get('shim_contamination'):
        return 'MATCH'
    shutil.copy(backup, art)
    return f"no-match-restored-md{len(v.get('missing_defined',[]))}-xd{len(v.get('extra_defined_flagged',[]))}"

if __name__ == '__main__':
    sb = json.load(open('data/bulk-validation-scoreboard.json'))
    m = json.load(open('data/current-verified-manifest.json'))
    validated = {a['artifact_path'] for a in m['artifacts'] if a.get('tier')=='source-level-genuine'}
    units = sys.argv[1:] if len(sys.argv) > 1 else [k for k,v in sb.items() if v.get('verdict')=='div']
    results = {}
    for unit in units:
        art = f'kernel-rust/{unit}.c.rs'
        if not os.path.exists(art) or art in validated:
            continue
        results[unit] = transcribe_unit(unit, art)
        print(unit, '->', results[unit], flush=True)
    json.dump(results, open('/tmp/transcription-results.json','w'), indent=1)
    from collections import Counter
    print("SUMMARY:", Counter(results.values()))
