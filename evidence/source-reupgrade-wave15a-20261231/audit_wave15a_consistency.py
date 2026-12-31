#!/usr/bin/env python3
"""Wave-15a manifest/evidence consistency audit for kernel/time/timer."""
import gzip
import hashlib
import json
import os
import re
import subprocess

REPO = '/home/nixon/linux-kernel-rust-rewrite'
ED = f'{REPO}/evidence/source-reupgrade-wave15a-20261231'
checks = []


def check(ok, label, detail=''):
    checks.append((bool(ok), label, str(detail)))


def sha(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


print('wave-15a manifest/consistency audit — kernel/time/timer\n')
manifest = json.load(open(f'{REPO}/data/current-verified-manifest.json'))['artifacts']
obj_count = sum(1 for v in manifest if v.get('paradigm') == 'object-level-transcription')
src_count = sum(1 for v in manifest if v.get('paradigm') == 'source-level-rust')
byteexact = sum(1 for v in manifest if v.get('validation_level') == 'byte-exact-transcription')
genuine = sum(1 for v in manifest if v.get('tier') == 'source-level-genuine')
check(obj_count == 439, 'manifest paradigm object-level count is 439', obj_count)
check(src_count == 287, 'manifest paradigm source-level count is 287', src_count)
check(byteexact == 437, 'manifest byte-exact validation rows are 437', byteexact)
check(genuine == 270, 'manifest source-level-genuine tier rows are 270', genuine)

rows = [v for v in manifest if v.get('source_path') == 'kernel/time/timer.c'
        and v.get('integrated_path') == 'kernel/time/timer_rust.rs']
check(len(rows) == 1, 'timer exactly one integrated manifest row', len(rows))
artifact = f'{REPO}/kernel-rust/kernel/time/timer.c.rs'
integrated = '/home/nixon/kernel-build-env/tree/kernel/time/timer_rust.rs'
if rows:
    row = rows[0]
    check(row.get('kind') == 'c_source', 'timer manifest kind c_source', row.get('kind'))
    check(row.get('paradigm') == 'source-level-rust',
          'timer manifest paradigm source-level-rust', row.get('paradigm'))
    check(row.get('tier') == 'source-level-genuine',
          'timer manifest tier source-level-genuine', row.get('tier'))
    expected_validation = ('interface-oracle-match+differential-functional-verified+'
                           'memory-ordering-reviewed+population-boot+stress')
    check(row.get('validation_level') == expected_validation,
          'timer validation level exact', row.get('validation_level'))
    check(row.get('sha256') == sha(artifact),
          'timer manifest hash matches canonical artifact', sha(artifact))
    check(sha(integrated) == sha(artifact), 'timer migration-tree byte identity', sha(integrated))
check(not os.path.exists('/home/nixon/kernel-build-env/tree/kernel/time/timer.c'),
      'timer pristine source deleted from migration tree')

objpath = '/home/nixon/kernel-build-env/build/kernel/time/timer_rust.o'
check(os.path.exists(objpath), 'timer integrated object exists', objpath)
source_lines = open(artifact).read().splitlines()
code_only = '\n'.join(line for line in source_lines
                      if not line.lstrip().startswith('//') and not line.lstrip().startswith('//!'))
check('rust_helper' not in code_only, 'timer canonical source zero rust_helper code references')
nm = subprocess.check_output(['nm', '-a', objpath], text=True)
check('rust_helper' not in nm, 'timer integrated object zero rust_helper references')
check('panic' not in nm.lower(), 'timer integrated object zero panic helper references')

locals_expected = [
    '__mod_timer', '__try_to_del_timer_sync', 'calc_wheel_index', 'detach_if_pending',
    'enqueue_timer', 'forward_timer_base', 'internal_add_timer', 'lock_timer_base',
    'round_jiffies_common', 'run_timer_softirq', 'timer_bases'
]
symbols = {}
for line in nm.splitlines():
    parts = line.split()
    if len(parts) >= 3:
        symbols[parts[2]] = parts[1]
for name in locals_expected:
    check(symbols.get(name) in ('t', 'd', 'b', 'r'),
          f'timer oracle-local binding lowercase: {name}', symbols.get(name))
list_path = '/home/nixon/kernel-build-env/build/rust-localize/timer_rust.list'
check(os.path.exists(list_path), 'timer build localization list exists', list_path)
if os.path.exists(list_path):
    got = sorted(x.strip() for x in open(list_path) if x.strip())
    check(got == sorted(locals_expected), 'timer localization list covers exact locals', len(got))

iface = json.load(open(f'{ED}/interface-timer-integrated.json'))
check(iface.get('match') is True and not iface.get('shim_contamination'),
      'timer integrated interface MATCH', iface)

recorded_hash = 'b3df4110793c2ca699f3dad0e49224f815e87ec9a9b8acb9cbe5d093f1dee2a5'
with gzip.open(f'{ED}/differential-oracle.out.gz', 'rb') as f:
    transcript_hash = hashlib.sha256(f.read()).hexdigest()
check(transcript_hash == recorded_hash, 'compressed oracle transcript decompresses to recorded hash', transcript_hash)
check(open(f'{ED}/differential.diff', 'rb').read() == b'', 'differential diff is empty')
summary = open(f'{ED}/differential-summary.txt').read()
check('TIMER_DIFFERENTIAL_CHECKS=26986 failures=0' in summary,
      'differential summary has 26986/0 checks')
check(summary.count('DIFFERENTIAL_MATCH=1') >= 6,
      'differential final plus five repetitions recorded', summary.count('DIFFERENTIAL_MATCH=1'))

quick = open(f'{ED}/stress-quick.audit').read()
soak = open(f'{ED}/stress-soak-final.audit').read()
boot = open(f'{ED}/boot-final.audit').read()
check('STRESS_AUDIT status=PASS' in quick and 'activated_cpus=2' in quick,
      'quick stress PASS with two activated cpus')
check('STRESS_AUDIT status=PASS' in soak and 'activated_cpus=2' in soak,
      'soak stress PASS with two activated cpus')
check('stress_pass_lines=2' in soak and 'stress_fail_lines=0' in soak,
      'soak two tests passed zero failed')
check('pass=651 fail=0 skip=7 total=658' in soak, 'soak canonical KUnit population')
check('pass=651 fail=0 skip=7 total=658' in quick, 'quick canonical KUnit population')
check('kernel_anomaly_lines=0' in quick and 'kernel_anomaly_lines=0' in soak,
      'stress zero kernel anomaly lines')
failure_line = next((line for line in boot.splitlines() if line.startswith('QEMU_FAILURE_PATTERNS ')), '')
failure_values = re.findall(r':(\d+)(?= |$)', failure_line)
failure_counts_zero = len(failure_values) == 8 and all(int(v) == 0 for v in failure_values)
boot_zero_fail = 'kunit_fail=0' in boot and failure_counts_zero
check(boot_zero_fail, 'population boot zero KUnit failures/kernel failure patterns')
check('top_level_ok_suites=88' in boot and 'kunit_pass=647' in boot and 'kunit_skip=11' in boot,
      'population boot documented crng-skip KUnit population')
quick_serial = open(f'{ED}/stress-quick.stress.log').read()
check('STRESS_PASS timerchurn' in quick_serial, 'timerchurn PASS present')
check('STRESS_PASS clocknanosleep' in quick_serial, 'clocknanosleep PASS present')
check('duration_s=240' in open(f'{ED}/stress-soak-final.stress.log').read(),
      'unshortened 240-second soak present')

matrix = open(f'{REPO}/COMPLETION_MATRIX.md').read()
check('**270 integrated artifacts**' in matrix, 'completion matrix integrated count 270')
check('**435 integrated explicit byte-exact transcription artifacts**' in matrix,
      'completion matrix transcription count 435')
check('**439 object-level / 287 source-level**' in matrix,
      'completion matrix paradigm split updated')
check('Wave-15a evidence is archived' in matrix, 'completion matrix wave15a evidence sentence')
log = open(f'{REPO}/IMPLEMENTATION_LOG.md').read()
check('Wave-15a source-level re-upgrade: `kernel/time/timer`' in log,
      'implementation log wave15a section')
check('26,986 checks, zero failures, zero diff bytes' in log,
      'implementation log differential result')
check('240005 ms' in log, 'implementation log soak elapsed result')

for fn in [
    'audit-adjudication.txt', 'audit_wave15a_consistency.py', 'boot-final.audit',
    'byteverify-classification.txt', 'byteverify.json',
    'compile-timer.log', 'differential-summary.txt', 'differential-oracle.out.gz',
    'differential.diff', 'export-metadata-compare.txt', 'export-order-audit.txt',
    'harness-object-hashes.txt', 'integrated-object-provenance.txt',
    'integrate-source-hashes.txt', 'interface-timer-integrated.json',
    'interface-timer-standalone.json', 'kernel-build.log',
    'memory-ordering-review.txt', 'oracle-and-pretranscription-hashes.txt',
    'pretranscription-timer.c.rs', 'run_timer_differential.sh', 'stress-quick.audit',
    'stress-quick.stress.log', 'stress-soak-final.audit', 'stress-soak-final.stress.log',
    'timer_differential.c', 'timer-differential.log', 'upstream-timer.c',
    'evidence-index.txt', 'evidence-hashes.txt'
]:
    check(os.path.exists(os.path.join(ED, fn)), f'evidence file present: {fn}')
check(sha(f'{ED}/upstream-timer.c') == sha('/home/nixon/kernel-build-env/pristine-7.3.7/kernel/time/timer.c'),
      'archived upstream copy matches pristine source')
image_hash = open(f'{ED}/runtime-bzimage.sha256').read().split()[0]
check(image_hash == sha('/home/nixon/kernel-build-env/build/arch/x86/boot/bzImage'),
      'recorded runtime bzImage hash matches build image', image_hash)

failures = sum(1 for ok, _, _ in checks if not ok)
for ok, label, detail in checks:
    print(('PASS: ' if ok else 'FAIL: ') + label + ((' — ' + detail) if detail else ''))
print(f'checks={len(checks)} failures={failures}')
print('status=' + ('PASS' if failures == 0 else 'FAIL'))
raise SystemExit(1 if failures else 0)
