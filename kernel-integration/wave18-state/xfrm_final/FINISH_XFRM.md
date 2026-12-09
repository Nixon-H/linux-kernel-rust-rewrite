# Finishing xfrm_state.c after VM loss

The VM died with its disk full. All source blocks are preserved here.

Corrected final block for xfrm_state_find and helpers: block_g_fixed.rs
(flowi fields under __fl_common, bool returns from xfrm_selector_match /
km->is_alive, !selector_match for the error path).

To finish on any reachable Linux tree with the wave-18 build setup:

1. cd /home/ubuntu/kernel2
2. Re-append the blocks in order if the file is older than this directory:
   block_e.rs (audit), block_f1.rs (timers + alloc), block_f2.rs (locate/acq/
   add/update), block_f3.rs (gc/hash-resize/init/fini/user_policy),
   block_g_fixed.rs (xfrm_state_find).
   Each block was verified incrementally with:
     python3 -I /home/ubuntu/w18/chk_one.py net/xfrm/xfrm_state_rust.rs \
        /home/ubuntu/kernel2/net/xfrm/xfrm_state_rust.rs
3. cp net/xfrm/xfrm_state_rust.rs /home/ubuntu/kernel2c/net/xfrm/
4. cd /home/ubuntu/kernel2c
   make O=/home/ubuntu/k2c-build LLVM=1 -j4 net/xfrm/xfrm_state_rust.o
   make O=/home/ubuntu/k2c-build LLVM=1 -j4 vmlinux
   The previous link failed with exactly one undefined symbol
   (xfrm_state_find); block_g_fixed.rs supplies it.
5. If the link succeeds, the C xfrm_state.o is fully replaced by Rust in that
   image. Keep the Makefile edit that swaps xfrm_state.o -> xfrm_state_rust.o.

Disk notes: the VM hit 0 bytes. Free at least 2 GB before a vmlinux link.
