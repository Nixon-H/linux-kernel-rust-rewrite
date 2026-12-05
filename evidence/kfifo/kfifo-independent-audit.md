# Adversarial audit: Linux 7.3.7 `lib/kfifo.c` -> proposed pure-Rust

**Static audit only. No compilation, execution, KUnit run, or hardware
validation was performed in this audit.** Helper facts supplied in the
prompt are taken as given except where the call site contradicts them,
noted below. Bindings definitions not shown in the candidate
(`dma_addr_t` width, `gfp_t`, `__kfifo` layout, `copy_from_user` return
type, `kfifo_sg_dma_assign` body, rustc `CONFIG_*` passing,
overflow-checks setting) are marked as uncertainty / residual evidence.

## VERDICT: BLOCKER — not CLEAN, not MINOR-ONLY

Strict 1:1 behaviour for valid inputs is broken by DMA addressing,
`unsigned long` length truncation, record-insert overflow, and
`CONFIG_BUG=y` handling. Details below.

---

## 1. Export inventory — 23 non-GPL symbols

Upstream `EXPORT_SYMBOL` (non-GPL) count is 23. Rust candidate has
exactly these 23 `export_c_symbol!` sites, with matching C ABI
signatures (`c_uint`/`c_int`/`c_ulong`/`usize` for
`unsigned int`/`int`/`unsigned long`/`size_t`, `bindings::dma_addr_t`
for `dma_addr_t`, `bindings::gfp_t` for `gfp_t`):

1. `__kfifo_alloc_node` ✓
2. `__kfifo_free` ✓
3. `__kfifo_init` ✓
4. `__kfifo_in` ✓
5. `__kfifo_out_peek` ✓
6. `__kfifo_out_linear` ✓
7. `__kfifo_out` ✓
8. `__kfifo_from_user` ✓
9. `__kfifo_to_user` ✓
10. `__kfifo_dma_in_prepare` ✓
11. `__kfifo_dma_out_prepare` ✓
12. `__kfifo_max_r` ✓
13. `__kfifo_len_r` ✓
14. `__kfifo_in_r` ✓
15. `__kfifo_out_peek_r` ✓
16. `__kfifo_out_linear_r` ✓
17. `__kfifo_out_r` ✓
18. `__kfifo_skip_r` ✓
19. `__kfifo_from_user_r` ✓
20. `__kfifo_to_user_r` ✓
21. `__kfifo_dma_in_prepare_r` ✓
22. `__kfifo_dma_in_finish_r` ✓ — present in both
23. `__kfifo_dma_out_prepare_r` ✓

**Absence check — NON-ISSUE:** Upstream has no
`__kfifo_dma_out_finish_r`, no non-record `__kfifo_dma_in_finish`,
no non-record `__kfifo_dma_out_finish`. Rust correctly has none of
these. Only `__kfifo_dma_in_finish_r` exists in both.

Residual evidence needed: `nm`/`Module.symvers`/`__ksymtab` dump
proving one definition per symbol (candidate uses both `#[export]`
and `export_c_symbol!`), non-GPL namespace for all 23, and no extra
exported symbols from `module!`.

---

## 2. BLOCKER findings

### BLOCKER-1: DMA first-segment address missing `+ data_offset`

C `setup_sgl_buf`:
```c
sg_set_buf(sgl, buf, len);
if (dma != DMA_MAPPING_ERROR) {
    sg_dma_address(sgl) = dma + data_offset;
    sg_dma_len(sgl) = len;
}
```
Rust `setup_sgl_buf`:
```rust
bindings::kfifo_sg_set_buf(sgl, buf as *const c_void, len);
if dma != DMA_MAPPING_ERROR_USIZE {
    bindings::kfifo_sg_dma_assign(sgl, dma as bindings::dma_addr_t, len);
}
```
`data_offset` is used for `buf` but never passed to the DMA assign
helper. On the evidence of the call signature the helper cannot add
the offset. Per prompt fact the sg helpers “assign fields exactly” —
i.e. assign the passed `dma` verbatim.

