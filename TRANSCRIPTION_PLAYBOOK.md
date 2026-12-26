# Transcription Playbook — object-verified C-to-Rust migration

This is the binding discipline for every migration batch. It encodes hard-won
verification lessons. Follow it exactly; do not improvise.

## Environment

- Build tree: `/home/nixon/kernel-build-env/tree` (Linux 7.3.7, working copy)
- Build output: `/home/nixon/kernel-build-env/build` — ALWAYS `make O=...`
- Pristine source for reference: `/home/nixon/kernel-build-env/pristine-7.3.7`
- `source /home/nixon/kernel-build-env/local-scripts/env.sh` before any build
  (pins RUSTUP_TOOLCHAIN=1.100.1). Verify: `rustc --version` must say 1.100.1.
- NEVER edit control files (Makefile/Kconfig) as part of artifact authoring.
  Integration wiring is done centrally after verification.

## Compile verification without wiring

kbuild has a generic pattern rule: `make O=<build> <dir>/<name>_rust.o` compiles
ANY `.rs` file without Makefile references. Write your artifact as
`<dir>/<name>_rust.rs` in the tree and compile that target. The Makefile
wiring happens centrally later.

## The object-verification method

The pristine object `<name>.o` already exists in the build output (compiled
from C). Your Rust object is compared against it. Gates, ALL mandatory:

1. **Export parity**: `nm <obj> | grep __export` — symbol-for-symbol exact.
   Missing or extra exports are defects. Note: functions in the same
   composite object (check the Makefile for `composite-y` groupings) do NOT
   need EXPORT_SYMBOL for cross-file references within builtin linkage —
   check the pristine object, never assume.
2. **Zero rustc warnings** — recompile after `touch` and count `^warning`.
3. **Zero panic/unwrap machinery** — `objdump -r` must not reference
   panic_const_* or unwrap. Use wrapping_add/sub/mul for ALL unsigned
   arithmetic that rustc cannot prove in-range (loop counters, length math,
   index arithmetic). C unsigned arithmetic wraps; rustc panics. This is the
   most common first-compile defect.
4. **Undefined symbols parity** — `diff <(nm -u pristine | sort) <(nm -u rust
   | sort)`. Accepted variance: memcpy/memmove/memset residual externs (LLVM
   lowering difference — rustc inlines what clang externs; document it).
   Everything else must match exactly. Rust-to-Rust consumables (already
   migrated exports like crypto_register_alg) must appear as undefineds in
   BOTH objects identically.
5. **rodata/data byte-exactness** for tables and type statics:
   objcopy -O binary --only-section=.rodata both objects and compare the
   regions at each symbol's address (use nm for addresses, readelf -S for
   section offsets). Tables must be byte-identical.
6. **modinfo byte-exactness** — objcopy --only-section=.modinfo and cmp.
   MUST be a single concatenated static — rustc does not guarantee ordering
   of multiple statics in one section. Extract the exact bytes from the
   pristine object with objcopy and embed them; verify with cmp.
7. **Key composition instruction-level checks** — disassemble both objects
   for load-bearing functions (objdump -d --disassemble=<fn>) and compare
   critical immediates/offsets: struct offsets, flag constants, allocation
   sizes. Register allocation/frame layout variance is acceptable; semantic
   immediates must match.

## Layout probing

Never guess struct layouts. Two methods:
- Read the actual header definitions (include/) — primary source.
- Probe with a compile: write a probe.c storing `sizeof`/`offsetof` results
  as volatile constants, compile with the exact kbuild flags (get them with
  `make O=<build> V=1 <target>`), read immediates from objdump. The compile
  MUST run with cwd=<build output dir> because kbuild uses `-I./include`
  relative paths.
- Object algebra: pristine disassembly offsets ARE ground truth —
  `mov 0x18(%rdi)` tells you the member offset directly. This is the most
  reliable method and often the fastest.

## Critical banked lessons — do not relearn the hard way

- **FIXES AT PARTS LEVEL**: if you assemble the artifact by concatenating
  part files, ALL fixes go into the parts, then reassemble. Editing the
  assembled file then reassembling silently loses fixes.
- Flag constants: validate against object immediates IN THE EXACT FUNCTION
  using them. CRYPTO_TFM_NEED_KEY=0x1 not 0x100 — a real divergence class
  caught in closed work.
- static keys are DATA symbols not functions: static_branch_likely compiles
  to a 4-byte load + signed test (positive=enabled); enable is movl $1.
  `.data..ro_after_init` section for __ro_after_init keys.
