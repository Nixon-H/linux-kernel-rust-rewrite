# Bug Database

## Inventory model

The project maintains separate inventories rather than treating every public report as outstanding work:

- **Historical defects:** published kernel CVEs already fixed upstream, useful for regression analysis and migration-risk prioritisation.
- **Outstanding defects:** currently open public syzbot reports requiring reproduction and triage.
- **Newly discovered defects:** findings from future local static analysis, testing, and fuzzing. None are claimed yet.

## Initial snapshot

- Machine-readable snapshot: `data/bug_inventory.jsonl.gz`
- Summary snapshot: `data/bug_inventory_summary.json`
- Syzbot snapshot: `data/syzbot_upstream.json`
- Detail-enrichment seed: `data/syzbot_detail_seed.json`
- Actionable candidate queue: `data/actionable_syzbot_candidates.json`

Initial indexed totals:

| Inventory | Records | Interpretation |
| --- | ---: | --- |
| Historical defects | 20,629 | Published kernel CVE records marked upstream-fixed/published |
| Outstanding defects | 1,560 | Public upstream syzbot reports at retrieval time |
| Total deduplicated records | 22,189 | Requires continued triage; not a count of unfixed Linux bugs |

## Category counts across the combined inventory

Important categories include 2,353 use-after-free records, 1,733 out-of-bounds records, 699 reference-counting records, 628 memory-corruption records, 553 data-race records, 554 locking records, 771 deadlock records, 961 memory-leak records, and 569 uninitialised-memory records. Classification is keyword-assisted and must not be treated as root-cause truth.

## Triage rules

- Do not apply historical patches blindly.
- Confirm whether a report is fixed, obsolete, invalid, duplicated, configuration-specific, or applicable to the pinned baseline.
- Prefer syzbot entries with reproducers and clear affected commits.
- Record report URL, identifier, subsystem, affected versions/commits, severity, reproduction evidence, upstream status, proposed correction, and verification evidence.
- Never publish embargoed or restricted vulnerability details.

## Initial actionable queue

The first detail-enrichment pass was rate-limited by the public dashboard after 30 successful detail responses. Within that seed, 13 records have syz or C reproducer links and are queued for triage. The seven highest-priority candidates are:

1. `WARNING: proc registration bug in ntfs_put_super` — kernel panic, C reproducer.
2. `general protection fault in __media_device_register` — null dereference/general protection fault, C and syz reproducers.
3. `general protection fault in utf8nlookup (2)` — null dereference/general protection fault, C and syz reproducers.
4. `memory leak in build_fu_desc` — memory leak, C and syz reproducers.
5. `memory leak in rds_sendmsg` — memory leak, C and syz reproducers.
6. `possible deadlock in ocfs2_evict_inode (3)` — deadlock, C reproducer.
7. `possible deadlock in wg_socket_clear_peer_endpoint_src` — deadlock, C reproducer.

These are **reported-open only**. Detail URLs, reproducer links, kernel configurations, crash reports, and cause-commit metadata are in `data/actionable_syzbot_candidates.json`; per-defect dispositions are in `data/defect_dispositions.json`.

## 2026-12-04 — em28xx media-device fault-injection disposition

`syzbot-8769efb8c3d52870334c` (`general protection fault in __media_device_register`) has an established candidate root cause in Linux 7.3.7: `em28xx_media_device_init()` can fail to allocate `dev->media_dev`, the caller intentionally ignores that optional-media-controller failure, and probe later calls `media_device_register(dev->media_dev)` unconditionally.

Project patch: `kernel-integration/fixes/0001-media-em28xx-null-media-device.patch`.

Validation status: targeted positive/negative-control verification passed in QEMU. With the test-only allocation-failure fixture applied, the unpatched kernel oopsed in `__media_device_register` (`data/validation/em28xx/unpatched-positive-control.txt`), while the patched kernel completed repeated em28xx probe cycles without an oops (`data/validation/em28xx/patched-negative-control.txt`). The exact syzbot `nth=22` reproducer did **not** reproduce in this Linux 7.3.7/QEMU/raw-gadget environment, so exact reproduction remains inconclusive rather than falsely claimed.

