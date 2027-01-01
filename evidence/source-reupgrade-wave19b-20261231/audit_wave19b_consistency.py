#!/usr/bin/env python3
"""Wave-19b manifest/evidence consistency audit for mm/vma."""
import gzip
import hashlib
import json
import os
import re
import subprocess

REPO = '/home/nixon/linux-kernel-rust-rewrite'
TREE = '/home/nixon/kernel-build-env/tree'
BUILD = '/home/nixon/kernel-build-env/build'
ED = f'{REPO}/evidence/source-reupgrade-wave19b-20261231'
checks = []


def check(ok, label, detail=''):
    checks.append((bool(ok), label, str(detail)))


def sha(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


print('wave-19b manifest/consistency audit — mm/vma\n')
manifest = json.load(open(f'{REPO}/data/current-verified-manifest.json'))['artifacts']
obj_count = sum(1 for v in manifest if v.get('paradigm') == 'object-level-transcription')
src_count = sum(1 for v in manifest if v.get('paradigm') == 'source-level-rust')
byteexact = sum(1 for v in manifest if v.get('validation_level') == 'byte-exact-transcription')
genuine = sum(1 for v in manifest if v.get('tier') == 'source-level-genuine')
check(obj_count == 435, 'manifest paradigm object-level count is 435', obj_count)
check(src_count == 291, 'manifest paradigm source-level count is 291', src_count)
check(byteexact == 433, 'manifest byte-exact validation rows are 433', byteexact)
check(genuine == 274, 'manifest source-level-genuine tier rows are 274', genuine)

rows = [v for v in manifest if v.get('source_path') == 'mm/vma.c'
        and v.get('integrated_path') == 'mm/vma_rust.rs']
check(len(rows) == 1, 'vma exactly one integrated manifest row', len(rows))
root = f'{REPO}/kernel-rust/mm/vma.c.rs'
integrated_root = f'{TREE}/mm/vma_rust.rs'
components = [
    ('vma_abi.rs', 'cf65ab5e275e0b4f5dac166601aa8635dee4083d68fcc7941399a0a1f6db0c69'),
    ('vma_merge.rs', '5420b2384f7ca66aec5f1396903a3418158453234626c68af4fe0e4c4d9ff5c1'),
    ('vma_munmap.rs', '77deaff9aa52701265881a6d2bae369e531c487c1f434512004c4339d98be571'),
    ('vma_mmap.rs', 'f80c185474cf5d269c18ee87d15433995bcd5eeae229f759a12332e88bc9453e'),
]
if rows:
    row = rows[0]
    check(row.get('kind') == 'c_source', 'vma manifest kind c_source', row.get('kind'))
    check(row.get('paradigm') == 'source-level-rust',
          'vma manifest paradigm source-level-rust', row.get('paradigm'))
    check(row.get('tier') == 'source-level-genuine',
          'vma manifest tier source-level-genuine', row.get('tier'))
    check(row.get('tier_upgrade_date') == '2026-12-31',
          'vma tier upgrade date', row.get('tier_upgrade_date'))
    expected_validation = ('interface-oracle-match+differential-functional-verified+'
                           'memory-ordering-reviewed+population-boot+stress')
    check(row.get('validation_level') == expected_validation,
          'vma validation level exact', row.get('validation_level'))
    check(row.get('sha256') == sha(root) == 'ced241386adbc3107e9c8314706be07d8d18ae032dc72aa0a8fdc555e0ec7d5a',
          'vma manifest hash matches canonical crate root', sha(root))
    comp_rows = row.get('component_files', [])
    check(len(comp_rows) == 4, 'vma manifest has four component file rows', len(comp_rows))
    comp_map = {x.get('artifact_path'): x for x in comp_rows}
    for basename, expected_hash in components:
        ap = f'kernel-rust/mm/{basename}'
        cr = comp_map.get(ap, {})
        actual = sha(f'{REPO}/{ap}')
        check(cr.get('sha256') == actual == expected_hash,
              f'vma manifest component hash exact: {basename}', actual)
        check(cr.get('integrated_path') == f'mm/{basename}',
              f'vma component integrated path exact: {basename}', cr.get('integrated_path'))
        check(sha(f'{TREE}/mm/{basename}') == actual,
              f'vma migration-tree component byte identity: {basename}')
check(sha(integrated_root) == sha(root), 'vma migration-tree crate-root byte identity', sha(integrated_root))
check(not os.path.exists(f'{TREE}/mm/vma.c'),
      'vma pristine source deleted from migration tree')
check(sha(f'{ED}/pretranscription-vma.c.rs') ==
      'f4d05f54e388bd228896d4122eeff1dd4b5e4729ca8873a46aabe37228939f89',
      'pretranscription artifact hash preserved')
check(sha(f'{ED}/upstream-vma.c') ==
      sha('/home/nixon/kernel-build-env/pristine-7.3.7/mm/vma.c') ==
      '4d8607371a5792de940803a79029a7c73b6a8215c807f8968b674bd40ab4f7c2',
      'archived upstream copy matches pristine source')

objpath = f'{BUILD}/mm/vma_rust.o'
archived_integrated = f'{ED}/oracle-objects/vma-rust-integrated.o'
archived_standalone = f'{ED}/oracle-objects/vma-rust-standalone.o'
check(os.path.exists(objpath), 'vma integrated object exists', objpath)
check(sha(objpath) == sha(archived_integrated) ==
      'e7c7b04f21c73e9d3f826e04632157880cb72cc848163962d171b4147868bc04',
      'integrated object hash exact and archived', sha(objpath))
check(sha(archived_standalone) ==
      '7f36aa119d6c63c24d1bba76af0d6ca91fae7669cb392d6561d8d4761f654e96',
      'standalone localized object hash exact', sha(archived_standalone))
check(sha(f'{ED}/oracle-objects/vma-rust-standalone-unlocalized.o') ==
      'c93627959c6fc44ae1d3a7a88d55c60086d4002c7ed00c0f252d0c7d706e71df',
      'standalone unlocalized object hash exact')
check(sha(f'{ED}/oracle-objects/vma-oracle.o') ==
      '06e5485a0a41b88f715f4dbee27b3fd19129297765e158e011992df553f678bd',
      'oracle object hash exact')

all_sources = [root] + [f'{REPO}/kernel-rust/mm/{x[0]}' for x in components]
for src in all_sources:
    text = open(src).read()
    label = os.path.basename(src)
    check('rust_helper' not in text, f'{label} canonical source zero rust_helper references')
    check('include_bytes!' not in text and 'include_str!' not in text,
          f'{label} canonical source zero embedded binary/source payload macros')
    check('panic!' not in text and '.unwrap(' not in text and '.expect(' not in text,
          f'{label} canonical source zero panic/unwrap/expect lexical edges')
nm = subprocess.check_output(['nm', '-a', objpath], text=True)
check('rust_helper' not in nm, 'vma integrated object zero rust_helper references')
check('panic' not in nm.lower(), 'vma integrated object zero panic helper references')

locals_expected = [
    '__linear_anon_page_index', '__mmap_region', '__remove_shared_vm_struct',
    '__split_vma', 'anon_rmap_tree_post_update_vma', 'anon_rmap_tree_pre_update_vma',
    'can_vma_merge_left', 'can_vma_merge_right', 'check_split', 'commit_merge',
    'dup_anon_vma', 'is_mergeable_anon_vma', 'is_mergeable_vma', 'is_shared_maywrite',
    'mm_all_locks_mutex', 'needs_adjacent_anon_pgoff', 'propagate_sticky_flags',
    'reattach_vmas', 'reusable_anon_vma', 'security_vm_enough_memory_mm',
    'signal_pending', 'test_ti_thread_flag', 'unlink_file_vma_batch_process',
    'vm_unacct_memory', 'vma_add_pgoff', 'vma_close', 'vma_complete',
    'vma_end_write_all', 'vma_fs_can_writeback', 'vma_is_fork_child',
    'vma_is_shared_writable', 'vma_iter_next_rewind', 'vma_iter_store_overwrite',
    'vma_link', 'vma_link_file', 'vma_mark_detached', 'vma_modify', 'vma_next',
    'vma_prepare', 'vma_prev', 'vma_start_write', 'vms_complete_munmap_vmas',
    'vms_gather_munmap_vmas'
]
symbols = {}
for line in nm.splitlines():
    parts = line.split()
    if len(parts) >= 3:
        symbols[parts[2]] = parts[1]
for name in locals_expected:
    check(symbols.get(name) in ('t', 'd', 'b', 'r'),
          f'vma oracle-local binding lowercase: {name}', symbols.get(name))
list_path = f'{BUILD}/rust-localize/vma_rust.list'
check(os.path.exists(list_path), 'vma build localization list exists', list_path)
if os.path.exists(list_path):
    got = sorted(x.strip() for x in open(list_path) if x.strip())
    check(got == sorted(locals_expected), 'vma localization list covers exact 43 locals', len(got))
    check(sha(list_path) == sha(f'{ED}/localize.list') ==
          'd18f11c807237a4979f8a8935934761c9a7b975308fd9b9bfed93b243e98e754',
          'vma localization list hash exact and archived')

for fname in ('interface-vma-integrated.json', 'interface-vma-standalone.json'):
    iface = json.load(open(f'{ED}/{fname}'))
    check(iface.get('match') is True and not iface.get('shim_contamination')
          and not iface.get('missing_defined') and not iface.get('missing_undefined')
          and not iface.get('extra_undefined') and not iface.get('extra_defined_flagged')
          and not iface.get('extra_undefined_flagged') and not iface.get('binding_mismatches')
          and iface.get('pristine_defined_count') == 73 and iface.get('rust_defined_count') == 79,
          f'{fname} exact interface MATCH', iface)
for fname in ('verify-artifact-standalone.log', 'verify-artifact-integrated.log'):
    verify = open(f'{ED}/{fname}').read()
    check('undef: EXACT (62 syms)' in verify and 'VERDICT: PASS' in verify
          and 'panic gate: clean' in verify and 'weak syms: EXACT (1)' in verify,
          f'{fname} verify artifact PASS')
check(open(f'{ED}/compile-vma.rc').read().strip() == '0'
      and 'COMPILE CLEAN' in open(f'{ED}/compile-vma.log').read(),
      'standalone compile rc0 clean')
check(open(f'{ED}/kernel-build.rc').read().strip() == '0'
      and 'Kernel: arch/x86/boot/bzImage is ready  (#193)' in open(f'{ED}/kernel-build.log').read(),
      'integrated kernel build rc0 image #193')
check(open(f'{ED}/config-dependency-fix/build.rc').read().strip() == '0'
      and 'RUSTC     mm/vma_rust.o' in open(f'{ED}/config-dependency-fix/build.log').read(),
      'comment-only dependency repair rebuild rc0')
check(open(f'{ED}/config-dependency-fix/targeted-differential.rc').read().strip() == '0'
      and 'checks=72 failures=0' in open(f'{ED}/config-dependency-fix/targeted-differential.log').read(),
      'post-repair targeted differential rc0 72/0')
edge_lines = [x for x in open(f'{ED}/config-dependency-fix/depinfo-config-edges.txt').read().splitlines()
              if x.startswith('include/config/')]
check(len(edge_lines) == 17 and 'include/config/X86_USER_SHADOW_STACK' in edge_lines,
      'config dependency edge inventory records exact 17 wildcards', len(edge_lines))

recorded_hash = '5b65a005626d4db5f7f7d511163107938faa22dc4225d6284390f161baccb07d'
with gzip.open(f'{ED}/host-differential/differential-oracle.trace.gz', 'rb') as f:
    transcript = f.read()
check(hashlib.sha256(transcript).hexdigest() == recorded_hash,
      'compressed oracle trace decompresses to recorded hash', hashlib.sha256(transcript).hexdigest())
check(len(transcript.splitlines()) == 482 and len(transcript) == 9871,
      'differential trace is 482 lines and 9871 bytes', (len(transcript.splitlines()), len(transcript)))
check(open(f'{ED}/host-differential/differential.diff', 'rb').read() == b'',
      'differential diff is empty')
for fname in ('targeted-differential-standalone.log', 'targeted-differential-integrated.log'):
    logtext = open(f'{ED}/host-differential/{fname}').read()
    check('vma targeted differential: checks=72 failures=0' in logtext
          and '\nFAIL ' not in logtext,
          f'{fname} 72-check zero-failure result')
for fname in ('targeted-differential-standalone.rc', 'targeted-differential-integrated.rc'):
    check(open(f'{ED}/host-differential/{fname}').read().strip() == '0',
          f'{fname} is zero')
harness = open(f'{ED}/run_vma_targeted_differential.sh').read()
check('objcopy' in harness and 'oracle_unit_' in harness and 'rust_unit_' in harness
      and 'mktemp -d' in harness,
      'harness discloses disposable object-copy symbol exposure')
coverage = open(f'{ED}/host-coverage.txt').read()
for needle in ('72 checks', 'not claimed host-side', 'exact machine-code'):
    check(needle in coverage, f'host coverage states {needle}')

clayout = open(f'{ED}/layout/c-layout-values.txt').read()
private = open(f'{ED}/layout/private-layout-values.txt').read()
for needle in ('c_bit_vmg_just_expand=1088', 'c_bit_vp_skip_vma_uprobe=512',
               'c_bit_map_check_ksm_early=2816', 'c_const_read_implies_exec=4194304',
               'c_const_vm_flags_clear=64424509440'):
    check(needle in clayout, f'C layout probe records {needle}')
for needle in ('p_size_vmg=144', 'p_size_vms=128',
               'p_size_vp=72', 'p_size_map=360',
               'p_off_map_bool_bits=352', 'p_off_vmg_bool_bits=136'):
    check(needle in private, f'private layout probe records {needle}')
layout_doc = open(f'{ED}/layout-comparison.txt').read()
for needle in ('ma_state/vma_iterator size 88', 'READ_IMPLIES_EXEC=0x400000',
               'VM_FLAGS_CLEAR=0xf00000000', 'byte 136 bits 0..6'):
    check(needle in layout_doc, f'layout comparison covers {needle}')

ordering = open(f'{ED}/memory-ordering-review.txt').read()
for needle in ('LOCK-prefixed xaddl', 'do_raw_write_seqcount_begin/end',
               'VM_MAYBE_GUARD', 'reusable_anon_vma_exact',
               'non-LOCKed bts/btr', 'MT_FLAGS_LOCK_MASK=0x300',
               'uprobe hooks are no-ops', 'mt_on_stack',
               'include/config/UPROBES wildcard edge is'):
    check(needle in ordering, f'memory-ordering review covers {needle}')

byteverify = json.load(open(f'{ED}/byteverify.json'))['mm/vma']
check(byteverify.get('verdict') == 'FAIL' and byteverify.get('issues') == [
    'diff:.altinstr_replacement(20vs20)',
    'diff:.text(16350vs16485)',
    'reloc:183vs350'],
    'strict byteverify expected representation-only failure classes', byteverify)
representation = open(f'{ED}/representation-comparison.txt').read()
for needle in ('%rax', '%rcx', '45 of 74', '29 differing',
               'not control-flow-aware', 'vms_abort_munmap_vmas'):
    check(needle in representation, f'representation comparison covers {needle}')
zero = open(f'{ED}/zero-contamination.txt').read()
check('rust_helper: absent' in zero and 'panic=0 unwrap=0 expect=0' in zero
      and 'nm panic-case-insensitive occurrences=0' in zero,
      'zero-contamination report complete')
provenance = open(f'{ED}/integrated-object-provenance.txt').read()
check('standalone/integrated .text byte-identical=True' in provenance
      and 'raw nm undefined count=64 exact versus oracle' in provenance
      and 'verify_artifact PC32/PLT32/GOTPCREL undefined surface=62 exact' in provenance,
      'integrated provenance records text/interface identity')
for needle in ('config dependency SMP: True', 'config dependency PER_VMA_LOCK: True',
               'config dependency NUMA: True', 'config dependency USERFAULTFD: True',
               'config dependency UPROBES: True', 'config dependency TRANSPARENT_HUGEPAGE: True',
               'config dependency ANON_VMA_NAME: True', 'config dependency X86_USER_SHADOW_STACK: True'):
    check(needle in provenance, f'provenance records automatic edge {needle}')
check('integrated object sha256 unchanged=e7c7b04f21c73e9d3f826e04632157880cb72cc848163962d171b4147868bc04' in provenance,
      'provenance records byte-identical comment-only dependency repair')
link = open(f'{ED}/link-membership-evidence.txt').read()
for needle in ('mm/vma_rust.o', 'objcopy --localize-symbols=./rust-localize/vma_rust.list',
               'mm/vma_abi.rs', 'mm/vma_merge.rs', 'mm/vma_munmap.rs', 'mm/vma_mmap.rs'):
    check(needle in link, f'link membership evidence records {needle}')
cmd_text = open(f'{BUILD}/mm/.vma_rust.o.cmd').read()
for cfg in ('SMP', 'PER_VMA_LOCK', 'NUMA', 'KSM', 'USERFAULTFD', 'UPROBES',
            'TRANSPARENT_HUGEPAGE', 'ANON_VMA_NAME', 'X86_USER_SHADOW_STACK',
            'ARCH_PKEY_BITS', 'STACK_GROWSUP', 'BUG', 'LOCKDEP', 'DEBUG_VM',
            'HUGETLB_PAGE', 'MEM_SOFT_DIRTY', 'SHMEM'):
    check(f'include/config/{cfg}' in cmd_text, f'depinfo records include/config/{cfg} wildcard edge')

boot = open(f'{ED}/runtime/wave19b-boot-final.audit').read()
failure_line = next((line for line in boot.splitlines() if line.startswith('QEMU_FAILURE_PATTERNS ')), '')
failure_values = re.findall(r':(\d+)(?= |$)', failure_line)
failure_counts_zero = len(failure_values) == 8 and all(int(v) == 0 for v in failure_values)
check('top_level_ok_suites=88' in boot and 'kunit_pass=651' in boot
      and 'kunit_fail=0' in boot and 'kunit_skip=7' in boot and failure_counts_zero,
      'population boot canonical zero-failure KUnit population')
check(open(f'{ED}/runtime/wave19b-boot-final.rc').read().strip() == '0',
      'population boot driver rc0')
quick = open(f'{ED}/runtime/wave19b-stress-quick-runner.txt').read()
soak = open(f'{ED}/runtime/wave19b-stress-soak240-runner.txt').read()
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
soak_serial = open(f'{ED}/runtime/wave19b-stress-soak240.stress.log').read()
check('duration_s=240' in soak_serial, 'unshortened 240-second soak present')
check('elapsed_ms=240005' in soak_serial and 'errors=0' in soak_serial
      and 'STRESS_PASS mixedsoak' in soak_serial,
      'mixedsoak zero errors exact elapsed PASS')
for needle in ('mmap_ops=15093580', 'file_ops=1708324', 'syscall_ops=3839680',
               'forks=57864', 'pipes=2893'):
    check(needle in soak_serial, f'soak workload counter {needle}')

adjudication = open(f'{ED}/audit-adjudication.txt').read()
check('15,093,580 mmap operations' in adjudication and '1,708,324 file operations' in adjudication,
      'adjudication includes soak counters')
check('mprotect, and mremap in mmapchurn' in adjudication
      and 'No\ndedicated brk-pattern workload is claimed' in adjudication,
      'adjudication precisely distinguishes mmapchurn/mixedsoak workload coverage')
check('X86_USER_SHADOW_STACK disabled' in adjudication
      and 'PER_VMA_LOCK enabled' in adjudication
      and 'do not by themselves create an alternate-config' in adjudication,
      'adjudication records exact active config/dependency scope')

matrix = open(f'{REPO}/COMPLETION_MATRIX.md').read()
check('**274 integrated artifacts**' in matrix, 'completion matrix integrated count 274')
check('**431 integrated explicit byte-exact transcription artifacts**' in matrix,
      'completion matrix transcription count 431')
check('**435 object-level / 291 source-level**' in matrix,
      'completion matrix paradigm split updated')
check('Legacy tier-tagged rows in the repaired manifest: **275** (274 `source-level-genuine`' in matrix,
      'completion matrix legacy tier total updated')
check('Wave-19b evidence is archived' in matrix, 'completion matrix wave19b evidence sentence')
check('63 transcription-converted / 108 source-level' in matrix,
      'completion matrix historical row split correctly unchanged')
check('15,093,580 mmap operations' in matrix,
      'completion matrix wave19b soak mmap count')
log = open(f'{REPO}/IMPLEMENTATION_LOG.md').read()
check('Wave-19b source-level re-upgrade: `mm/vma`' in log,
      'implementation log wave19b section')
check('byte-identical 482-line/9,871-byte traces' in log,
      'implementation log differential result')
check('duration_s=240' in log and '15,093,580 mmap operations' in log,
      'implementation log soak result')
check('comment-only CONFIG_* dependency' in log and 'post-repair targeted differential remained 72/0' in log,
      'implementation log records comment-only dependency repair')

required_files = [
    'README.txt', 'audit-adjudication.txt', 'audit_wave19b_consistency.py',
    'byteverify-input.txt', 'byteverify.json', 'byteverify.log', 'byteverify.rc',
    'config-dependency-fix/build.log', 'config-dependency-fix/build.rc',
    'config-dependency-fix/targeted-differential.log', 'config-dependency-fix/targeted-differential.rc',
    'config-dependency-fix/depinfo-config-edges.txt', 'config-dependency-fix/source-object-hashes.txt',
    'callseq-oracle-rust.txt', 'callseq-pretranscription-rust.txt', 'compare_callseq.py',
    'compile-vma.log', 'compile-vma.rc', 'evidence-index.txt', 'evidence-hashes.txt',
    'host-coverage.txt', 'host-differential/README.txt',
    'host-differential/differential-oracle.trace.gz',
    'host-differential/differential-oracle.trace.sha256',
    'host-differential/differential-rust.trace.sha256',
    'host-differential/differential.diff',
    'host-differential/targeted-differential-integrated.log',
    'host-differential/targeted-differential-integrated.rc',
    'host-differential/targeted-differential-standalone.log',
    'host-differential/targeted-differential-standalone.rc',
    'integrate-meta.txt', 'integrated-object-and-image-hashes.txt',
    'integrated-object-provenance.txt', 'interface-vma-integrated.json',
    'interface-vma-integrated.rc', 'interface-vma-standalone.json',
    'interface-vma-standalone.rc', 'kernel-build.log', 'kernel-build.rc',
    'layout-comparison.txt', 'layout/c-layout-values.txt',
    'layout/private-layout-values.txt', 'layout/probe.c',
    'layout/rust-layout-values.txt', 'layout/rust_probe.rs',
    'link-membership-evidence.txt', 'localize.list', 'memory-ordering-review.txt',
    'objdump/vma-oracle.objdump', 'objdump/vma-rust-integrated.objdump',
    'objdump/vma-rust-standalone.objdump', 'oracle-and-pretranscription-hashes.txt',
    'oracle-objects/vma-oracle.o', 'oracle-objects/vma-rust-integrated.o',
    'oracle-objects/vma-rust-standalone-unlocalized.o', 'oracle-objects/vma-rust-standalone.o',
    'pretranscription-vma.c.rs', 'representation-comparison.txt',
    'run_vma_targeted_differential.sh', 'vma_targeted_differential.c',
    'runtime/wave19b-boot-driver.log', 'runtime/wave19b-boot-final.audit',
    'runtime/wave19b-boot-final.log', 'runtime/wave19b-boot-final.rc',
    'runtime/wave19b-runtime-meta.txt', 'runtime/wave19b-soak-driver.log',
    'runtime/wave19b-stress-driver.log', 'runtime/wave19b-stress-quick-runner.txt',
    'runtime/wave19b-stress-quick.log', 'runtime/wave19b-stress-quick.rc',
    'runtime/wave19b-stress-quick.stress.log',
    'runtime/wave19b-stress-soak240-runner.txt', 'runtime/wave19b-stress-soak240.log',
    'runtime/wave19b-stress-soak240.rc', 'runtime/wave19b-stress-soak240.stress.log',
    'undefined-symbols.txt', 'upstream-vma.c', 'verify-artifact-integrated.log',
    'verify-artifact-integrated.rc', 'verify-artifact-standalone.log',
    'verify-artifact-standalone.rc', 'zero-contamination.txt'
]
for fn in required_files:
    check(os.path.exists(os.path.join(ED, fn)), f'evidence file present: {fn}')

failed = [x for x in checks if not x[0]]
for ok, label, detail in checks:
    print(('PASS' if ok else 'FAIL') + ' ' + label + (f' [{detail}]' if detail and not ok else ''))
print(f'\nwave19b_consistency checks={len(checks)} failures={len(failed)}')
raise SystemExit(1 if failed else 0)
