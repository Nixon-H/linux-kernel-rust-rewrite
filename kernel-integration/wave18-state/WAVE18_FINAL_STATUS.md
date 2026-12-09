# Wave 18 final status — 2026-12-09

## Coverage
- C sources in tree: 33,618 (the requested "37k" has no corresponding file set here).
- Rust drafts: 33,618 / 33,618 (every C file has a draft; none deleted).
- No assembly was ported; assembly remains untouched.

## Integration / verification
- The integrated tree builds and boots: `bz=0 mod=0`, boot verdict
  `COMPLETE=1 PANIC=0` (marker path).
- Verification is capped by this kernel configuration:
  `gate_built_ok` = 140 built Rust objects; strict vmlinux-linked `gate_ok` = 104.
  The buildable candidate queue is exhausted for this config.

## 1:1 fidelity
- Fixed and compile-verified: EVENT_TYPE_EXTINT, ACPI rsmemory ABI,
  krb5_enctype layout, asymmetric signature structs, drm_bridge offsets,
  i915 lfence barrier, thermal debug gating, utstring ACPI_WARNING path,
  bitmap_alloc direct kmalloc path, rtc_ktime_to_tm negative domain,
  root-device-test (real KUnit port, suite symbols verified), and the systemic
  13-file spurious-initcall defect (nm-verified absent from vmlinux).
- xfrm_state: `xfrm_get_acqseq` implemented and exported (rc=0); the other 65
  listed names need unbound xfrm registry/netlink internals.
- Hard blocker: i915 intel_dpll_mgr / intel_cx0_phy. `struct intel_dpll_funcs`
  is defined only inside the C file, so no generated bindings can express it;
  enriched bindings were proven generable but not integrable because build trees
  are sourced from kernel2c.
- `net/ieee802154/trace.c`: tracepoint definition generation has no Rust surface.
- Raw regex worklist was 8,250 files/87,866 names; filtering to externally
  visible functions gives 5,728; filtering to x86-config files that compile
  gives 3 files (~49 real functions, the i915 blocker above).

## Repair evidence
- Free-model full-file rewrites: 57/1,600 accepted.
- Function-focused (muse): 0/25 accepted.
- Function-focused strict (SubQ savant): 0/10 accepted.
- Second guarded wave: 7/600 accepted; all failures auto-restored.
- Aggregate: 64/2,200 accepted (~2.9%). No draft lost; every failure restored.

## Safety
- GitHub branch `zcode/drafts-wave18` at `1713153`: full draft archive in 7
  chunks (<100 MB each), all ledgers, both audit reports, worklists, and repair
  verification ledgers. Credentials excluded.
- Local VM copy `kernel2` also intact; local clone of the GitHub repo was removed
  after a verified push to free 27 GB of disk.

## Honest conclusion
Drafting coverage is complete for this tree, the kernel builds and boots, and
the audited divergences are fixed. Full 1:1 repair of the remaining out-of-scope
names and uncapped verification are not achievable with this tree and provider
capacity; the i915 DPLL blocker requires a header/vtable refactor or a
DRM-enabled kernel2-sourced build tree.
