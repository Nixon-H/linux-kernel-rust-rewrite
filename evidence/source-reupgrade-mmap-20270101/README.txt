Wave-20a mm/mmap source-level re-upgrade evidence
=================================================

Final verdict: PASS.  kernel-rust/mm/mmap.c.rs plus mmap_abi.rs,
mmap_core.rs, and mmap_lifecycle.rs are a genuine modular source-level Rust
implementation of the active x86-64 Linux 7.3.7 mm/mmap.c translation unit.
The integrated object interface audit verdict is MATCH, the oracle-co-linked
host differential is 21/21 with byte-identical transcripts, verify_artifact is
clean, the locking/memory-ordering review found no divergence, the final full
kernel build completed rc 0, and both quick and mandatory 240-second two-CPU
QEMU stress validation passed with zero failures and zero kernel anomalies.

Final hashes
------------
- canonical crate root kernel-rust/mm/mmap.c.rs:
  69a9695b1d20e6f0f6f5662f18e4858a09f12324b8738572fe8f854fb91ea065
- mmap_abi.rs:
  8c5c26f4234a3344e109288cd39259f21295ee97ba760824f2039c7c34ea9076
- mmap_core.rs:
  6839353b728af0792b4f33dd4b349bffad1de76e33360d01e03ee7ec945fd055
- mmap_lifecycle.rs:
  ab4da8430e961b19f1ce1319debd117daa0cc84f0044b2154f3b8db0f873d15d
- integrated mm/mmap_rust.o:
  d45269a6fc716d0067ef4a3c78a0a35ae2a1a9bc082d4add3597ec2759cfe93f
- final arch/x86/boot/bzImage:
  045a7df7fb137213a7fca0b09bac112f107413407b889f3163cddc7dbbc9e9e4
- final vmlinux:
  18680b263d84a236c6756e55cadfefcb41d7a38131e56e714e0c626c77ee5470

Orientation
-----------
- upstream-mmap.c: pristine upstream reference source.
- pretranscription-mmap.c.rs: untrusted inherited object-level transcription
  preserved for provenance.
- oracle-objects/: pristine oracle object and final integrated Rust object.
- object-interface-report-final.txt plus audit_mmap_interface.py: hardened
  object-interface audit, including undefined/global surfaces, export order,
  vmops order, alternatives multiset, exact .altinstr_aux payload/boot_cpu_data
  relocation parity, fixed metadata sections, and proof that the discard-only
  annotate_data record count, relocatable payload, and target-section
  distribution are complete/exact after the zero-length-empty-OSPKE annotation
  repair.
- verify-artifact-integrated.log/.rc: repository gate battery; PASS rc 0.
- host-differential-coverage.txt, host-differential.log,
  mmap_targeted_differential.c, run_mmap_targeted_differential.sh, and
  host-differential/{oracle,rust}.trace: exact-machine-code host differential
  method, final 21/21 result, and byte-identical semantic transcripts.
- ospke-alternatives-fix.txt and cpuinfo-layout-probe.*: genuine conversion
  defect found by the host loop and the randomized-layout proof of the correct
  boot_cpu_data+0x70 OSPKE capability byte.
- annotate-data-fix.txt: proof that the second genuine metadata defect (missing
  annotations for zero-length empty OSPKE replacements) was fixed, with all
  executable/init/data/alternative payload sections byte-identical before and
  after the metadata-only repair.
- config-final-triage.txt, oracle-compiler-comment.txt, and
  rust-toolchain-scan.txt: final canonical GCC/config key facts and proof that
  all integrated Rust objects use rustc 1.100.1 after correction of accidental
  host stable-toolchain/config drift.
- locking-memory-ordering-review.txt and locking-disassembly-excerpts.txt:
  mmap-lock seqcount, VMA refcount, atomic, RCU/maple, exit/fork, and syscall
  lock-ordering adjudication.
- build-provenance/: exact kbuild rustc command/dependency file, objcopy
  localization list, and raw object rebuild log.
- final-bzimage-build.log and build-sha256-final.txt: final integrated kernel
  build evidence and hashes.
- repo-tree-copy-verification.txt and manifest-consistency.txt: byte-identity
  and machine-checked manifest/component/integration consistency proofs.
- runtime-validation.txt and runtime/: quick SMP2 battery and unshortened
  240-second SMP2 mixed soak logs/audits.  The final canonical-config soak
  completed 7,254,549 mmap-oriented operations and 55,492 forks with zero
  failures.
- zero-contamination.txt: scan/adjudication proving no rust_helper edge,
  include_bytes payload, panic macro, unimplemented/todo placeholder, or
  object-level transcription blob.
- oracle-mmap-disassembly.txt and alternatives-report.txt: lower-level oracle
  and alternatives reference evidence retained for review.
- final-closure-check.txt: machine-checked final closure verdict tying together
  artifact hashes, audit/gate results, runtime results, manifest consistency,
  tree-copy identity, and evidence inventory.
- evidence-hashes.txt: sha256 inventory of the files in this directory.

Important scope note
--------------------
The evidence validates the fixed x86-64 migration configuration.  It does not
claim alternate-config correctness, formal concurrency proof, performance
parity, or livepatch/klp-diff use of discard-only objtool annotation metadata.