The ntfs and utf8 candidates remain artifact-collected/root-cause-not-established.

## 2026-12-04 — ntfs proc-registration disposition

`syzbot-d7aeb9ab7b1cc022914e` was reproduced in QEMU on Linux 7.3.7. Root cause: `ntfs_create_procdir()` ignores `proc_create_data()` failure, leaving `sbi->procdir` set even when `label` was not created; unmount then removes the missing entry. `kernel-integration/fixes/0002-ntfs3-proc-entry-creation-failure.patch` handles partial creation failure. Positive and patched negative controls are recorded under `data/validation/ntfs/`.

## 2026-12-04 — utf8nlookup disposition

`syzbot-68178aa1e39c8606392e` was reproduced in QEMU on Linux 7.3.7. Root cause: runtime tune-superblock ioctl can enable ext4 CASEFOLD without initializing `sb->s_encoding`; later casefolded lookup passes NULL into `utf8_casefold()`/`utf8nlookup()`. `kernel-integration/fixes/0003-ext4-reject-runtime-casefold.patch` rejects runtime CASEFOLD enablement, matching the public linux-fsdevel v4 design. Positive and patched negative controls are under `data/validation/utf8/`.

## 2026-12-04 — UAC2 build_fu_desc disposition

`syzbot-da5ce3f4a00c8cbe0d4e` (`memory leak in build_fu_desc`) has an established root-cause mechanism in Linux 7.3.7: `f_uac2` uses shared mutable static descriptor/string state, configfs permits multiple UAC2 function instances, and a second successful bind overwrites global feature-unit descriptor pointers while the first instance remains active. Reverse-order unbind can therefore orphan the first instance allocations. kmemleak reporting of the resulting objects is conservative and nondeterministic in this QEMU environment, so exact syzbot kmemleak reproduction remains inconclusive and is not claimed as reliable.

Project patch: `kernel-integration/fixes/0004-usb-gadget-uac2-single-instance.patch`. This is a conservative singleton guard rather than a complete per-instance refactor.

Positive-control evidence: the unpatched kernel accepted two linked UAC2 instances and completed repeated bind/unbind cycles (`data/validation/uac2/unpatched-multi-instance.log`); static source analysis establishes the resulting global-pointer overwrite. Patched negative-control evidence: the second UAC2 instance was rejected with `EBUSY`, while a fresh single-instance gadget still bound and unbound successfully (`data/validation/uac2/patched-multi-instance.txt`). Detailed status is in `data/defect_dispositions.json`.

## 2026-12-04 — KASAN sized_strscpy instrumentation disposition

Project sanitizer testing exposed a real instrumentation gap in Linux 7.3.7: `kasan_strings` failed because x86 `load_unaligned_zeropad()` is inline assembly invisible to compiler KASAN instrumentation, so `sized_strscpy()` did not report when the first source byte was unreadable. `kernel-integration/fixes/0005-kasan-strscpy-first-byte-check.patch` adds a first-byte-only check in the word-at-a-time loop, preserving intentional overread tolerance. Patched QEMU evidence: `kasan: pass:63 fail:0 skip:13 total:76` (`data/validation/kasan/strscpy-fix.txt`). No upstream submission/review is claimed.

## 2026-12-04 — update_super_work workqueue-lockup disposition

`syzbot-97fde463a8ffb9e839d2` was reproduced in bounded x86_64 QEMU on Linux 7.3.7: repeated `BUG: workqueue lockup` diagnostics appeared with `update_super_work` in flight (`data/validation/update-super/reproduced.txt`). The reproduction mechanism intentionally starves CPU0 with a pinned long-running `SCHED_FIFO` userspace thread while ext4 superblock update work waits on buffer I/O.

