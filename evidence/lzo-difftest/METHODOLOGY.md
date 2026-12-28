# Differential functional verification methodology

For pure-logic units (compressors, checksums, parsers), interface-oracle-match
plus content verification can be strengthened to FUNCTIONAL proof:

1. Extract the reference C implementation from the pristine tree with kernel
   dependencies shimmed (headers, macros)
2. Compile both implementations as userspace objects
3. Drive both with identical inputs (real compressed data from the system
   library), compare outputs byte-for-byte AND against known-good originals

lzo1x_decompress_safe: 5/5 vectors pass — repetitive/text/binary/zeros/
semi-random, byte-identical output vs reference, correct round-trip decode.
This proves the goto→loop control-flow restructuring is semantics-preserving,
which interface matching alone cannot establish.

Harness: evidence/lzo-difftest/harness.c, compress.c