- initcallN sections: PREL32 emission `.long label - .` (4 bytes) via
  core::arch::global_asm!, NOT .quad. subsys_initcall = level 4.
- Config gates: check build/.config FIRST. If a file or family is
  config-disabled, upstream compiles it out entirely — transcribe it as
  private unreferenced functions (rustc dead-code eliminates identically)
  or document; NEVER emit no_mangle/pub/export for config-gated-off code.
- fips_enabled is compile-time 0 (CONFIG_CRYPTO_FIPS unset).
- WARN_ON_ONCE in this config emits no extern machinery; the condition still
  evaluates when its value is used in control flow.
- kernel_fpu_begin() = kernel_fpu_begin_mask(0x2) extern call on x86_64.
- Unaligned access: get/put_unaligned_le32/64 are plain unaligned
  loads/stores on x86 (no byte shuffle — LE host).
- crypto_xor/xor_cpy: constant-size call sites (AES_BLOCK_SIZE literals)
  compile the wordwise u64 path inline; variable-size call sites invoke the
  4-arity extern __crypto_xor(dst, src1, src2, size) — for plain xor with
  dst as src1. c_uint size parameter.
- Big kernels constants: GFP_KERNEL=0xcc0, GFP_ATOMIC=0x820,
  __GFP_ZERO=0x100 (0xdc0 = KERNEL|ZERO), EINVAL=22, EBADMSG=74, EOVERFLOW=75.
- le128 memory order is { b@0, a@8 } — getting this wrong silently corrupts
  every computation.
- cpu_to_be/le32/64 are identity or bswap on x86 LE; .to_be()/.to_le() in
  Rust compile identically.
- **A green build proves nothing about which objects linked.** After any
  Makefile sed, grep-verify the control file content.
- Never `rm` before `cp` in one shell line when preserving prestates.
- Probe output parsing: concatenated digit strings — validate plausibility.

## What to transcribe