Impact: every `__kfifo_dma_in_prepare`, `__kfifo_dma_out_prepare`,
`__kfifo_dma_in_prepare_r`, `__kfifo_dma_out_prepare_r` first segment
gets `sg_dma_address == dma` instead of `dma + off*esize`.
Example: size 8, esize 1, `in=5`, prepare len 3 → C: `base+5`;
Rust: `base`. Second segment (`data_offset==0`) is correct by
coincidence. DMA then transfers to/from the wrong memory.

*Uncertainty:* if the unseen `kfifo_sg_dma_assign` body somehow
recovers the offset from `sgl` state, this downgrades. No such
mechanism is visible; `sg_set_buf` state does not encode the byte
offset. Evidence required: bindings body.

Segmentation otherwise matches: `len_to_end = min(len, size-off)`,
first segment at `off`, second at 0, `nents`/`len==0` early return,
`sg_dma_len == len`, error-sentinel skip. See NON-ISSUE list.

### BLOCKER-2: `__kfifo_in_r` 32-bit `len + recsize` vs C 64-bit `size_t` sum

C:
```c
if (len + recsize > kfifo_unused(fifo)) return 0;
```
`len` is `unsigned int`, `recsize` is `size_t` → sum is 64-bit on
64-bit, no wrap for `len==UINT_MAX, recsize==2` (sum `2^32+1`).

Rust:
```rust
if len + recsize as c_uint > kfifo_unused(f) { return 0; }
```
Truncates `recsize` to 32 bits and adds in 32 bits (plain `+`).

Example: `recsize=2` (valid), `len=0xFFFFFFFF`, `unused=8`.
C: `4294967297 > 8` → return 0, no poke, no copy.
Rust (overflow-checks off): `1 > 8` false → pokes header, calls
`kfifo_copy_in` with `len=UINT_MAX` → second `copy_nonoverlapping`
of `len-l` bytes: out-of-bounds read/write. With overflow-checks on:
panic instead of return 0. Either way memory-safety / observable
divergence on an input upstream handles safely.

Note the offset/increment modulo `2^32` themselves are fine
(`wrapping_add(recsize as c_uint)` ≡ truncated 64-bit sum); only the
comparison (and the plain inner `len + recsize as c_uint`) is wrong.

### BLOCKER-3 (config-qualified): `BUG_ON` with `CONFIG_BUG=y` malformed / missing

Only `__kfifo_dma_in_prepare_r` and `__kfifo_dma_out_prepare_r`
have `BUG_ON(!nents)` upstream. Rust calls `kfifo_bug_on(nents==0)`
first, matching order.

- `!CONFIG_BUG`: Rust no-op discards the condition; C macro also
  continues without trapping. **NON-ISSUE** for this config
  (condition is a side-effect-free local).
- `CONFIG_BUG=y`, x86_64: Rust emits only
  `ud2` + `.long 1b-2b` (4 bytes) in `__bug_table`. Upstream
  `struct bug_entry` is `s32 bug_addr_disp; s16 file_disp; u16 line;
  u16 flags;` padded to `sizeof(struct bug_entry)`, emitted by the
  generic macro as `.long`, `.word line`, `.org 2b+sizeof`. A 4-byte
  entry corrupts stride/parsing of the whole table. The candidate
  comment claiming “same ud2/__bug_table trap as upstream” is false
  on this evidence.
- `CONFIG_BUG=y`, non-x86_64 (e.g. arm64): cfg gate
  `all(target_arch="x86_64", CONFIG_BUG="y")` falls back to no-op;
  C traps (e.g. BRK + bug table). Divergence.

*Uncertainty:* whether `CONFIG_BUG="y"` is even passed to rustc in
the kernel build is not shown. Evidence required: disassembly +
`__bug_table` dump + boot with `CONFIG_BUG=y` on x86_64 and arm64.

---

## 3. MAJOR findings

