# Batch 0182 — vsprintf.c migration — progress checkpoint

## Status: migration wired, boot-validation in progress, zero failures so far

### The critical defect found by boot forensics (documented new defect class)

**Rust ptr.add() UB deletes C wrap-guards**: upstream `end = buf + size` with
the `if (end < buf) end = (void *)-1` guard relies on silent wrapping pointer
arithmetic. Rust `ptr.add()` is UB on address-space overflow, so LLVM deleted
the comparison as trivially false — verified absent from emitted code. Every
`sprintf`/`vsprintf` (size=INT_MAX) with a high-memory buffer wrapped `end`
into low memory (0x180acXX = high kernel addr with bits 32+ stripped), and the
terminator write `end[-1]` faulted, cascading into recursive oops death.

**Fix (exact semantics)**: `wrapping_add`/`wrapping_sub` + integer-domain
comparisons file-wide in output-cursor arithmetic; `offset_from` on c_char
converted to wrapping integer subtraction. Verified in emitted code:
`cmp %rdi,%rcx; cmovb` — the guard survives exactly as upstream.

Forensic methodology: TCG qemu + gdb-stub + breakpoint exc_page_fault with
nokaslr caught the first fault red-handed (`vsnprintf+8509 movb $0x0,-0x1(%rax)`
with rax=end corrupted low); raw stack scan recovered the caller context
(buf high, size 0x7fffffff) proving the wrap mechanism.

### Boot validation in progress (zero failures at checkpoint)

- Kernel boots deep; test_rhashtable all-pass through Rust printf formatting
- kasprintf KUnit passes including the two-pass va_list forwarding test —
  the va_list ABI boundary is correct
- Zero `not ok` lines boot-wide at checkpoint time
