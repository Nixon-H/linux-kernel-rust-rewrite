# SIMD/DIM audit adjudication

## Draft-review findings and corrections

Independent draft review produced three concrete metadata findings:

- SIMD draft: MAJOR — the first draft added a Rust `module!`/init scaffold named `crypto_simd_test_control` even though upstream `lib/crypto/simd.c` is object-only and has no module/init metadata. Corrected by removing the scaffold entirely. The object still uses `#[kunit_tests]`; no module metadata is invented.
- DIM draft: MAJOR — the first draft used module name `dim`, while the upstream composite/module identity is `dimlib`. Corrected to `name: "dimlib"`.
- DIM draft: MINOR — the first draft changed the exact upstream description and added author metadata absent from upstream. Corrected to the exact description `Dynamic Interrupt Moderation (DIM) library`, license `Dual BSD/GPL`, and no authors field.

The first final SIMD audit reported `No findings.` The first final DIM audit also reported `No findings.`, but that result was a false negative for two integer-conversion issues described below. It is retained as evidence rather than hidden.

## DIM integer-conversion failure analysis

A subsequent exact manual review of the C macro expansion found that the original DIM artifact calculated `epms` with wrapping 32-bit arithmetic on all targets. That is incorrect on the validated LP64 x86-64 target: `USEC_PER_MSEC` is `1000L`, so `DIM_NEVENTS * USEC_PER_MSEC` is signed-long arithmetic and `delta_us` is promoted to signed long in `DIV_ROUND_UP`; the addition does not wrap at 32 bits. The artifact was corrected to use signed 64-bit arithmetic under `CONFIG_64BIT` and the upstream 32-bit unsigned-long wrapping behavior under `not(CONFIG_64BIT)`. A regression test using `delta_us = u32::MAX - 1000` distinguishes the two cases.

While correcting that defect, the artifact briefly used signed `i32` division for `cpe_ratio`. Independent arithmetic review correctly identified this as a new semantic error: upstream first computes `curr_stats->cpms * 100` in signed `int`, then `DIV_ROUND_DOWN_ULL` converts that signed product to `unsigned long long` and performs unsigned division before narrowing back to `int`. The final artifact restored that conversion order explicitly. A regression test with a fully wrapped completion counter now expects the exact upstream-derived value `cpms = -1000`, `epms = 64000`, `cpe_ratio = -584115554`.

The initial final-verification review then reported:

1. a claimed BLOCKER that `bindings::USEC_PER_MSEC` was signed `c_long` and the artifact could not compile; and
2. a valid MAJOR that the large-delta KUnit expectation was unconditional despite the deliberate LP64/32-bit difference.

Claim 1 was adjudicated as a false positive: the generated bindings literally contain `pub const USEC_PER_MSEC: u32 = 1000;`, and the exact artifact compiled as `lib/dim/dim_rust.o`. Claim 2 was valid and corrected by making the test expectation conditional (`1` on `CONFIG_64BIT`, `0` otherwise), matching the implemented upstream arithmetic on both target classes.

The post-correction independent review of the exact final artifact reported `No findings.` and explicitly verified the LP64/32-bit `epms` split, signed-product-to-unsigned-division `cpe_ratio` order, timestamp conversion, and counter-wrap behavior.

## Final integration review

The final integration patch was independently re-audited after all arithmetic corrections. It reported `No findings.` for object replacement, `dimlib` composite linkage, upstream C deletion, no duplicate linkage, no C fallback, binding-helper inclusion, exports, metadata, and artifact contents.

## Deliberate safety boundaries

The implementation uses Rust wrapping arithmetic in two carefully bounded places where exact transcription would otherwise introduce Rust panics for extreme caller-controlled inputs:

- signed nanosecond subtraction before `ktime_us_delta`-equivalent division;
- signed `cpms * 100` before the upstream unsigned-long-long conversion.

For ordinary and all defined upstream inputs the arithmetic is exact. Where upstream signed overflow would be undefined, wrapping is a documented safe boundary rather than a claim that upstream UB is meaningful.

The embedded SIMD test uses an IRQ-disabled current-CPU/per-cpu-offset access sequence and validates that the Rust-defined per-CPU storage object can be written, read, and restored. It is still not positive accelerated-consumer evidence by itself. Positive consumer evidence must come from the crypto self-test configuration and AES-NI consumer objects described in `EVIDENCE.md`; no accelerated-algorithm claim is based on that embedded test alone.

## Evidence-consistency review

The initial evidence-consistency review produced two MINOR packaging findings: the archive-membership/vmlinux/per-cpu-section evidence and the full crypto-log scan were not supplied as standalone artifacts even though they existed in the combined scan/log. These were evidence-presentation gaps, not implementation defects. They were corrected by adding `dim-archive-members.txt`, `vmlinux-symbols.txt`, `percpu-section.txt`, and `crypto-selftest-scan.txt`. The crypto scan records one `full crypto tests enabled` line, exactly one comparison-skip line (XCTR only), and zero crypto failure matches.

The evidence-consistency re-audit produced three further MINOR packaging/scope findings. They were corrected as follows: `bindgen-control-scan.txt` now records the control raw hash, line count, 149,910 bindgen warnings, zero compiler/Rust/make errors/warnings, and successful rust archive/export lines; `rolling-reconstruction-diff-scan.txt` records diff rc 0, zero bytes, and the empty-file hash; `aesni-consumer-source.txt` preserves exact upstream source excerpts. The runtime SIMD claim was also narrowed to accelerated-algorithm registration/selftest evidence plus a source-level consumer path, explicitly not a measured per-boot read or toggle count.

The final consistency pass had one remaining MINOR evidence-packaging finding: the adjudication asserted the generated literal `pub const USEC_PER_MSEC: u32 = 1000;` without preserving that generated-bindings excerpt. `usec-binding-excerpt.txt` now preserves the exact generated binding lines and the generated-file hash. This was not an implementation defect; the object already compiled successfully.

The final closeout consistency review confirmed that the generated-bindings packaging gap is resolved and reported no new blocker/major inconsistency.

A final local evidence inspection found an additional scope correction that the earlier consistency reviews had missed: although QEMU was invoked with two vCPUs requested, the exact boot log shows `nr_cpu_ids=1` and `Total of 1 processors activated`. Evidence and repository narrative now explicitly limit runtime validation to CPU0 and claim only SMP-enabled compilation/linkage, not independent multi-CPU runtime behavior. This is a validation-scope correction, not a newly discovered implementation defect.

The final CPU-scope consistency review reported no findings after the CPU0-only correction.
