# Independent audit adjudication: bindings/foundation repair

## Reviewer inputs

The independent reviewer was given the exact final patch bytes, before/after
infrastructure copies, and exact upstream copies of the declaring headers. The
review was read-only and adversarial. External Tinsel/DeepSeek review was
unavailable due provider/quota failures and was not treated as evidence.

## Findings and adjudications

### MINOR-1: `page_folio` has no const arm

**Adjudication: accepted documented limitation.**

Upstream's `_Generic` macro supports both const and non-const forms. The helper
exposes only the non-const `struct page *` to `struct folio *` arm, matching the
primitive conversion needed by current candidates. Const users must receive a
separately reviewed helper rather than casually casting away constness.

### MINOR-2: `tty_kref_get` locking contract is not inherent in the wrapper

**Adjudication: accepted documented contract.**

The helper is a faithful null-tolerant passthrough. The upstream requirement —
the caller must hold sufficient locks/counts to keep its existing reference
alive — remains a caller contract. Any Rust consumer must restate and honor it
in the consuming migration's safety documentation.

### MINOR-3: `kvmalloc_array` token/partition attribution is centralized

**Adjudication: accepted documented instrumentation limitation.**

The helper invokes the real upstream macro, so overflow checking and allocation
hooks are preserved. However, callsite/token attribution is anchored at the C
helper rather than the eventual Rust call site under partition-sensitive
allocation configurations. This reduces accounting/partition granularity but
does not change ownership, zeroing, overflow behavior, or allocation lifetime.

### MINOR-4: `linux/bug.h`/`__warn_printk` is arch/config conditional

**Adjudication: accepted as deferred gap, not a defect in this patch.**

The include can expose warn internals on x86-64, but no claim is made that
`__warn_printk` is now universally available. The curated report still records
it missing/deferred. Full warn machinery requires arch-aware design and must
not be inferred from this include.

### MINOR-5: heavy bindgen headers are config-sensitive

**Adjudication: accepted scope limitation.**

The exact baseline x86-64 configuration compiles and boots. Other configs are
not claimed. Future consumers must establish their own config requirements and
must not assume all symbols/types remain visible under every configuration.

### NIT-1: `S_DT` could return byte-sized type

**Adjudication: no change.**

Upstream `S_DT(mode)` is an integer-valued macro expression. The helper's `int`
return is numerically exact and ABI-simple. Converting to `unsigned char` would
be an additional narrowing decision, not required for equivalence.

### NIT-2: include ordering is not globally sorted

**Adjudication: no change in this scoped patch.**

The file already contains a large migration-appended, non-globally-sorted tail.
Reordering the entire binding include surface is a separate high-blast-radius
cleanup and could perturb bindgen output. This patch does not worsen the
architectural situation materially.

### NIT-3: adjacent allocation/list helpers remain absent

**Adjudication: intentional curated scope.**

`kvcalloc`, `kvzalloc`, non-initializing `hlist_del`, and other helpers are not
claimed. They should be added only when a concrete migration needs them and the
binding surface audit justifies them.

## Verdict

No blocker or major defect was found. The patch is acceptable as
non-migration infrastructure with the documented limitations. The review does
not authorize counting it as a migrated upstream source file.
