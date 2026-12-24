# Batch 0182 direction — vsprintf.c migration (the printf/scanf engine)

## Inventory finding (banked)
vsprintf.c is NOT migrated — only kasprintf.c wrappers are. PRINTF_KUNIT_TEST=y
and SCANF_KUNIT_TEST=m are enabled in the validation config but currently
validate the C implementation — circular. Migrating vsprintf.c converts two
already-enabled comprehensive test suites into genuine validation of the
migration, kernel-wide. This is the highest-validation-value remaining lib file.

## Scale and shape
- 3750 lines containing BOTH the printf engine AND the scanf engine (sscanf
  family shares the file upstream). One batch covers both validation suites.
- ~155 function definitions, 16 EXPORT_SYMBOL entries.
- Internal structure: simple_strntoull/strtoll parsers, number-formatting core
  (put_dec machinery), format specifier dispatch (format_decode), string/hex/
  address families, the %p extension zoo, vsscanf/kstrtoX conversion paths.

## Dependency surface (mapped categories)
- %pD/%pD dentry/file names: dentry_name/file_dentry_name — small name-field
  extraction over dcache structures (d_in_lookup etc.)
- %pblk bdev_name, %pU uuid/guid, %pen netdev_bits, %pC clk, %pOF device_node,
  %pfw fwnode — cross-subsystem struct field extraction, mechanically simple
  but requires exact struct layouts (bindgen availability TBD per category)
- kallsyms/sprint_symbol for %pS/%ps symbol resolution
- The core formatting machinery itself is self-contained arithmetic/string logic.

## Execution guidance for next session
1. Read the full upstream file once end-to-end, catalog the %p dispatch table
   completely (the specifier matrix is the dependency checklist).
2. Resolve bindgen availability for each dependency struct/symbol.
3. Transcribe in file order — the file is already dependency-ordered
   (parsers, primitives, families, dispatch).
4. printf_kunit + scanf_kunit both validate. Both KUnit suites already wired
   as .o targets — bitops-style Makefile swap + artifact, configs already on.
5. printf validation is HIGHEST sensitivity: printk powers every boot log
   line — defects are immediately visible in boot output. The harness is
   validation-of-record but boot-log sanity is a free cross-check.

## Foundation draft banked (compile-validated zero-error)

`evidence/batch-0182-foundation-draft.rs` — parser layer compile-validated:
simple_strntoull/strtoull/strtoul/strtol/strntoll/strtoll + skip_atoi over
the migrated kstrtox `_parse_integer_limit` composition (upstream variadic
_parse_integer macro = _parse_integer_limit(...,0) — no separate export).

### Type-discipline findings banked (critical for continuation)
1. `#[export]` proc macro TYPE-VERIFIES the implementation signature against
   bindgen at compile time via if/else unification — mismatches surface as
   E0308 "if/else incompatible types" pointing at the whole function.
2. kernel::ffi concrete types on x86-64: c_ulong=usize, c_long=isize,
   c_ulonglong=u64, c_longlong=i64, c_char=u8 (!). Exported signatures must
   use kernel::ffi type names verbatim.
3. simple_strtoul truncation: upstream returns unsigned long; Rust requires
   explicit `as c_ulong` cast — width-identical on x86-64, truncation exact.
4. Export idiom per kstrtox precedent: #[export] + #[inline(never)] on
   pub unsafe extern "C" fn, plus kernel::export_c_symbol!(name) at end.
5. skip_atoi is do-while: first char consumed unconditionally.

### Remaining transcription order (file order)
put_dec machinery (decpair table + trunc8/full8 + the 64-bit helper4 variant),
num_to_str, number() core, special_hex_number, move_right/widen_string,
string family, err_ptr/error_string, check_pointer, ptr-key hashing
(notifier + siphash), restricted_pointer, then the %p zoo in file order,
format_decode/vsnprintf/vprintf family, then the scanf half. Full dependency
checklist lives in the upstream pointer() dispatch — extract next session.

## put_dec layer banked (compile-validated zero-error)

