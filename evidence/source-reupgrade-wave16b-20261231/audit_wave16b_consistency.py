#!/usr/bin/env python3
"""Post-bookkeeping consistency audit for wave-16b lib/vsprintf."""
import gzip
import hashlib
import json
import subprocess
import sys
from pathlib import Path
from collections import Counter

REPO = Path('/home/nixon/linux-kernel-rust-rewrite')
E = REPO / 'evidence/source-reupgrade-wave16b-20261231'
BUILD = Path('/home/nixon/kernel-build-env/build')
TREE = Path('/home/nixon/kernel-build-env/tree')
checks = 0
failures = []

def check(ok, label):
    global checks
    checks += 1
    if ok:
        print(f'PASS {label}')
    else:
        print(f'FAIL {label}')
        failures.append(label)

def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()

def text(name):
    return (E / name).read_text(errors='replace')

def nm_undefined(obj):
    out = subprocess.run(['nm', str(obj)], capture_output=True, text=True).stdout
    return sorted(line.split()[-1] for line in out.splitlines() if len(line.split()) >= 2 and line.split()[-2] in ('U', 'u'))

def nm_line(obj, sym):
    out = subprocess.run(['nm', str(obj)], capture_output=True, text=True).stdout
    return [line for line in out.splitlines() if line.split() and line.split()[-1] == sym]

# Manifest/accounting consistency.
manifest = json.loads((REPO / 'data/current-verified-manifest.json').read_text())
arts = manifest['artifacts']
paradigms = Counter(a.get('paradigm') for a in arts)
check(paradigms['object-level-transcription'] == 436, 'manifest paradigm object-level count is 436')
check(paradigms['source-level-rust'] == 290, 'manifest paradigm source-level count is 290')
check(sum(a.get('validation_level') == 'byte-exact-transcription' for a in arts) == 434,
      'manifest byte-exact validation rows are 434')
check(sum(a.get('tier') == 'source-level-genuine' for a in arts) == 273,
      'manifest source-level-genuine tier rows are 273')
rows = [a for a in arts if a.get('source_path') == 'lib/vsprintf.c' and a.get('artifact_path') == 'kernel-rust/lib/vsprintf.c.rs']
check(len(rows) == 1, 'vsprintf exactly one integrated manifest row')
row = rows[0]
check(row.get('kind') == 'c_source', 'vsprintf manifest kind c_source')
check(row.get('paradigm') == 'source-level-rust', 'vsprintf manifest paradigm source-level-rust')
check(row.get('tier') == 'source-level-genuine', 'vsprintf manifest tier source-level-genuine')
check(row.get('validation_level') == 'interface-oracle-match+differential-functional-verified+memory-ordering-reviewed+population-boot+stress',
      'vsprintf validation level exact')
check(row.get('sha256') == sha(REPO / 'kernel-rust/lib/vsprintf.c.rs'), 'vsprintf manifest root hash matches canonical artifact')
components = row.get('component_files', [])
check(len(components) == 3, 'vsprintf manifest has three component files')
for comp in components:
    check(comp['sha256'] == sha(REPO / comp['artifact_path']), f"component hash matches: {comp['artifact_path']}")
    check((TREE / comp['integrated_path']).read_bytes() == (REPO / comp['artifact_path']).read_bytes(),
          f"component migration-tree byte identity: {comp['integrated_path']}")
check(manifest['summary']['paradigm_rollup']['source-level-genuine-validated'] == 273,
      'manifest rollup genuine count is 273')
check('wave-16b lib/vsprintf re-upgrade wave' in manifest['summary']['rollup_note'] and 'count is 273' in manifest['summary']['rollup_note'],
      'manifest rollup note wave16b/count updated')

# Canonical/tree identity and source inventory.
check((TREE / 'lib/vsprintf_rust.rs').read_bytes() == (REPO / 'kernel-rust/lib/vsprintf.c.rs').read_bytes(),
      'vsprintf migration-tree root byte identity')
check(not (TREE / 'lib/vsprintf.c').exists(), 'vsprintf pristine C implementation deleted from migration tree')
check(sha(E / 'pretranscription-vsprintf.c.rs') == 'b7638fcb7ba9867516ec021094e94cd6ccefeabd6a7749ba537a12ff099c2c39',
      'pretranscription artifact hash preserved')
check((E / 'upstream-vsprintf.c').read_bytes() == Path('/home/nixon/kernel-build-env/pristine-7.3.7/lib/vsprintf.c').read_bytes(),
      'archived upstream copy matches pristine source')
check('byte_identical=True' in text('integrate-source-hashes.txt'), 'integrate source hash evidence records byte identity')