### MAJOR-1: `__kfifo_from_user` / `__kfifo_to_user` truncate `len` before clamping

C (`len` is `unsigned long`):
```c
if (esize != 1) len /= esize;
l = kfifo_unused(fifo);          // unsigned int
if (len > l) len = l;            // 64-bit compare
ret = kfifo_copy_from_user(..., len, ...); // truncates after clamp: identity
```
Rust:
```rust
let mut len32 = len as c_uint;   // truncate first
if len32 > l { len32 = l; }
```
Example: esize 1, `unused=10`, `len=2^32+5`. C copies 10,
`*copied=10`, `in+=10`, err 0. Rust `len32=5`, copies 5.
Same bug in `__kfifo_to_user` (wrong user bytes, `*copied`, `out`).
Writes stay inside the fifo (truncated-then-clamped), so this is
wrong observable state rather than OOB, hence MAJOR not BLOCKER.
Upstream’s `unsigned long` parameter exists precisely to clamp
>4 GiB requests in 64 bits.

Contrast `__kfifo_from_user_r`: both C and Rust truncate via
`__kfifo_max_r(unsigned int, ...)` — **NON-ISSUE** there.

### MAJOR-2: `__kfifo_to_user_r` truncates `len` before comparing to record length

C: `len` stays `unsigned long`; `if (len > n) len = n;` with
`n <= 65535`. Rust: `let mut len = len as c_uint;` first.
Example: `n=100`, `len=2^32+50`. C copies 100, `*copied=100`.
Rust copies 50, `*copied=50`. `out += n+recsize` coincidentally
matches; user data and `*copied` do not.

### MAJOR-3 (arch-qualified): DMA address truncated through `usize`

`__kfifo_dma_*` take `dma_addr_t`, cast `dma as usize` into
`setup_sgl`, compare against `!0usize`, cast back. On x86_64
(`usize==dma_addr_t==u64`) **NON-ISSUE**. On 32-bit with
`CONFIG_DMA_ADDR_T_64BIT=y`, high 32 bits are lost:
`dma=0x00000001_FFFFFFFF` is not `DMA_MAPPING_ERROR` in C but
truncates to `0xFFFFFFFF` in Rust (assign skipped), and any
`dma` with high bits set is programmed truncated. Evidence
required: 32-bit DMA64 build + `dma_addr_t` typedef check.

---

## 4. MINOR findings (invalid/extreme inputs only; no valid-input impact found)

All plain (non-`wrapping_*`) arithmetic below equals C wrap for
valid bounded values (valid recsize 1/2, allocated
`capacity*esize < 2^32`), but panics (overflow-checks on) or wraps
differently from C’s 64-bit/wrapping arithmetic for invalid
recsize or >2 GiB fifos. Kernel overflow-checks setting not shown —
uncertainty.

- `size - off` in `kfifo_copy_in/out`, `kfifo_copy_from_user/to_user`,
  `setup_sgl`, `__kfifo_out_linear`: safe for valid fifos
  (`off < size` after scaling, product bounded by allocation).
- `ret + len - l` and `*copied = len - ret*esize` in copy-user
  helpers: C computes in `unsigned long`, Rust in `c_uint` after
  truncating `copy_from_user` return `as c_uint`. For valid fifos
  `ret <= l`, `ret+len-l <= len < 2^32`, `ret*esize <= len`, so
  results match; `div_ceil` ≡ `DIV_ROUND_UP` for `esize>0`.
  Divergence only for >4 GiB fifos. `esize==0` division is
  unreachable when `ret!=0` (scaled len 0 ⇒ ret 0) in both.
- `len + recsize as c_uint` in `__kfifo_from_user_r`,
  `__kfifo_dma_in_prepare_r/out_prepare_r`, `__kfifo_dma_in_finish_r`:
  safe for valid recsize because `len` is first clamped by
  `__kfifo_max_r` (≤65535 for recsize 2). Unsafe only for invalid
  recsize ≥ 2^32 / ≥4 (see below).