Foundation now covers: parsers, skip_atoi, decpair table (const-fn computed,
cpu_to_le16 x86-64 identity), write_decpair unaligned-u16 byte semantics,
put_dec_trunc8 (goto cascade transcribed as nested conditionals — exact
write order), put_dec_full8, do_div in-place divide semantics, put_dec
x86-64 branch, num_to_str exported with bindgen-verified signature.

### Additional defect-class instance documented
num_to_str size/width check: `width > size` mixes unsigned width against
int size — C usual conversions compare in the unsigned domain. Initial
transcription `width as i32 > size` was wrong for negative size; fixed to
`width > size as u32` bit-conversion. Same class as the batch-0180
max_elems defect — the audit rule (unsigned-mixed comparisons must
bit-convert, never sign-extend) now has two independent instances.

### num_to_str semantics notes for continuation
- put_dec tmp buffer is 24 bytes (3*sizeof(u64)) with 2-byte alignment.
- Upstream doc: put_dec(0) generates "" not "0" — num_to_str special-cases
  num <= 9. Callers of number() rely on the is_zero upstream handling.

### Next continuation target
number() core (upstream 458-585) — sign/locase/pfx logic, zero-padding
interplay, precision truncation, width-padding loop. printf_spec struct
(packed, size 8) and FORMAT_STATE enum at upstream lines 424-455.

## number() core + string family banked (compile-validated zero-warning)

Coverage now extends through upstream line ~720: printf_spec packed struct
(size-8 static_asserted), format flags with semantic constraints, number()
core (sign/pfx/zero-pad interplay exact, pre-decrement loop semantics),
move_right/widen_string/string_nocheck/err_ptr/error_string/check_pointer.

### Transcription notes banked
- hex_asc_upper: migration-defined static in hexdump_rust.rs (no_mangle);
  extern-declared with exact [u8; 17] type — bindgen incomplete array
  unusable for indexing (batch-0178 class).
- while(lim--) post-decrement loops transcribed as cur/lim pattern;
  precision -1 scans to NUL by design.
- err_ptr number() call: int err converts to u64 via sign-extension
  (`err as i64 as u64`) — exact C conversion semantics.
- IS_ERR_VALUE composition: unsigned >= (0usize).wrapping_sub(MAX_ERRNO).

### Continuation
Next: ptr-key hashing (fill_ptr_key notifier + siphash + ptr_to_id),
restricted_pointer/kptr_restrict, then the %p dispatch zoo. Upstream
lines 723-900 extraction recommended next.

## Pointer-hashing layer banked (compile-validated zero-warning)

Coverage now through upstream ~850: string(), pointer_string, ptr_key
siphash machinery (fill_ptr_key notifier callback, WRITE_ONCE/READ_ONCE
volatile composition, smp_wmb/smp_rmb compiler-fence composition exact
for x86-64 TSO), hash_long golden-ratio composition, __ptr_to_hashval/
ptr_to_hashval (exported), ptr_to_id with IS_ERR_OR_NULL passthrough,
default_pointer/no_hash_pointers.

### Composition decisions banked
- WRITE_ONCE/READ_ONCE: volatile read/write — exact kernel semantics.
- smp_wmb/smp_rmb x86-64: compiler_fence(SeqCst) — upstream asm barrier().
- hash_long: wrapping_mul(GOLDEN_RATIO_64) >> (64-bits), u32 truncation.
- static mut + addr_of_mut!/read_volatile for __ro_after_init/__read_mostly
  idiom — upstream statics written only in init paths.

### Blocking surfaces for next session (documented, not yet resolved)
1. restricted_pointer (upstream 855-900): in_hardirq/in_serving_softirq/
   in_nmi preempt-count composition (header-inline machinery), current_cred/
   has_capability_noaudit/uid_eq/gid_eq/CAP_SYSLOG credential surface,
   kptr_restrict export (EXPORT_SYMBOL_FOR_MODULES printf_kunit variant).
2. %p dispatch zoo (upstream 902-2400): cross-subsystem struct extraction —
   dentry/file/bdev/uuid/netdev/clk/fwnode/device_node name fields.