# Compile/interface/object consistency.
check((E / 'compile-vsprintf.rc').read_text().strip() == '0', 'standalone compile rc 0')
check('COMPILE CLEAN' in text('compile-vsprintf.log'), 'standalone compile explicitly clean')
for name in ['interface-vsprintf-standalone.json', 'interface-vsprintf-integrated.json']:
    iface = json.loads(text(name))
    check(iface.get('match') is True, f'{name} exact interface MATCH')
    check(not iface.get('missing_undefined') and not iface.get('extra_undefined'), f'{name} undefined surface exact')
    check(not iface.get('binding_mismatches') and not iface.get('shim_contamination'), f'{name} no binding/shim contamination')
oracle = BUILD / 'lib/vsprintf.o'
integ = BUILD / 'lib/vsprintf_rust.o'
check(sha(oracle) == '1009ec37a51c4ace2076bc4746684f3717469647a68ef243281e949e53bb334a', 'oracle object hash exact')
check(sha(integ) == 'b9f5ed88ac30e9f1c3afc08f9ad6eb1a9b3daab14e3159e6f52fbeda6d8ca394', 'integrated object hash exact')
check(sha(E / 'oracle-objects/vsprintf-rust-integrated.o') == sha(integ), 'preserved integrated object matches build object')
check(sha(E / 'oracle-objects/vsprintf-rust-standalone.o') == '71a1bec4efc1854159f5a66d5c2fc56cdc91fc6525731fcb4bd18b78149ca33c',
      'preserved standalone object hash exact')
undef = nm_undefined(integ)
check(len(undef) == 38, 'integrated undefined surface count is 38')
check(not any(x.startswith('rust_helper') for x in undef), 'integrated object zero rust_helper references')
check(not any('panic' in x or 'panicking' in x for x in undef), 'integrated object zero panic helper references')
for sym in ['format_decode.lookup_state', 'spec_flag.spec_flag_array', 'default_dec_spec', 'resource_string.io_spec', 'decpair', 'pff']:
    lines = nm_line(integ, sym)
    check(len(lines) == 1 and len(lines[0].split()) >= 3 and lines[0].split()[-2].islower(),
          f'oracle-local binding lowercase: {sym}')
loclist = Path('/home/nixon/kernel-build-env/build/rust-localize/vsprintf_rust.list')
check(loclist.exists() and len(loclist.read_text().splitlines()) == 70, 'vsprintf localization list has 70 entries')
cmd = (BUILD / 'lib/.vsprintf_rust.o.cmd').read_text(errors='replace')
check('objcopy --localize-symbols=./rust-localize/vsprintf_rust.list lib/vsprintf_rust.o' in cmd,
      'integrated build consumed localization objcopy command')
check('vsprintf_core.rs' in cmd and 'vsprintf_scan.rs' in cmd and 'vsprintf_pointer.rs' in cmd,
      'component depinfo consumed into integrated command')
check('bytes_exact=True' in text('export-metadata-compare.txt') and 'exact_tuples=True' in text('export-metadata-compare.txt'),
      'export/init metadata byte and export relocation exactness recorded')

# Byteverify and representation adjudication.
bv = json.loads(text('byteverify.json'))['lib/vsprintf']
check(bv.get('verdict') == 'FAIL' and 'diff:.text(15222vs16464)' in bv.get('issues', []) and 'reloc:252vs410' in bv.get('issues', []),
      'strict byteverify expected representation-only failure classes')
for needle in ['format_decode.lookup_state: len=1024/1024 bytes_exact=True',
               'spec_flag.spec_flag_array: len=17/17 bytes_exact=True',
               'decpair: len=200/200 bytes_exact=True',
               'pff: len=160/160 bytes_exact=True',
               'multiset_exact=True']:
    check(needle in text('representation-comparison.txt'), f'representation fact: {needle.split(":")[0]}')
check('not a semantic substitute' in text('byteverify-classification.txt'),
      'byteverify representation adjudication present')

# Differential consistency.
check((E / 'vsprintf-differential.rc').read_text().strip() == '0', 'differential rc 0')
check('VSPRINTF_DIFFERENTIAL checks=3395 failures=0' in text('vsprintf-differential.log'),
      'differential final 3395/0 verdict')
raw = gzip.decompress((E / 'differential-matrix.out.gz').read_bytes())
check(hashlib.sha256(raw).hexdigest() == '399108c835544cccea26ac2645d1754f607fba1b2a478fdd1efdef3479d0b6e2',
      'compressed matrix transcript decompresses to recorded hash')
check(len(raw.splitlines()) == 3396, 'matrix transcript is 3396 lines')
check((E / 'differential.diff').read_bytes() == b'', 'differential repeat diff is empty')
rep = text('differential-repeat.txt')
check(rep.count('399108c835544cccea26ac2645d1754f607fba1b2a478fdd1efdef3479d0b6e2') == 5 and 'five_repetitions_byte_identical=true' in rep,
      'five differential repetitions byte-identical')
check('FIELD_WIDTH_MAX/PRECISION_MAX clamp edges' in text('differential-summary.txt'),
      'differential summary includes clamp-edge coverage')