- `kfifo_peek_n`: `recsize - 1` plain. C `--recsize` wraps
  `0 -> SIZE_MAX` (true, reads 2nd byte). Rust panics or wraps
  depending on overflow-checks. Valid recsize 1/2 unaffected.
- `__kfifo_max_r`: `(1u32 << (recsize<<3)).wrapping_sub(1)`.
  Recsize 0/1/2/3 match C exactly (0/255/65535/16777215).
  Recsize ≥4 is UB in C (`1 << 32` on `int`) and panic/mask in
  Rust. Valid recsize is only 1 or 2 per `kfifo.h` record macros.
- `sgl.add(n)` / `data.add(off)` with null `sgl`/`data` when
  `nents==0`/`len==0`: technically UB in both C (`sgl+0`) and Rust
  (`add(0)` on null); neither dereferences. Valid callers pass
  non-null.
- `module! { name: "kfifo_impl", license: "GPL" }` adds module
  init/metadata absent from upstream built-in `lib/kfifo.o`.
  No function-semantics effect if built-in integration is correct;
  build evidence required (see §6).

---

## 5. NON-ISSUE — verified equivalent (valid inputs)

- **`kfifo_unused`**: `(mask+1)-(in-out)` wrapping in both.
- **`__kfifo_alloc_node`**: roundup truncation to `unsigned int`
  matches C assignment; `in/out/esize` set before checks;
  `size<2` → `data=NULL,mask=0,-EINVAL`; alloc failure →
  `mask=0,-ENOMEM` with `data=NULL`; allocation uses full
  `size_t esize` while `fifo->esize` truncates to `u32` —
  bug-for-bug with C. `mask=size-1`.
- **`__kfifo_free`**: `kfree` then clear `in/out/esize/data/mask`
  in C order; `kfree(NULL)` safe in both.
- **`__kfifo_init`**: `size/esize` in 64-bit (quotient ≤
  `UINT_MAX` so Rust keeping `usize` ≡ C truncating to
  `unsigned int`), `is_power_of_2`/`rounddown` via helpers,
  assignments in C order, `<2` → `mask=0,-EINVAL` retaining
  `data=buffer`. `esize` truncation bug-for-bug.
- **`kfifo_copy_in/out` + `__kfifo_in/out_peek/out/out_linear`**:
  masking, esize scaling with `wrapping_mul`, two-chunk
  `copy_nonoverlapping` ≡ `memcpy` (non-overlap contract same),
  `smp_wmb` via `kfifo_smp_wmb` after both chunks and before
  caller updates `in`/`out`. `out_linear` writes `*tail`
  unconditionally (even when empty) and `min3` matches.
  `__kfifo_out` peek-then-advance matches.
- **Copy-user helpers (bounded values)**: two-chunk logic,
  first-chunk-failure `DIV_ROUND_UP(ret+len-l, esize)`,
  second-chunk `DIV_ROUND_UP(ret, esize)`, barrier before
  `*copied` assignment, `*copied = len - ret*esize` (modulo
  equivalence; no underflow for valid multiples of esize).
  `__kfifo_from_user/to_user` advance `in`/`out` by
  `len-ret` elements and return `-EFAULT` on partial fault —
  matches except MAJOR-1 truncation.
  Record versions overwrite `*copied=0` on fault without
  advancing, leaving poked header/partial payload in buffer —
  matches C exactly.
- **Record peek/poke endian**: low byte at `in`, high byte
  `(n>>8)` at `in+1`; peek `low | high<<8`; explicit shifts,
  host-endian independent. `recsize==1` reads/writes only low
  byte in both. `__kfifo_len_r` has no empty check in both
  (stale read when empty). `__kfifo_skip_r` has no empty check
  in both. `__kfifo_in_r` does **not** clamp to `__kfifo_max_r`
  in either (caller contract) — matches.
