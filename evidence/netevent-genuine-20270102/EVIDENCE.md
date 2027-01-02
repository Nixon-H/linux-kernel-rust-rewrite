# net/core/netevent.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/net/core/netevent.c.rs`
Integrated file: `net/core/netevent_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0269-netevent-genuine-rust.patch`

Replaced the object transcription with source-level implementations of the three netevent notifier
wrappers over a zero-initialised `atomic_notifier_head` static.

Verified against the reconstructed Linux 7.3.7 tree (baseline-137 config):
- warning-free kbuild compile
- defined exports match oracle (register/unregister/call_netevent_notifiers + GPL export markers)
- undefined symbol set identical (atomic_notifier_chain_register/unregister/call_chain)
- zero panic/unwrap references
- function code paths perform the same tail-call forwarding to the notifier chain API
