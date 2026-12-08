# Independent 1:1 audit findings (2026-12-08)

Auditor: direct semantic review (native subagents unavailable in this harness:
the router rejects agent models with HTTP 400 invalid model name).

## net/sched/act_meta_skbprio.c — BROKEN (would not compile)
- Uses `bindings::tcf_meta_ops`, `bindings::register_ife_op`,
  `bindings::unregister_ife_op`, `bindings::IFE_META_PRIO`,
  `bindings::NLA_U32`, `bindings::ife_check_meta_u32`,
  `bindings::ife_encode_meta_u32`, `bindings::get_unaligned_be32`.
  None of these are in generated bindings: `tc_ife.h` and `unaligned.h`
  are not in bindings_helper.h, and `get_unaligned_be32` is a macro.
- `IFE_PRIO_OPS.owner` is null; C sets `THIS_MODULE`, which is what keeps the
  module alive while its ops are registered.
- Struct initializer includes `release`/`validate` fields that must match the
  kernel's `tcf_meta_ops`; they could not be confirmed because the type is not
  bound.

## drivers/media/rc/keymaps/rc-genius-tvgo-a11mce.c — PARTIAL / module-broken
- Keycodes verified against input-event-codes.h: all 32 (scancode, keycode)
  pairs and the map name `rc-genius-tvgo-a11mce` are correct.
- Init/exit use `#[link_section = ".initcall6.init"]` / `.exitcall.exit`.
  Those sections are honoured only for built-ins. This keymap is normally
  `obj-m`; as a module the initcall section is ignored and the map would never
  register. C uses `module_init/module_exit`.
- The static map is zero-initialized and filled at init time instead of being a
  fully initialized `static` object; harmless as written but not 1:1.
- No `#[no_mangle]` issue (init/exit carry it), but the section typing should
  be replaced with the `module!` macro for module builds.

Recommendation: both drafts need repair (bindings exposure for tc_ife.h and a
local get_unaligned_be32 port; module_init semantics for rc keymaps).

## Automated bindings audit across the whole draft corpus (2026-12-08 08:22 UTC)

Method: extract every identifier referenced as `bindings::X` (plus `use
kernel::bindings::{...}` imports) from each draft and compare against the
identifiers actually present in the generated bindings of the current build.

- drafts scanned: 10,681
- drafts whose every binding reference exists: **1,496**
- drafts referencing at least one missing binding: **5,365**
- distinct missing symbols: 16,167
- most frequent: devm_kzalloc (297), platform_driver_register (240),
  rust_helper_kzalloc (216), __this_module (212), regmap_config (211),
  clk_ops (176), irqreturn_t (174), clk_hw (148), kzalloc (132), spi_device
  (111), dev_printk (107), rust_helper_spin_lock_irqsave/unlock_irqrestore
  (102 each), of_node_put (101), KEY_VOLUMEUP/DOWN (~100 each), kmalloc (96),
  nvkm_device (93), spi_driver (90).

Interpretation: a large share of drafts call raw C APIs that the kernel Rust
bindings do not expose (inline helpers, macros such as kzalloc/devm_kzalloc,
and driver-private types). Those drafts cannot compile as written. This is a
1:1 problem of *porting strategy*, not of the model's fidelity alone: the
correct port either routes through `rust_helper_*` wrappers, through the
kernel crate's safe abstractions, or mirrors driver-private structs locally.
The audit is stored as `w18/binding_audit.json` and is the worklist for repair
waves and for bindings/helper expansion.
