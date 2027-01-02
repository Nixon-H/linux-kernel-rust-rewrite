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

## Actionable queue

The first detail-enrichment pass was rate-limited by the public dashboard after 30 successful detail responses. A resumed incremental pass on 2027-01-02 enriched the first 250 upstream records with no errors or rate limits (126 C reproducers, 100 syz reproducers) and regenerated a 50-candidate actionable queue in `data/actionable_syzbot_candidates.json`. Candidates have not yet been reproduced locally. The initial seven highest-priority candidates were:

1. `WARNING: proc registration bug in ntfs_put_super` — kernel panic, C reproducer.
2. `general protection fault in __media_device_register` — null dereference/general protection fault, C and syz reproducers.
3. `general protection fault in utf8nlookup (2)` — null dereference/general protection fault, C and syz reproducers.
4. `memory leak in build_fu_desc` — memory leak, C and syz reproducers.
5. `memory leak in rds_sendmsg` — memory leak, C and syz reproducers.
6. `possible deadlock in ocfs2_evict_inode (3)` — deadlock, C reproducer.
7. `possible deadlock in wg_socket_clear_peer_endpoint_src` — deadlock, C reproducer.

These are **reported-open only**. None is yet reproduced, root-caused, confirmed applicable to Linux 7.3.7, or fixed by this project. Detail URLs, reproducer links, kernel configurations, crash reports, and cause-commit metadata are in `data/actionable_syzbot_candidates.json`.
