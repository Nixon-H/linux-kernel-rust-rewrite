#!/usr/bin/env python3
"""Wave-16a manifest/evidence consistency audit for lib/rhashtable."""
import gzip
import hashlib
import json
import os
import re
import subprocess

REPO = '/home/nixon/linux-kernel-rust-rewrite'
ED = f'{REPO}/evidence/source-reupgrade-wave16a-20261231'
checks = []


def check(ok, label, detail=''):
    checks.append((bool(ok), label, str(detail)))


def sha(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


print('wave-16a manifest/consistency audit — lib/rhashtable\n')
manifest = json.load(open(f'{REPO}/data/current-verified-manifest.json'))['artifacts']
obj_count = sum(1 for v in manifest if v.get('paradigm') == 'object-level-transcription')
src_count = sum(1 for v in manifest if v.get('paradigm') == 'source-level-rust')
byteexact = sum(1 for v in manifest if v.get('validation_level') == 'byte-exact-transcription')
genuine = sum(1 for v in manifest if v.get('tier') == 'source-level-genuine')
check(obj_count == 438, 'manifest paradigm object-level count is 438', obj_count)
check(src_count == 288, 'manifest paradigm source-level count is 288', src_count)
check(byteexact == 436, 'manifest byte-exact validation rows are 436', byteexact)
check(genuine == 271, 'manifest source-level-genuine tier rows are 271', genuine)

rows = [v for v in manifest if v.get('source_path') == 'lib/rhashtable.c'
        and v.get('integrated_path') == 'lib/rhashtable_rust.rs']
check(len(rows) == 1, 'rhashtable exactly one integrated manifest row', len(rows))
artifact = f'{REPO}/kernel-rust/lib/rhashtable.c.rs'
integrated = '/home/nixon/kernel-build-env/tree/lib/rhashtable_rust.rs'
if rows:
    row = rows[0]
    check(row.get('kind') == 'c_source', 'rhashtable manifest kind c_source', row.get('kind'))
    check(row.get('paradigm') == 'source-level-rust',
          'rhashtable manifest paradigm source-level-rust', row.get('paradigm'))
    check(row.get('tier') == 'source-level-genuine',
          'rhashtable manifest tier source-level-genuine', row.get('tier'))
    expected_validation = ('interface-oracle-match+differential-functional-verified+'
                           'memory-ordering-reviewed+population-boot+stress')
    check(row.get('validation_level') == expected_validation,
          'rhashtable validation level exact', row.get('validation_level'))
    check(row.get('sha256') == sha(artifact),
          'rhashtable manifest hash matches canonical artifact', sha(artifact))
    check(sha(integrated) == sha(artifact), 'rhashtable migration-tree byte identity', sha(integrated))
check(not os.path.exists('/home/nixon/kernel-build-env/tree/lib/rhashtable.c'),
      'rhashtable pristine source deleted from migration tree')
check(sha(f'{ED}/pretranscription-rhashtable.c.rs') ==
      '81788bd987c5c15a2d9036d4fe4d5b92dc16b3e95e0f588377029170368f1a83',
      'pretranscription artifact hash preserved')
check(sha(f'{ED}/upstream-rhashtable.c') ==
      sha('/home/nixon/kernel-build-env/pristine-7.3.7/lib/rhashtable.c'),
      'archived upstream copy matches pristine source')

objpath = '/home/nixon/kernel-build-env/build/lib/rhashtable_rust.o'
check(os.path.exists(objpath), 'rhashtable integrated object exists', objpath)
check(sha(objpath) == 'dc0fc2de2073c5afa0623caad223bc9c38f32d61286c24e3457d3e885e6f8d7b',
      'integrated object hash exact', sha(objpath))
source_lines = open(artifact).read().splitlines()
code_only = '\n'.join(line for line in source_lines
                      if not line.lstrip().startswith('//') and not line.lstrip().startswith('//!'))
check('rust_helper' not in code_only, 'rhashtable canonical source zero rust_helper code references')
check('include_bytes!' not in code_only and 'include_str!' not in code_only,
      'rhashtable canonical source zero embedded binary/source payload macros')
nm = subprocess.check_output(['nm', '-a', objpath], text=True)
check('rust_helper' not in nm, 'rhashtable integrated object zero rust_helper references')
check('panic' not in nm.lower(), 'rhashtable integrated object zero panic helper references')

locals_expected = [
    '__rhashtable_walk_find_next', 'bucket_table_alloc.isra.0', 'bucket_table_free',
    'bucket_table_free_rcu', 'fls_long', 'jhash', 'jhash2', 'nested_bucket_table_free',
    'nested_table_alloc.isra.0', 'nested_table_free.isra.0', 'rhashtable_jhash2',
    'rhashtable_rehash_alloc.isra.0', 'rht_bucket', 'rht_deferred_irq_work',
    'rht_deferred_worker', 'rht_grow_above_75', 'rht_lock.isra.0', 'rht_ptr_rcu',
    'rht_unlock.isra.0'
]
symbols = {}
for line in nm.splitlines():
    parts = line.split()
    if len(parts) >= 3:
        symbols[parts[2]] = parts[1]
for name in locals_expected:
    check(symbols.get(name) in ('t', 'd', 'b', 'r'),
          f'rhashtable oracle-local binding lowercase: {name}', symbols.get(name))
list_path = '/home/nixon/kernel-build-env/build/rust-localize/rhashtable_rust.list'
check(os.path.exists(list_path), 'rhashtable build localization list exists', list_path)
if os.path.exists(list_path):
    got = sorted(x.strip() for x in open(list_path) if x.strip())
    check(got == sorted(locals_expected), 'rhashtable localization list covers exact locals', len(got))

for fname in ('interface-rhashtable-integrated.json', 'interface-rhashtable-standalone.json'):
    iface = json.load(open(f'{ED}/{fname}'))
    check(iface.get('match') is True and not iface.get('shim_contamination')
          and not iface.get('missing_undefined') and not iface.get('extra_undefined')
          and not iface.get('binding_mismatches'),
          f'{fname} exact interface MATCH', iface)

recorded_hash = '65eb8e0e8d8570a7fb3ef941e060b128882731065bed9401886e97b338b3cecd'
with gzip.open(f'{ED}/differential-oracle.out.gz', 'rb') as f:
    transcript = f.read()
check(hashlib.sha256(transcript).hexdigest() == recorded_hash,
      'compressed oracle transcript decompresses to recorded hash', hashlib.sha256(transcript).hexdigest())
check(len(transcript.splitlines()) == 792, 'differential transcript is 792 lines', len(transcript.splitlines()))
check(open(f'{ED}/differential.diff', 'rb').read() == b'', 'differential diff is empty')
summary = open(f'{ED}/differential-summary.txt').read()
check('transcript_lines=792 repeat_runs=5 repeat_stable=true diff_lines=0' in summary,
      'differential summary has 792-line five-repeat stable verdict')
check('collision-chain rehash saturation returning -EBUSY' in summary,
      'differential summary includes pending-rehash EBUSY coverage')
repeat = open(f'{ED}/differential-repeat.txt').read()
check(repeat.count('DIFFERENTIAL_MATCH=1') == 5 and repeat.count(recorded_hash) == 10,
      'five differential repetitions byte-identical')

exportcmp = open(f'{ED}/export-metadata-compare.txt').read()
check('oracle_record_count=15 rust_record_count=15' in exportcmp
      and 'ordered_symbol_sequence_match=True' in exportcmp
      and 'ordered_offsets_match=True' in exportcmp
      and 'license_padding_image_match=True' in exportcmp
      and 'ordered_target_match=True' in exportcmp,
      '15-record export metadata exact')
sections = open(f'{ED}/integrated-sections.txt').read()
check('.bss' in sections and '000008' in sections and '.export_symbol' in sections,
      'eight-byte rhnull bss and export section shape recorded')

byteverify = json.load(open(f'{ED}/byteverify.json'))['lib/rhashtable']
check(byteverify.get('verdict') == 'FAIL' and byteverify.get('issues') == [
    'missing:.discard.addressable', 'diff:.text(5523vs6099)', 'reloc:99vs135'],
    'strict byteverify expected representation-only failure classes', byteverify)
classification = open(f'{ED}/byteverify-classification.txt').read()
check('compiler-representation divergence' in classification and 'semantic substitute' in classification,
      'byteverify representation adjudication present')
ordering = open(f'{ED}/memory-ordering-review.txt').read()
for needle in ('LOCKed btsq', 'LOCKed cmpxchg', 'tail-first migration',
               'preempt-disable/preempt-enable', 'call_rcu'):
    check(needle in ordering, f'memory-ordering review covers {needle}')

boot = open(f'{ED}/boot-final.audit').read()
failure_line = next((line for line in boot.splitlines() if line.startswith('QEMU_FAILURE_PATTERNS ')), '')
failure_values = re.findall(r':(\d+)(?= |$)', failure_line)
failure_counts_zero = len(failure_values) == 8 and all(int(v) == 0 for v in failure_values)
check('top_level_ok_suites=88' in boot and 'kunit_pass=651' in boot
      and 'kunit_fail=0' in boot and 'kunit_skip=7' in boot and failure_counts_zero,
      'population boot canonical zero-failure KUnit population')
bootlog = open(f'{ED}/boot-final.log').read()
for needle in ('Running rhashtable test nelem=8', 'Traversal complete: counted=50000, nelems=50000',
               'Testing rhashtable_next_key: pass',
               'Testing concurrent rhashtable access from 10 threads',
               'Started 10 threads, 0 failed, rhltable test returns 0'):
    check(needle in bootlog, f'boot rhashtable selftest evidence: {needle}')

quick = open(f'{ED}/stress-quick.audit').read()
soak = open(f'{ED}/stress-soak-final.audit').read()
check('STRESS_AUDIT status=PASS' in quick and 'activated_cpus=2' in quick,
      'quick stress PASS with two activated cpus')
check('stress_pass_lines=10' in quick and 'stress_fail_lines=0' in quick,
      'quick ten stress passes zero failures')
check('pass=651 fail=0 skip=7 total=658' in quick, 'quick canonical KUnit population')
check('kernel_anomaly_lines=0' in quick, 'quick zero kernel anomaly lines')
check('STRESS_AUDIT status=PASS' in soak and 'activated_cpus=2' in soak,
      'soak stress PASS with two activated cpus')
check('stress_pass_lines=2' in soak and 'stress_fail_lines=0' in soak,
      'soak two tests passed zero failed')
check('pass=651 fail=0 skip=7 total=658' in soak, 'soak canonical KUnit population')
check('kernel_anomaly_lines=0' in soak, 'soak zero kernel anomaly lines')
soak_serial = open(f'{ED}/stress-soak-final.stress.log').read()
check('duration_s=240' in soak_serial, 'unshortened 240-second soak present')
check('errors=0' in soak_serial and 'STRESS_PASS mixedsoak' in soak_serial,
      'mixedsoak zero errors and PASS')

matrix = open(f'{REPO}/COMPLETION_MATRIX.md').read()
check('**271 integrated artifacts**' in matrix, 'completion matrix integrated count 271')
check('**434 integrated explicit byte-exact transcription artifacts**' in matrix,
      'completion matrix transcription count 434')
check('**438 object-level / 288 source-level**' in matrix,
      'completion matrix paradigm split updated')
check('Wave-16a evidence is archived' in matrix, 'completion matrix wave16a evidence sentence')
check('65 transcription-converted / 106 source-level' in matrix,
      'completion matrix historical row split updated')
log = open(f'{REPO}/IMPLEMENTATION_LOG.md').read()
check('Wave-16a source-level re-upgrade: `lib/rhashtable`' in log,
      'implementation log wave16a section')
check('byte-identical 792-line' in log, 'implementation log differential result')
check('duration_s=240' in log or '240-second' in log, 'implementation log soak result')

for fn in [
    'audit-adjudication.txt', 'audit_wave16a_consistency.py', 'boot-final.audit',
    'byteverify-classification.txt', 'byteverify.json', 'compile-rhashtable.log',
    'differential-summary.txt', 'differential-oracle.out.gz', 'differential.diff',
    'export-metadata-compare.txt', 'harness-object-hashes.txt',
    'integrated-object-provenance.txt', 'integrate-source-hashes.txt',
    'interface-rhashtable-integrated.json', 'interface-rhashtable-standalone.json',
    'kernel-build.log', 'memory-ordering-review.txt',
    'oracle-and-pretranscription-hashes.txt', 'pretranscription-rhashtable.c.rs',
    'run_rhashtable_differential.sh', 'stress-quick.audit', 'stress-quick.stress.log',
    'stress-soak-final.audit', 'stress-soak-final.stress.log', 'rhashtable_differential.c',
    'upstream-rhashtable.c', 'evidence-index.txt', 'evidence-hashes.txt'
]:
    check(os.path.exists(os.path.join(ED, fn)), f'evidence file present: {fn}')

failed = [x for x in checks if not x[0]]
for ok, label, detail in checks:
    print(('PASS' if ok else 'FAIL') + ' ' + label + (f' [{detail}]' if detail and not ok else ''))
print(f'\nwave16a_consistency checks={len(checks)} failures={len(failed)}')
raise SystemExit(1 if failed else 0)
