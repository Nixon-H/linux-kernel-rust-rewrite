# seq_buf migration evidence

Scope: Linux 7.3.7, tiny x86-64 QEMU/KUnit configuration only.

This checkpoint integrates the independently reviewed pure-Rust migration of `lib/seq_buf.c` (`lib/seq_buf_rust.rs`). There is no C fallback implementation and no C export shim. The Rust object is placed directly at the original `lib-y` position in `lib/Makefile`. The original `lib/seq_buf.c` was deleted only after the replacement build-validated warning-free.

Independent review of the candidate artifact before integration:

- Verified every non-inline upstream function is implemented: print_seq, vprintf, printf, do_printk, bprintf (CONFIG_BINARY_PRINTF, unset here), puts, putc, putmem, putmem_hex, path, to_user, hex_dump.
- Initially suspected `bindings::IS_ERR`/`bindings::BUG()`/`bindings::copy_to_user` to be missing; verified they exist through the pre-existing Rust-for-Linux helpers layer (`rust/helpers/bug.c`, err helpers, `rust/helpers/uaccess.c`) — no artifact change needed, no new C added by this worker.
- Verified upstream semantics against `lib/seq_buf.c` source: sticky overflow encoding, wrapping size_t arithmetic, signed int/size_t conversion corners in to_user and hex_dump, endian-dependent putmem_hex byte order, partial-write retention on printf overflow, get/commit BUG_ON bound, printk line splitting including no spurious empty record after trailing newline.
- `seq_buf_vprintf` uses portable `core::ffi::VaList` (Rust 1.100.1 stable); type-checked against the kernel ABI at runtime link, with the bindgen concrete struct enabled by the added `#include <linux/seq_buf.h>` in `rust/bindings/bindings_helper.h` (the required bindings integration step; bindings regenerated warning-free).

Validation recorded here:

- warning-free kernel/module build; `bzImage` build `#35` produced (zero compiler warnings/errors in final build log)
- upstream `seq_buf` KUnit suite enabled as builtin (`CONFIG_SEQ_BUF_KUNIT_TEST=y`): pass 13/13 covering init, declare, clear, puts, puts-overflow, putc, pop, printf, printf-overflow, get-buf-commit, putmem-hex, putmem-hex-overflow, do_printk
- embedded `seq_buf_rust` KUnit: pass 15/15
- full QEMU regression boot reached `INITRAMFS_TESTS_COMPLETE`; final log contains zero WARNING/BUG/Oops/panic reports and zero failing tests (only `panic` matches are the kernel command-line parameter)
- exactly the five upstream GPL exports present in Module.symvers (`seq_buf_printf`, `seq_buf_do_printk`, `seq_buf_puts`, `seq_buf_putc`, `seq_buf_putmem_hex`); none of the non-exported upstream functions (print_seq, vprintf, putmem, path, to_user, hex_dump, bprintf) appear. As with the existing migration series since patch 0007, some Rust-internal mangled symbols are also exported by the pure-Rust export retrofit mechanism (e.g. the bindgen `Default` impl, newly concrete for `struct seq_buf`); this is pre-existing series-wide behavior, not a seq_buf semantic change.
- patch `0019` applies to the validated eighteen-patch reconstruction and reconstructs the tested tree with zero `diff -qr --no-dereference` differences (reconstruction.diff is empty — exact full-tree reconstruction)

Limitations: x86-64-only tiny configuration. `seq_buf_bprintf` (CONFIG_BINARY_PRINTF) is implemented but not build-validated in this configuration. `seq_buf_to_user`'s partial-copy path is compile/link-validated but not runtime-exercised against a real userspace mapping in this harness. The upstream console-capture portion of printk validation is covered by the unchanged upstream KUnit suite (13/13). No broad-config, non-x86, big-endian runtime, production, sanitizer, fuzzing, or subsystem migration claim is made.