EXACT upstream semantics: control flow, error paths, memory ordering,
wrapping arithmetic, sign, widths. Not idiomatic Rust — a faithful port.
`unsafe extern "C"` for exported symbols with #[no_mangle], exact C names.
Static inline helpers become #[inline(always)] unsafe fns. noinline upstream
becomes #[inline(never)]. Compile-time-false branches are still transcribed
(their dead-branch elimination must match upstream's).

The artifact header comment documents: source file, batch id, config gates,
object-verified compositions discovered. Keep it compact — evidence lives in
the commit, not the source comments.
- **MODINFO statics: `#[used]` + `#[link_section]`, NEVER `#[no_mangle]`** —
  no_mangle exports a global `MODINFO` symbol that collides across objects at
  vmlinux link (`multiple definition of MODINFO`); but removing it without
  `#[used]` lets rustc dead-eliminate the static entirely (empty .modinfo).
  The correct emission is exactly `#[used] #[link_section=".modinfo"]`.
  Same class: generic static names (`alg` etc.) must stay local.
  CRITICAL: rustc emits #[used] statics with external linkage, mangled by
  crate name — and the crate name is the FILE name. Two objects built from
  same-named files (e.g. lib/crypto/aes_rust.rs and crypto/aes_rust.rs)
  collide EVEN MANGLED (`aes_rust::MODINFO`). Static names must therefore be
  unique per same-named crate pair — prefix with the module role. Symbol
  names are not upstream verification surface (upstream statics are
  file-local invisible); section bytes are.
- **EXPORT_SYMBOL vs EXPORT_SYMBOL_GPL emit different .export_symbol
  content**: GPL exports carry an inline `GPL\0` license string at entry+0;
  plain exports have a zero first quad. Entry stride 16 with sym reloc at
  +8. Check pristine bytes — never assume GPL. Export-shim files replicate
  the section with one global_asm unit in pristine order plus the
  .discard.addressable section in reverse order with UNIQUE_ID numbers.
- **Series entries must be BARE filenames** (`0245-foo.patch`), never full
  paths — the reconstruction audit resolves them relative to the patches
  directory; a full-path entry makes the patch "missing" and cascades into
  false deletions-still-present errors. Same for manifest patch_series.
- **DECOMPRESSOR DUAL-USE CONSTRAINT**: lib/decompress_un*.c files are
  textually #included by arch/x86/boot/compressed/misc.c for the preboot
  STATIC environment. They can NEVER be deleted. The correct treatment:
  migrate the kernel-side object to Rust (Makefile wires _rust.o), keep
  the pristine C file in-tree as an explicit_c_boundary_files entry.
  The preboot static instance is a separate compilation unit by upstream
  design — honest boundary documentation, not a C dependency of the
  kernel-side implementation.
- **kmalloc size-class dispatch**: compile-time-constant small allocations
  (<=8K power-of-2-ish) compile to __kmalloc_cache_noprof with a cache
  pointer loaded at a size-class-specific offset into kmalloc_caches +
  GFP 0xcc0; large/variable allocations go to __kmalloc_large_noprof with
  GFP 0x40c0. Object-verify which per call site — do not assume.
- **POST-INTEGRATION ARTIFACT MUTATIONS**: artifacts must not change after
  integration without re-verification + manifest hash update — the audit
  compares canonical hashes and ANY drift fails the batch. Improvements
  (like adding .discard.addressable fidelity) are welcome but must flow
  through the integration pipeline, not silent rewrites.
- **.discard.addressable**: upstream EXPORT_SYMBOL emits __ADDRESSABLE
  anti-elimination scaffolding in reverse export order with UNIQUE_ID
  numbers. Byte-exact fidelity requires emitting it in one ordered
  global_asm block.
- **ARTIFACT FREEZE AT REPORT**: once a file is reported complete it is
  frozen. Post-report fidelity improvements require parent coordination —
  unilateral post-integration rewrites corrupt the audit hash chain even
  when strictly beneficial. Parent verifies improvements and re-hashes
  through the integration pipeline.
- **DISK-FULL COPY TRUNCATION**: verify-apply tests must copy only the
  affected paths, never full-tree copies — a 1.8GB cp on a full disk
  silently truncates and produces phantom patch-application failures.
  Check df before any reconstruction/copy step; the audit needs ~2.5GB
  headroom.
- **pr_err/pr_warn/pr_info carry KERN_SOH prefixes**: "\x01" + level digit
  ('3' err, '4' warn, '6' info, '7' debug) prepended to the format string.
  printk/pr_* string pools will mismatch pristine byte-content without them.
  _printk direct calls with raw strings (no level) have no prefix.
- **rcu_read_lock/unlock are inline preempt-count compositions** in this
  config: lock = incq %gs:__preempt_count only; unlock = decq + zero-test +
  preempt_schedule_thunk slow path. Never declare them as extern fns —
  they don't exist as symbols in vmlinux.
- **LIST_HEAD statics**: self-referential quad pairs in .data — emit via
  global_asm (.quad sym / .quad sym, balign 16), never zeroed Rust statics.
- **CONFIG_BUG is NOT SET in this kernel**: WARN/WARN_ON/BUG compile out
  entirely — no ud2, no exception tables, no printk, NOTHING. Only the
  surrounding non-WARN control flow survives (e.g. bad_io_access keeps only
  its counter decrement). Never transcribe WARN bodies as calls.

## HARD RULE — wiring is central-only, no exceptions
Subagents must NEVER edit Makefiles, NEVER delete C files, NEVER add
CFLAGS lines. Three violations occurred in wave 4 (qrwlock defective +
self-wired; init-mm/folio-compat dash-names mangled in Makefile;
timeconv/timecounter defective + self-wired + C deleted). Every violation
was caught by independent integration verification — but only because the
parent sweeps wiring against the manifest before every closure.
- **Sweep command class**: compare live Makefile `_rust.o` entries against
  the manifest artifact set before EVERY build closure; investigate any
  wired object not in the verified set or the current batch.
- **Dash-named files keep their dashes**: init-mm.c -> init-mm_rust.rs /
  init-mm_rust.o. Never rename dashes to underscores — the object name in
  the Makefile must match a file that exists.
- **Artifact rejection is normal**: qrwlock (rust_helper_* wrappers),
  timeconv/timecounter (panics) rejected at integration. Rejected artifacts
  go back for retranscription; they are not fixed ad hoc at integration.
- **Tree freeze during closure**: no wiring changes between build start
  and boot completion — mid-build wiring caused the stale-object trap twice.
- **NEVER emit rust_helper_* externs**: those belong to the upstream
  Rust-for-Linux framework which does not exist in this kernel. Every
  primitive (spin_lock_init, atomic ops, cpu_relax, in_interrupt) must be
  transcribed as its exact inline composition or as the real kernel extern
  the pristine object references. Presence of any rust_helper_* undefined
  = automatic rejection (caught in qrwlock, mmzone, and others).
- **The reconstruction reads manifest["patch_series"], NOT the series file**:
  both must be updated at every batch closure. A series-only update produces
  a reconstruction missing the batch entirely — the control-hash failures
  then mislead you into suspecting the patch. Symptom-key: control mismatches
  on exactly the batch's Makefiles + "C sources still present" despite a
  verified patch = missing manifest patch_series entry.

## STEP ZERO — mandatory pre-flight manifest check before ANY transcription
Before transcribing ANY file, check the manifest: is source_path already in
artifacts or deleted_c_sources? If yes — STOP. The file is already migrated.
rcu/sync.c was redundantly re-transcribed in wave 5 (the SECOND recurrence
of this failure class), and the redundant copy overwrote the canonical repo
artifact — recovered only because git history held the verified bytes.
The batch-0202-era files (msync, mmzone, interval_tree, vma_init, init-mm,
page_frag, qrwlock, timeconv, timecounter, task_work, rcu/sync) are the
usual collision set. Check first. Transcribe second.

## CONFIG_MULTIUSER is NOT SET — capability checks are constant-true
capable/ns_capable/ns_capable_noaudit/capable_noaudit and the has_* family
are all `static inline return true` when CONFIG_MULTIUSER is unset. Every
`capable(...) &&` or `if (!capable(...))` composition constant-folds: calls
evaporate entirely. Object-verified in nscommon: may_see_all_namespaces
collapses to the bare init_pid_ns comparison (cmp+sete+ret). Same class as
CONFIG_BUG-unset WARN evaporation — check capability usage against this.

## CONFIG_PROC_FS is NOT SET — proc machinery evaporates kernel-wide
proc_alloc_inum compiles to `*inum = 1; return 0` static inline;
proc_free_inum is empty. proc_create/proc_remove and the entire procfs
registration surface similarly compile out or become trivial in every file.
Never transcribe extern calls for proc machinery — check the header inline
first. Same discovery class as CONFIG_BUG/CONFIG_MULTIUSER.

### xz decoder trio are dual-use boundary files (batch 0254 lesson)

`lib/decompress_unxz.c` in the preboot environment `#include`s
`xz/xz_dec_stream.c`, `xz/xz_dec_lzma2.c`, and `xz/xz_dec_bcj.c` as C TEXT
(plus `xz/xz_crc32.c` which is not an object migration target). Therefore
these three files get the explicit-boundary treatment: the C file REMAINS
in the tree for the preboot include path while lib/xz/Makefile wires the
kernel-side objects to `_rust.o`. Deleting the .c files breaks the
compressed-boot build with `fatal error: xz/xz_dec_stream.c: No such file
or directory` — same failure class as the decompress_* files in batch 0246.
Register all three in manifest `explicit_c_boundary_files` at batch close.

### CFLAGS_ lines for migrated objects are left dangling — harmless

When `obj-y += foo.o` becomes `foo_rust.o`, any `CFLAGS_foo.o += ...` line
stays untouched (the `\b` boundary in the wiring sed does not match across
the underscore prefix). kbuild silently ignores CFLAGS for objects it never
builds. Do not "clean them up" — the patch would then differ from the
established batch pattern.

### Corrupt-prestate cascade (batch-0254 closeout incident)

A reconstruction prestate built while its filesystem is full does NOT fail —
it silently writes zero-length/truncated files. Everything downstream then
lies consistently: patchgen produces hunks whose before-state is the
truncated garbage, dry-run verification against the same garbage passes
trivially, and only the real reconstruction audit (which rebuilds from
pristine) exposes the mismatch as an unexplained patch-application failure.

Mandatory pre-flight before trusting any reconstruction output:
  - check df of the target filesystem BEFORE building (need ~1.5G headroom
    beyond the 1.4G the tree consumes)
  - spot-check file sizes afterward: `kernel/cgroup/Makefile`,
    `kernel/Makefile`, `mm/Makefile` must be nonzero and match their
    reconstruction-expectation sizes
  - if a patch fails in the audit but passed verify, suspect the prestate
    FIRST, not the patch
Disk pressure also kills the boot harness silently: qemu rootless script
heredocs fail with "No space left" producing empty boot logs. Clean
/tmp/devin-overflows-1000, stale verify copies, and old recon-* outputs
before any closeout sequence.
