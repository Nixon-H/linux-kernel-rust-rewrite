# drivers/misc/lkdtm/rodata.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/misc/lkdtm/rodata.c.rs`
Patch: `kernel-integration/linux-7.3.7/0306-drivers-misc-lkdtm-rodata-genuine-rust.patch`

Source-level Rust implementation of `lkdtm_rodata_do_nothing` placed in
`.noinstr.text` so the existing objcopy step moves it to `.rodata`. Warning-free
kbuild compile; no undefined symbols; zero panic/unwrap relocations.