No project fix is implemented. The warning is a true report of the induced workqueue stall, and upstream workqueue maintainer feedback on the proposed suppression patch states: “Workqueue did lock up tho? This is one of the conditions that the mechanism is intended to warn about.” Treating this as a false positive and suppressing it would reduce watchdog coverage without an established kernel defect. Detailed evidence and limitations are in `data/defect_dispositions.json`.

## 2026-12-04 — JFS dbDiscardAG disposition

`syzbot-29eda1328acf6cf2dbfb` was reproduced in QEMU on Linux 7.3.7. Root cause: `dbMount()` trusted on-disk `dn_agfree` values. A crafted `-1` free count makes `max_ranges + 1` wrap to zero in `dbDiscardAG()`, producing a zero-sized allocation followed by a write through `ZERO_SIZE_PTR`. `kernel-integration/fixes/0006-jfs-validate-agfree.patch` rejects negative or oversized active allocation-group free counts at mount. Positive control: unpatched kernel faulted in `dbDiscardAG` (`data/validation/jfs-dbdiscard/unpatched-positive-control.txt`). Patched control: corrupted filesystem is rejected with `EINVAL` before `FITRIM`, with no oops (`data/validation/jfs-dbdiscard/patched-negative-control.txt`). No upstream submission/review is claimed.

## 2026-12-04 — RDS zerocopy memory-leak reproduction and fix validation

`syzbot-b3f058b8e3b0d80d5bfb` (`memory leak in rds_sendmsg`) was reproduced on Linux 7.3.7 x86_64 QEMU using a lifecycle-faithful targeted reproducer. The unpatched diagnostic kernel repeatedly hit completion-after-`SOCK_DEAD`; kmemleak then reported an unreferenced 64-byte object allocated through `rds_message_copy_from_user`/`rds_sendmsg`, with repeated list pointers and cookie `0x42` matching the public syzbot object dump. Evidence: `data/validation/rds/unpatched-positive-control.txt` and `data/validation/rds/unpatched-positive-kmemleak.txt`.

Root cause: `rds_release()` purges `rs_zcookie_queue` once, but a zerocopy message can already be removed from `rs_send_queue` while its final reference is still held by xmit/ack processing. If that final `rds_message` purge happens after the one-time queue purge, `rds_rm_zerocopy_callback()` appends a completion to the dead socket queue. It cannot be consumed or purged afterward and becomes unreachable when the final socket reference is dropped.

Project patch: `kernel-integration/fixes/0007-rds-zcopy-dead-socket.patch`, which drops zerocopy completions that arrive after `SOCK_DEAD` instead of queueing them. Patched diagnostic build #46 repeatedly exercised that branch and produced an empty kmemleak dump; exact patched build #47, without diagnostic instrumentation, also completed the regression harness with an empty kmemleak dump. Evidence: `data/validation/rds/patched-negative-control.txt` and `data/validation/rds/patched-exact-negative-control.txt`.

This is verified in the project QEMU environment, not upstream-reviewed. The targeted reproducer is lifecycle-faithful rather than byte-for-byte execution of the generated syzkaller program.


## 2026-12-04 — ocfs2_evict_inode deadlock applicability disposition

`syzbot-00969d07ff718daa64c0` (`possible deadlock in ocfs2_evict_inode (3)`) is dispositioned as **not applicable to the pinned Linux 7.3.7 baseline**. The reported lockdep chain depends on `osb->journal_shutdown_sem`, introduced by cause commit `f277230d002d03ed98b814b735f9d3d01b42020a`; that semaphore and the corresponding `ocfs2_clear_inode()` critical section are absent from the pinned source. Public artifacts are preserved under `data/reproducibility/ocfs2_evict_inode/`. No QEMU reproduction or fix is claimed. This does not disposition the older journal-shutdown race that the absent cause commit was intended to solve.

## 2026-12-04 — WireGuard/macvtap lock inversion reproduced and fixed