# Runtime consistency.
pre = text('boot-pre-baseline.audit')
post = text('boot-post-baseline.audit')
for label, aud in [('pre', pre), ('post', post)]:
    check('initramfs_alive=1' in aud and 'initramfs_tests_complete=1' in aud, f'{label} boot initramfs markers complete')
    check('top_level_ok_suites=88 kunit_pass=651 kunit_fail=0 kunit_skip=7 kunit_total=658' in aud,
          f'{label} population boot canonical zero-failure KUnit population')
    check('Kernel panic:0 BUG::0 WARNING::0 Oops:0 not ok:0 Call Trace:0 RIP::0 general protection:0' in aud,
          f'{label} boot zero failure patterns')
check('unclassified changed entries: 0' in text('boot-linecompare.txt'), 'pre/post boot line comparison zero unclassified deltas')
check('normalized_line_count pre=1849 post=1849' in text('boot-linecompare.txt'), 'pre/post boot normalized line counts equal')
fmt = text('runtime-format-evidence.txt')
check('# printf: ran 480 tests' in fmt and '# printf: pass:28 fail:0 skip:0 total:28' in fmt,
      'boot upstream printf KUnit 28/28 and 480 generated tests pass')
check('# scanf: pass:10 fail:0 skip:0 total:10' in fmt and '# Totals: pass:22 fail:0 skip:0 total:22' in fmt,
      'boot upstream scanf KUnit 10/10 and 22 nested-total tests pass')
quick = text('stress-quick.audit')
check('status=PASS' in quick and 'activated_cpus=2' in quick, 'quick stress PASS with two activated cpus')
check('unique_passed_tests=10 unique_failed_tests=0' in quick, 'quick ten stress passes zero failures')
check('pass=651 fail=0 skip=7 total=658' in quick, 'quick canonical KUnit population')
check('kernel_anomaly_lines=0' in quick, 'quick zero kernel anomaly lines')
soak = text('stress-soak-final.audit')
check('status=PASS' in soak and 'activated_cpus=2' in soak and 'mode=soak' in soak,
      'soak stress PASS with two activated cpus')
check('pass=651 fail=0 skip=7 total=658' in soak, 'soak canonical KUnit population')
check('kernel_anomaly_lines=0' in soak, 'soak zero kernel anomaly lines')
soaklog = text('stress-soak-final.stress.log')
check('duration_s=240' in soaklog and 'elapsed_ms=240002' in soaklog, 'unshortened 240-second soak present')
check('mmap_ops=15658961' in soaklog and 'forks=57834' in soaklog, 'mixedsoak final operation counts recorded')

# Bookkeeping consistency.
matrix = (REPO / 'COMPLETION_MATRIX.md').read_text()
check('**273 genuine source-level implementation artifacts**' in matrix, 'completion matrix integrated count 273')
check('**432 integrated explicit byte-exact transcription artifacts**' in matrix, 'completion matrix transcription count 432')
check('**436 object-level / 290 source-level**' in matrix, 'completion matrix paradigm split updated')
check('**63 transcription-converted / 108 source-level**' in matrix, 'completion matrix historical row split updated')
check('Wave-16b evidence is archived in `evidence/source-reupgrade-wave16b-20261231/`' in matrix,
      'completion matrix wave16b evidence sentence')
log = (REPO / 'IMPLEMENTATION_LOG.md').read_text()
check('Wave-16b source-level re-upgrade: `lib/vsprintf`' in log, 'implementation log wave16b section')
check('3,395 checks / 0 failures' in log, 'implementation log differential result')
check('15,658,961 mmap operations' in log, 'implementation log soak result')

# Evidence presence.
required = [
    'audit-adjudication.txt', 'audit_wave16b_consistency.py', 'boot-linecompare.txt',
    'boot-post-baseline.audit', 'byteverify-classification.txt', 'byteverify.json',
    'compile-vsprintf.log', 'differential-summary.txt', 'differential-matrix.out.gz',
    'differential.diff', 'export-metadata-compare.txt', 'integrated-object-provenance.txt',
    'integrate-source-hashes.txt', 'interface-vsprintf-integrated.json',
    'interface-vsprintf-standalone.json', 'kernel-build.log', 'memory-ordering-review.txt',
    'oracle-and-pretranscription-hashes.txt', 'pretranscription-vsprintf.c.rs',
    'representation-comparison.txt', 'run_vsprintf_differential.sh', 'runtime-format-evidence.txt',
    'stress-quick.audit', 'stress-quick.stress.log', 'stress-soak-final.audit',
    'stress-soak-final.stress.log', 'upstream-vsprintf.c', 'vsprintf_differential.c',
    'evidence-index.txt', 'evidence-hashes.txt',
]
for name in required:
    check((E / name).exists(), f'evidence file present: {name}')

print(f'\nwave16b_consistency checks={checks} failures={len(failures)}')
if failures:
    print('FAILURES:')
    for item in failures:
        print(' -', item)
    sys.exit(1)
