# Auxiliary bindings experiment (2026-12-10)

Goal: expose subsystem types (RDMA, GPIO, DMAengine, cpuidle, ...) that cannot be
added to the single umbrella bindings_helper.h because they conflict inside one
translation unit (uapi typedef redefinitions, sh_clk/nfs_xdr clashes).

Implemented:
- rust/bindings/aux_helper.h — separate bindgen TU.
- bindgen invoked with the exact kernel command captured from kbuild
  (scripts in aux/), producing bindings_aux_generated.rs (~173k lines) with
  ib_device, dma_chan, gpio_chip, cpuidle_device, etc.
- rust/bindings/lib.rs module + selective re-export mechanism.

Blocked on:
- The main bindgen parameter set blocklists __kernel_size_t, which aux needs.
- Aux still emits functions that trip hard errors (E0530 param/static shadowing,
  E0428 duplicate consts) unless a custom flag set is designed.
- Selective re-export must exclude names already in main bindings (done) and
  verify each exported item exists at top level (in progress).

State: main bindings restored to a compiling set; prepare rc=0; 322 inline
wrappers active; compile measurement unchanged (4905/37,078).