`syzbot-fc3b1b923a16043b9d3c` (`possible deadlock in wg_socket_clear_peer_endpoint_src`) was reproduced on unpatched Linux 7.3.7 build #48 in QEMU. Lockdep reported `SOFTIRQ-safe -> SOFTIRQ-unsafe lock order detected` when `tap_sock_destruct()` attempted to acquire tap `consumer_lock` while WireGuard transmit held `peer->endpoint_lock`. Root cause and upstream remediation were established as upstream commit `b0d3ff0f5a22f6cbe8816815809b2ac6ceac00a1` (`tap: do not take consumer_lock in tap_sock_destruct()`). Project patch `kernel-integration/fixes/0008-tap-destruct-lockless.patch` drains the destructor-only ring locklessly. The same QEMU reproducer on patched build #49 completed without the warning. Evidence: `data/validation/wg-lockdep/unpatched-positive-control.txt` and `data/validation/wg-lockdep/patched-negative-control.txt`. The reproduction demonstrates the lock-order warning, not a full hang; no independent upstream submission is claimed.

## 2026-12-04 — JFS rmdir link-count warning reproduced and fixed

`syzbot-9c3df8acb6283d0cf12d` (`WARNING in jfs_rmdir (2)`) was reproduced on unpatched Linux 7.3.7 in QEMU. The exact public reproducer builds a corrupted JFS image whose root directory contains two subdirectories while its recorded link count is only 1. `jfs_rmdir()` decremented that impossible count after the first removal and hit the `drop_nlink()` warning on the second. Project patch `kernel-integration/fixes/0009-jfs-rmdir-validate-parent-nlink.patch` now rejects the operation with `EIO` before mutation when the parent link count is below the consistent minimum of 3. Patched build #50 logged the corruption and completed without the warning. Evidence: `data/validation/jfs-rmdir/unpatched-positive-control.txt` and `data/validation/jfs-rmdir/patched-negative-control.txt`. The patch is project-authored; no upstream review/submission or full xfstests coverage is claimed.

## 2026-12-04 — NTFS3/iomap folio-state warning reproduced and fixed

`syzbot-daa4cd155cd8696efe4f` (`WARNING in iomap_release_folio`) was reproduced on Linux 7.3.7 in QEMU. The exact public reproducer races `PROT_NONE` changes with sub-folio buffered writes, reads beyond initialized data, `fadvise(DONTNEED)`, and truncation on a 512-byte-cluster NTFS3 filesystem. The unpatched kernel warned in `ifs_free()` because `ntfs_read_folio()` marked a whole folio uptodate without updating iomap's per-block state. Project patch `kernel-integration/fixes/0010-ntfs3-read-folio-iomap-uptodate.patch` uses `iomap_folio_mark_uptodate()` in that read fast path. Three patched QEMU repetitions completed without the warning while continuing to exercise hundreds of race faults per run. Evidence: `data/validation/iomap/unpatched-positive-control.txt` and `data/validation/iomap/patched-negative-control*.txt`. The fix is project-authored; no upstream review, compressed-file validation, or full NTFS3 xfstests coverage is claimed.

## 2026-12-05 — F2FS dirty-quota accounting disposition

`syzbot-467d56faa7809a907f05` (`kernel BUG in f2fs_put_super`) was reproduced in QEMU on Linux 7.3.7 using a Rust-only controlled-race reproducer preserving the public crafted image, mount options, exact write payload, and `Q_QUOTAON_GRP` operation. The unpatched kernel emitted `F2FS_DIRTY_QDATA` count `1` and hit `kernel BUG` in `f2fs_put_super()` (`data/validation/f2fs-put-super/unpatched-positive-rust.txt`).

Root cause: quota activation can race dirtying after `f2fs_quota_on()` flushes the file but before `S_NOQUOTA` is set, so increment and decrement paths disagree about whether a dirty folio is represented in `F2FS_DIRTY_QDATA`. `kernel-integration/fixes/0011-f2fs-qdata-transition-accounting.patch` reconciles per-inode qdata contributions during transitions. Patched build #58 completed all 30 raced iterations without mismatch or BUG (`data/validation/f2fs-put-super/patched-negative-control.txt`). The patch is adapted from a public upstream-submitted candidate; upstream review/acceptance is not claimed.