- **`__kfifo_out_peek_r/out_r/out_linear_r`**: empty check,
  `*n=peek_n`, clamp `len` to `*n`, copy at `out+recsize`,
  advance by `n+recsize` (full record discard) in `out_r`;
  `out_linear_r` returns early without writing `*tail` when
  empty, else `*tail=out+recsize` unmasked — modulo-2^32
  equivalence of `wrapping_add(recsize as c_uint)` vs C
  64-bit-then-truncate holds. Same modulo argument covers
  `out_copy_r` offset and `skip_r`/`out_r` increments.
- **`__kfifo_from_user_r`**: `max_r` truncation matches C
  (via `unsigned int` parameter), insufficient-space →
  `*copied=0`, return 0, no poke; poke-then-copy-then-advance
  order and fault overwrite match.
- **`__kfifo_dma_in/out_prepare` (non-record)**: clamp to
  `unused`/`in-out`, no `BUG_ON` in either. Segmentation,
  `sg_set_buf` buf/len, `sg_dma_len`, sentinel skip match
  except BLOCKER-1/MAJOR-3.
- **`__kfifo_dma_in_prepare_r/out_prepare_r`**: `max_r` clamp,
  insufficient → 0 without touching `sgl`, `setup_sgl` at
  `in/out+recsize` — matches except BLOCKER-1/3, MAJOR-3.
- **`__kfifo_dma_in_finish_r`**: `max_r`, poke, `in+=len+recsize`,
  no barrier, no space check — matches.
- **Barriers**: all four copy helpers barrier after copies,
  before `*copied`/`in`/`out` update; poke paths and
  `dma_in_finish_r` have no barrier in both. No extra/missing
  barrier found. (Assumes `kfifo_smp_wmb` truly wraps `smp_wmb`
  per prompt; evidence: bindings body + arm64 disassembly.)
- **`fk()` `&'static mut` pattern**: references are not held
  across a second `fk()` creation in any function (helpers take
  the same `&mut`); sequential reborrow only. Ugly but no
  observable divergence for valid (exclusive, locked) callers.

---

## 6. Residual evidence needed (before any CLEAN/MINOR-ONLY verdict)

1. Bindings bodies: `kfifo_sg_dma_assign` (BLOCKER-1),
   `kfifo_sg_set_buf`, `kfifo_kmalloc_array_node`,
   `kfifo_roundup/rounddown/is_power_of_2`, `kfifo_smp_wmb`,
   `copy_from_user/to_user` signatures, `dma_addr_t`/`gfp_t`
   widths, `__kfifo` layout offsets vs C.
2. Builds: x86_64 `!CONFIG_BUG` and `CONFIG_BUG=y`, arm64
   `CONFIG_BUG=y`, 32-bit `DMA_ADDR_T_64BIT=y`; overflow-checks
   on/off. `nm` export dump (23 symbols, non-GPL, single
   definition); `__bug_table` dump/disassembly for BUG_ON.
3. Tests beyond the included KUnit basics (which do not cover
   DMA, user-copy faults, esize>1, or large lengths, and were
   not run here): DMA prepare with non-zero offset + wrap
   checking `sg_dma_address/len` per segment; `copy_from/to_user`
   partial-fault injection checking `*copied`/`in`/`out`;
   `len >= 2^32` clamp tests for `from_user`/`to_user`/
   `to_user_r`; `len==UINT_MAX` test for `in_r`;
   `CONFIG_BUG=y` `nents==0` trap test.
4. Build integration: built-in vs module (`module!` initcall
   behaviour, early-boot availability to built-in kfifo users).

**Bottom line:** fix BLOCKER-1 (pass/add `data_offset`), BLOCKER-2
(64-bit `len+recsize` compare in `__kfifo_in_r`), MAJOR-1/2
(64-bit clamp before truncation), BLOCKER-3 (correct
`bug_entry` emission or restrict claim to `!CONFIG_BUG`), and
MAJOR-3 (keep `dma_addr_t` width end-to-end), then re-audit with
the evidence above.