3. format_decode + vsnprintf/vprintf core (upstream ~2400-2900).
4. scanf half (upstream ~2900-3750) — vsscanf/sscanf family.
5. Init machinery: early_param/subsys_initcall/execute_with_initialized_rng
   wiring — fill_ptr_key callback transcribed but registration path pending.

Foundation: 1134 lines compile-validated. Validation path: printf_kunit
+ scanf_kunit both already config-enabled; Makefile swap + artifact wiring
at closure, printk correctness cross-checked by boot-log sanity.

## restricted_pointer layer banked — per-cpu primitive established (PROGRAM-WIDE)

**Per-cpu access transcription breakthrough**: `movq %gs:sym(%rip), {out}`
with options(nostack, att_syntax) compiles and emits byte-identical encoding
to kernel C (65 48 8b 05 00 00 00 mov %gs:0x0(%rip),%rax + R_X86_64_PC32
relocation against the per-cpu symbol — matches init/main.o emission).
Per-cpu machinery is pervasive kernel-wide; this primitive unblocks exact
transcription of current/preempt_count/this_cpu ops for the whole program.
CAUTION banked: Rust asm! defaults to Intel syntax — AT&T templates REQUIRE
options(att_syntax) or LLVM rejects segment-override operands with
'unknown token in expression' (bitops artifact had it, probe initially didn't).

restricted_pointer complete: preempt_count composition exact (MSB
need-resched mask, HARDIRQ bits 24-27, NMI bits 28-31, SOFTIRQ_OFFSET 0x100
— matches the compiler's merged test 0xff000100 in upstream emission),
current_task per-cpu read, current_cred READ_ONCE composition, uid_eq/
gid_eq field comparisons.

**CONFIG finding banked**: CONFIG_MULTIUSER is UNSET in the validation
kernel — has_capability_noaudit is the capability.h stub returning true,
no capability machinery exists in the build (capability.c lines 32-436
ifdef'd out entirely). Transcription uses the documented constant-true
stub; uid/gid comparisons remain live. Also CONFIG_SECURITY off
(DEFAULT_SECURITY_DAC only), CONFIG_LTO_NONE=y.

Coverage now through upstream ~900. Remaining: dentry_name and the %p zoo
(902-2400), format_decode/vsnprintf core, scanf half.

## preempt/RCU machinery + dentry/file/bdev layer banked (zero-warning, 1174 lines)

preempt_disable/enable exact for CONFIG_PREEMPTION=y x86-64 (per-cpu RMW
inc, decq+setz dec-and-test matching upstream GEN_UNARY_RMWcc,
preempt_schedule T-symbol call). rcu_read_lock/unlock TREE_RCU
non-PREEMPT_RCU composition. dentry_name exact (union-anon access paths
through bindgen: __bindgen_anon_1.d_name / .f_path), file_dentry_name,
bdev_name (7.3 composition: partno = atomic_read(&__bd_flags) & BD_PARTNO
255 — no struct field; verified against upstream blk_types.h).

### Config facts banked
CONFIG_PREEMPT unset but PREEMPT_LAZY=y + PREEMPTION=y — kernel preemption
active in lazy model; preempt_enable includes the schedule path.
CONFIG_TREE_RCU=y, RCU_STRICT unset. CONFIG_KALLSYMS=y.

### Fix notes for continuation
- strlen extern: use core::ffi::c_char (i8) — the compiler warns on the
  kernel-crate u8 c_char for runtime symbols; ABI identical.
- union-member access in bindgen structs: (*x).__bindgen_anon_N.field.
  read_volatile of *mut fields into *const locals needs result coercion.

### Remaining (file order)
symbol_string+KALLSYMS (~985-1060), then the zoo: io_resource/resource,
hex/dma/virt addr families, uuid/guid, netdev, clk, bitmap, time64,
device_node/fwnode, then vsscanf is NOT needed for pointer() — the big
pointer() dispatch (~2400), format_decode, vsnprintf/vprintf family,
scanf half. Extern inventory for these is already visible in vsprintf.o
relocations: sprint_symbol family, time64_to_tm, skip_spaces, strcmp,
strcpy, string_escape_mem, uuid_index/guid_index, fwnode_* family,
gfpflag/pageflag/vmaflag_names, __bitmap_complement, _find_next_bit*.
