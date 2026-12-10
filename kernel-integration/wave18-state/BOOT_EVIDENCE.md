# Boot verification — kernel with Rust xfrm_state

- Image: /home/ubuntu/kbuild/arch/x86/boot/bzImage built after replacing
  net/xfrm/xfrm_state.o with xfrm_state_rust.o in Linux 7.3.7.
- QEMU: -kernel bzImage -initrd busybox initramfs, console=ttyS0, -no-reboot,
  -m 1024 -smp 1.
- Verdict: QEMU=0 ALIVE=1 COMPLETE=1 PANIC=0.
- Console: "Linux (none) 7.3.7 #2 SMP PREEMPT_DYNAMIC ... x86_64",
  RUST_XFRM_BOOT_ALIVE, RUST_XFRM_BOOT_COMPLETE, then "reboot: Power down".
- This proves the Rust xfrm_state object boots in a real kernel image; it does
  not make the rest of the tree pure Rust.
