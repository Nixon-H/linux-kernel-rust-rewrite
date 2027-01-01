Host-only exact-machine-code differential harness artifacts.

`run_vma_targeted_differential.sh` rebuilds disposable oracle/Rust object
copies, renames oracle publics and exposes selected oracle-local helpers only
in those copies, links `vma_targeted_differential.c`, and executes 72 checks.
The final standalone and integrated runs both report 72/0.  Oracle and Rust
traces are byte-identical: 482 lines, 9,871 bytes, sha256
5b65a005626d4db5f7f7d511163107938faa22dc4225d6284390f161baccb07d.  The oracle
trace is preserved compressed; `differential.diff` is empty.  Set
VMA_DIFF_TRACE_DIR to regenerate raw traces.
