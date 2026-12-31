The differential harness deliberately builds in a temporary /tmp directory and
removes the large executables/object copies when it exits.  Reproduce them by
running ../run_vsprintf_differential.sh.  The compressed deterministic matrix
transcript is retained one directory up as differential-matrix.out.gz; the
canonical harness source and oracle/Rust objects are also retained there.
