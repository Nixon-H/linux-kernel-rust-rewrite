#!/usr/bin/env python3
"""Wave-17a manifest/evidence consistency audit for lib/iov_iter."""
import gzip
import hashlib
import json
import os
import re
import subprocess

REPO = '/home/nixon/linux-kernel-rust-rewrite'
ED = f'{REPO}/evidence/source-reupgrade-wave17a-20261231'
checks = []


def check(ok, label, detail=''):
    checks.append((bool(ok), label, str(detail)))


def sha(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


print('wave-17a manifest/consistency audit — lib/iov_iter\n')
manifest = json.load(open(f'{REPO}/data/current-verified-manifest.json'))['artifacts']
obj_count = sum(1 for v in manifest if v.get('paradigm') == 'object-level-transcription')
src_count = sum(1 for v in manifest if v.get('paradigm') == 'source-level-rust')
byteexact = sum(1 for v in manifest if v.get('validation_level') == 'byte-exact-transcription')
genuine = sum(1 for v in manifest if v.get('tier') == 'source-level-genuine')
check(obj_count == 437, 'manifest paradigm object-level count is 437', obj_count)
check(src_count == 289, 'manifest paradigm source-level count is 289', src_count)
check(byteexact == 435, 'manifest byte-exact validation rows are 435', byteexact)
check(genuine == 272, 'manifest source-level-genuine tier rows are 272', genuine)

rows = [v for v in manifest if v.get('source_path') == 'lib/iov_iter.c'
        and v.get('integrated_path') == 'lib/iov_iter_rust.rs']
check(len(rows) == 1, 'iov_iter exactly one integrated manifest row', len(rows))
root = f'{REPO}/kernel-rust/lib/iov_iter.c.rs'
integrated_root = '/home/nixon/kernel-build-env/tree/lib/iov_iter_rust.rs'
components = [
    ('iov_iter_machine.rs', '05cd43702d8e8bd0096ee72f3e970ca32336ca7b7d211b39127308d1074efef5'),
    ('iov_iter_core.rs', 'ca0f1e338a1be850ceaf942f361f14114ba9da329df12000e23d93c933b0bcdd'),
    ('iov_iter_copy.rs', '82cf87d2aa66951c44296f7e9d10225dfedf792914fa0c2eaf527ea7772ca158'),
    ('iov_iter_import.rs', 'de72aa9e9d02f58dcab203b52f5d0917bc4602e0d570e5f8192fccb47ff31a6c'),
    ('iov_iter_extract.rs', '2029b1a836327df1256b68f39c30cb1464effaeee517cc1f30da74b27c5184a7'),
]
if rows:
    row = rows[0]
    check(row.get('kind') == 'c_source', 'iov_iter manifest kind c_source', row.get('kind'))
    check(row.get('paradigm') == 'source-level-rust',
          'iov_iter manifest paradigm source-level-rust', row.get('paradigm'))
    check(row.get('tier') == 'source-level-genuine',
          'iov_iter manifest tier source-level-genuine', row.get('tier'))
    check(row.get('tier_upgrade_date') == '2026-12-31',
          'iov_iter tier upgrade date', row.get('tier_upgrade_date'))
    expected_validation = ('interface-oracle-match+differential-functional-verified+'
                           'memory-ordering-reviewed+population-boot+stress')
    check(row.get('validation_level') == expected_validation,
          'iov_iter validation level exact', row.get('validation_level'))
    check(row.get('sha256') == sha(root),
          'iov_iter manifest hash matches canonical crate root', sha(root))
    comp_rows = row.get('component_files', [])
    check(len(comp_rows) == 5, 'iov_iter manifest has five component file rows', len(comp_rows))
    comp_map = {x.get('artifact_path'): x for x in comp_rows}
    for basename, expected_hash in components:
        ap = f'kernel-rust/lib/{basename}'
        cr = comp_map.get(ap, {})
        actual = sha(f'{REPO}/{ap}')
        check(cr.get('sha256') == actual == expected_hash,
              f'iov_iter manifest component hash exact: {basename}', actual)
        check(cr.get('integrated_path') == f'lib/{basename}',
              f'iov_iter component integrated path exact: {basename}', cr.get('integrated_path'))
        check(sha(f'/home/nixon/kernel-build-env/tree/lib/{basename}') == actual,
              f'iov_iter migration-tree component byte identity: {basename}')
check(sha(integrated_root) == sha(root), 'iov_iter migration-tree crate-root byte identity', sha(integrated_root))
check(not os.path.exists('/home/nixon/kernel-build-env/tree/lib/iov_iter.c'),
      'iov_iter pristine source deleted from migration tree')
check(sha(f'{ED}/pretranscription-iov_iter.c.rs') ==
      '76a328ec812394d6cf13a07ea286d9f5d92bff171ab1461c26351d5d9fcba5c4',
      'pretranscription artifact hash preserved')
check(sha(f'{ED}/upstream-iov_iter.c') ==
      sha('/home/nixon/kernel-build-env/pristine-7.3.7/lib/iov_iter.c'),
      'archived upstream copy matches pristine source')

objpath = '/home/nixon/kernel-build-env/build/lib/iov_iter_rust.o'
check(os.path.exists(objpath), 'iov_iter integrated object exists', objpath)
check(sha(objpath) == 'ea87232373f109b092771be26e61c30705d634a04e3c571efbbe88be6c28c375',
      'integrated object hash exact', sha(objpath))
all_sources = [root] + [f'{REPO}/kernel-rust/lib/{x[0]}' for x in components]
for src in all_sources:
    code_only = '\n'.join(line for line in open(src).read().splitlines()
                          if not line.lstrip().startswith('//') and not line.lstrip().startswith('//!'))
    label = os.path.basename(src)
    check('rust_helper' not in code_only, f'{label} canonical source zero rust_helper code references')
    check('include_bytes!' not in code_only and 'include_str!' not in code_only,
          f'{label} canonical source zero embedded binary/source payload macros')
nm = subprocess.check_output(['nm', '-a', objpath], text=True)
check('rust_helper' not in nm, 'iov_iter integrated object zero rust_helper references')
check('panic' not in nm.lower(), 'iov_iter integrated object zero panic helper references')

locals_expected = [
    '__access_ok', '__iov_iter_get_pages_alloc', '__rcu_read_lock',
    '__rcu_read_unlock', 'copy_compat_iovec_from_user', 'copy_iovec_from_user',
    'first_iovec_segment', 'folio_address', 'folio_size', 'kmap_local_page',
    'page_copy_sane', 'want_pages_array', 'xas_next', 'xas_reload'
]
symbols = {}
for line in nm.splitlines():
    parts = line.split()
    if len(parts) >= 3:
        symbols[parts[2]] = parts[1]
for name in locals_expected:
    check(symbols.get(name) in ('t', 'd', 'b', 'r'),
          f'iov_iter oracle-local binding lowercase: {name}', symbols.get(name))
list_path = '/home/nixon/kernel-build-env/build/rust-localize/iov_iter_rust.list'
check(os.path.exists(list_path), 'iov_iter build localization list exists', list_path)
if os.path.exists(list_path):
    got = sorted(x.strip() for x in open(list_path) if x.strip())
    check(got == sorted(locals_expected), 'iov_iter localization list covers exact locals', len(got))

for fname in ('interface-iov_iter-integrated.json', 'interface-iov_iter-standalone.json'):
    iface = json.load(open(f'{ED}/{fname}'))
    check(iface.get('match') is True and not iface.get('shim_contamination')
          and not iface.get('missing_defined') and not iface.get('missing_undefined')
          and not iface.get('extra_undefined') and not iface.get('binding_mismatches'),
          f'{fname} exact interface MATCH', iface)

recorded_hash = '83f9c3e6c64795779c5ae403f41f821279fcfd3682b6d33c4ec57758122fe96a'
with gzip.open(f'{ED}/differential-oracle.out.gz', 'rb') as f:
    transcript = f.read()
check(hashlib.sha256(transcript).hexdigest() == recorded_hash,
      'compressed oracle transcript decompresses to recorded hash', hashlib.sha256(transcript).hexdigest())
check(len(transcript.splitlines()) == 133, 'differential transcript is 133 lines', len(transcript.splitlines()))
check(open(f'{ED}/differential.diff', 'rb').read() == b'', 'differential diff is empty')
summary = open(f'{ED}/differential-summary.txt').read()
check('transcript_lines=133 repeat_runs=5 repeat_stable=true diff_lines=0' in summary,
      'differential summary has 133-line five-repeat stable verdict')
for needle in ('31-slot chain-boundary', 'xarray hole-boundary',
               'negative access_ok high/wrap rejection vectors',
               'order-1 large-folio atomic copy'):
    check(needle in summary, f'differential summary covers {needle}')
repeat = open(f'{ED}/differential-repeat.txt').read()
check(repeat.count('DIFFERENTIAL_MATCH=1') == 5 and repeat.count(recorded_hash) == 10,
      'five differential repetitions byte-identical')
script = open(f'{ED}/run_iov_iter_differential.sh').read()
check('user-ptr-max-patches' in script and 'no implementation control-flow instruction is rewritten' in summary,
      'runtime-const validation-copy patching disclosed')

exportcmp = open(f'{ED}/export-metadata-compare.txt').read()
check('byte-identical: yes' in exportcmp and 'relocation-list-identical: yes' in exportcmp
      and 'record-count: 32' in exportcmp and 'section-size: 552 bytes' in exportcmp
      and b'module:vmw_vsock_virtio_transport_common' in open(f'{ED}/export-sections/rust.export_symbol.bin','rb').read(),
      '32-record export metadata exact including module namespace')
sections = open(f'{ED}/integrated-sections.txt').read()
check('.export_symbol' in sections and '552' in sections,
      'export section shape recorded in integrated sections')

byteverify = json.load(open(f'{ED}/byteverify.json'))['lib/iov_iter']
check(byteverify.get('verdict') == 'FAIL' and byteverify.get('issues') == [
    'diff:.altinstr_replacement(118vs57)', 'diff:.altinstructions(476vs238)',
    'missing:.discard.addressable', 'diff:.discard.annotate_data(272vs136)',
    'diff:.text(16109vs10506)', 'diff:__ex_table(144vs84)',
    'diff:runtime_ptr_USER_PTR_MAX(28vs36)', 'reloc:271vs228'],
    'strict byteverify expected representation-only failure classes', byteverify)
classification = open(f'{ED}/byteverify-classification.txt').read()
check('compiler-representation divergence' in classification and 'semantic substitute' in classification,
      'byteverify representation adjudication present')
ordering = open(f'{ED}/memory-ordering-review.txt').read()
for needle in ('X86_FEATURE_SMAP', 'single-copy volatile loads',
               '`lock incl`', 'pagefault_disable()',
               'RCU read-side composition'):
    check(needle in ordering, f'memory-ordering review covers {needle}')

boot = open(f'{ED}/runtime/wave17a-boot-final.audit').read()
failure_line = next((line for line in boot.splitlines() if line.startswith('QEMU_FAILURE_PATTERNS ')), '')
failure_values = re.findall(r':(\d+)(?= |$)', failure_line)
failure_counts_zero = len(failure_values) == 8 and all(int(v) == 0 for v in failure_values)
check('top_level_ok_suites=88' in boot and 'kunit_pass=651' in boot
      and 'kunit_fail=0' in boot and 'kunit_skip=7' in boot and failure_counts_zero,
      'population boot canonical zero-failure KUnit population')
bootlog = open(f'{ED}/runtime/wave17a-boot-final.log').read()
for needle in ('# Subtest: iov_iter', '# iov_iter: pass:17 fail:0 skip:0 total:17',
               'ok 9 iov_kunit_extract_pages_kvec', 'ok 12 iov_kunit_extract_pages_xarray',
               'ok 17 iov_kunit_iter_to_sg_ubuf'):
    check(needle in bootlog, f'boot iov_iter upstream KUnit evidence: {needle}')

quick = open(f'{ED}/runtime/wave17a-stress-quick-runner.txt').read()
soak = open(f'{ED}/runtime/wave17a-stress-soak240-runner.txt').read()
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
soak_serial = open(f'{ED}/runtime/wave17a-stress-soak240.stress.log').read()
check('duration_s=240' in soak_serial, 'unshortened 240-second soak present')
check('errors=0' in soak_serial and 'STRESS_PASS mixedsoak' in soak_serial,
      'mixedsoak zero errors and PASS')

matrix = open(f'{REPO}/COMPLETION_MATRIX.md').read()
check('**272 integrated artifacts**' in matrix, 'completion matrix integrated count 272')
check('**433 integrated explicit byte-exact transcription artifacts**' in matrix,
      'completion matrix transcription count 433')
check('**437 object-level / 289 source-level**' in matrix,
      'completion matrix paradigm split updated')
check('Wave-17a evidence is archived' in matrix, 'completion matrix wave17a evidence sentence')
check('64 transcription-converted / 107 source-level' in matrix,
      'completion matrix historical row split updated')
check('byte-identical 133-line oracle/Rust host differential transcripts' in matrix,
      'completion matrix iov_iter row differential result')
log = open(f'{REPO}/IMPLEMENTATION_LOG.md').read()
check('Wave-17a source-level re-upgrade: `lib/iov_iter`' in log,
      'implementation log wave17a section')
check('byte-identical 133-line' in log, 'implementation log differential result')
check('duration_s=240' in log or '240-second' in log, 'implementation log soak result')

for fn in [
    'audit-adjudication.txt', 'audit_wave17a_consistency.py',
    'byteverify-classification.txt', 'byteverify.json', 'compile-iov_iter.log',
    'differential-summary.txt', 'differential-oracle.out.gz', 'differential.diff',
    'export-metadata-compare.txt', 'harness-object-hashes.txt',
    'integrated-object-provenance.txt', 'integrate-meta.txt', 'integrated-sections.txt',
    'interface-iov_iter-integrated.json', 'interface-iov_iter-standalone.json',
    'kernel-build.log', 'memory-ordering-review.txt',
    'oracle-and-pretranscription-hashes.txt', 'pretranscription-iov_iter.c.rs',
    'run_iov_iter_differential.sh', 'iov_iter_differential.c', 'upstream-iov_iter.c',
    'runtime/wave17a-boot-final.audit', 'runtime/wave17a-boot-final.log',
    'runtime/wave17a-stress-quick-runner.txt', 'runtime/wave17a-stress-quick.stress.log',
    'runtime/wave17a-stress-soak240-runner.txt', 'runtime/wave17a-stress-soak240.stress.log',
    'evidence-index.txt', 'evidence-hashes.txt'
]:
    check(os.path.exists(os.path.join(ED, fn)), f'evidence file present: {fn}')

failed = [x for x in checks if not x[0]]
for ok, label, detail in checks:
    print(('PASS' if ok else 'FAIL') + ' ' + label + (f' [{detail}]' if detail and not ok else ''))
print(f'\nwave17a_consistency checks={len(checks)} failures={len(failed)}')
raise SystemExit(1 if failed else 0)
