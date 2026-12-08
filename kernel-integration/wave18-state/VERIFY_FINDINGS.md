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
