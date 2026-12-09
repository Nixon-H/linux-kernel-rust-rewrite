# DeepSeek verification report — first 30 entries of `verified_final.txt`

Scope: `/home/ubuntu/w18/verified_final.txt` lines 1–30. All 30 are audited.
For each: Rust source vs original C (all C files present; no NO_C entries).
Evidence gathered from `/home/ubuntu/kernel2c` (source), `/home/ubuntu/k2c-build`
(build tree, `.config`, generated `rustc_cfg`, archives, `vmlinux`), and headers.

## Verdict summary

| Count | Verdict |
|-------|---------|
| 18 | FAITHFUL |
| 12 | DIVERGENT |
| 0 | NO_C |

## Per-file table

| file | verdict | concrete divergence / fix |
|------|---------|---------------------------|
| arch/x86/entry/common_rust.rs | DIVERGENT | Line 8 `EVENT_TYPE_EXTINT = 1`; C `arch/x86/include/asm/trapnr.h:8` defines `EVENT_TYPE_EXTINT = 0`. With VMX the extint path (`event_type == 0`) falls through to the NMI branch, so external interrupts are handled as NMIs. Fix to 0. (Also whole body is `#[cfg(any(CONFIG_KVM_INTEL,...))]` and `CONFIG_KVM` is off, so the object is empty in this config.) |
| arch/x86/lib/csum-partial_64_rust.rs | FAITHFUL | Carry-fold, ror64 finalize, 40B chunks, `len&7` tail and `csum_fold` match C arithmetic. |
| arch/x86/lib/misc_rust.rs | FAITHFUL | `num_digits` loop/sign handling equivalent (`wrapping_neg` == C two's-complement negate). |
| arch/x86/lib/msr-reg-export_rust.rs | FAITHFUL | Re-emits `EXPORT_SYMBOL` (non-GPL) for `rdmsr_safe_regs`/`wrmsr_safe_regs`, matching C. |
| arch/x86/lib/pc-conf-reg_rust.rs | FAITHFUL (caveat) | `zeroed()` matches `__RAW_SPIN_LOCK_UNLOCKED` only because `DEBUG_SPINLOCK`/`DEBUG_LOCK_ALLOC` are off in this config; would be wrong if either is enabled (magic/owner/dep_map.name). |
| crypto/asymmetric_keys/signature_rust.rs | DIVERGENT | ABI-broken private structs: `struct key` (lines 12–16) puts `type_` at offset 0 and `payload` immediately after, but real `struct key` (include/linux/key.h:201) has `type` inside `keyring_index_key` far later and `payload` after that. `asymmetric_key_subtype` (lines 23–27) declares only `query`/`verify_signature` at offsets 0/8, but the real struct (include/keys/asymmetric-subtype.h:24) has owner/name/name_len/describe/destroy before `query`. `public_key_signature` uses `auth_ids[2]` and omits `s_size`/`m_size`, so `m_free` and the loop count are read at the wrong offsets (auth_ids is 3). Result: wrong function pointers, leaked `auth_ids[2]`, wrong `m_free`. Must use generated bindings / correct field order. |
| crypto/krb5/rfc3962_aes_rust.rs | DIVERGENT | `struct krb5_enctype` layout does not match include/crypto/krb5.h:87. C field order after the 5 strings is block_len, conf_len, cksum_len, key_bytes, key_len, hash_len, prf_len, Kc_len, Ke_len, Ki_len (all `u16`), then `keyed_cksum`, then `profile`, then `random_to_key`. Rust (lines 23–47) uses `u32` widths, reorders to key_bytes,key_len,Kc_len,Ke_len,Ki_len,block_len,conf_len,cksum_len,hash_len,prf_len, and swaps `random_to_key` before `profile`. Every field after the strings is at the wrong offset/width; the two exported enctype descriptors are corrupted. Fix the struct to the exact C layout/order/types. |
| drivers/acpi/acpica/rsmemory_rust.rs | DIVERGENT | Multiple table-encoding bugs: (1) `acpi_rsconvert_info` (lines 4–10) is `u8,u8,u16,u32` (12 bytes, padded) but C (`acresrc.h:32`) is `u8 opcode,u8 resource_offset,u8 aml_offset,u8 value` (4 bytes) — all tables mis-laid-out. (2) `ACPI_RESOURCE_NAME_VENDOR_SMALL` line 96 = `0x0E`; C is `0x70` (`aclocal.h:1119`). (3) INITGET `offset` uses `size_of::<T>()` without `ACPI_RS_SIZE_NO_DATA` (+8); C `ACPI_RS_SIZE` = 8 + sizeof (acrestyp.h:691). (4) Rust `acpi_resource_vendor.byte_data` is `[u8;1]` giving sizeof 4 vs C flexible-array sizeof 2. These corrupt `acpi_rs_convert_memory24/32/fixed_memory32` and the vendor tables. |
| drivers/acpi/acpica/utascii_rust.rs | FAITHFUL | `valid_nameseg`/`valid_name_char`/`check_and_repair_ascii` match; 0x20–0x7e printability equivalent to kernel `isprint` over u8. |
| drivers/acpi/acpica/utbuffer_rust.rs | DIVERGENT | Line 8 `ACPI_LV_TABLES = 0x0000_0800`; C `include/acpi/acoutput.h:70` is `0x00002000`. `acpi_ut_debug_dump_buffer` gates on the wrong bit, so table dumps fire on the wrong debug level. Fix constant to 0x2000. |
| drivers/acpi/acpica/utcksum_rust.rs | DIVERGENT | Line 8 `AE_BAD_CHECKSUM = 0x001F`; C is `EXCEP_TBL(0x0003)` = `0x2003` (`acexcep.h`). Unreachable only because `ACPI_CHECKSUM_ABORT` is false; still a wrong return code. Similarly the `original_checksum - checksum` argument is fine. Fix constant. |
| drivers/acpi/acpica/uthex_rust.rs | DIVERGENT | Line 19 `AE_BAD_HEX_CONSTANT = 0x000F`; C is `EXCEP_PGM(0x0005)` = `0x1005` (`acexcep.h:116`). Reached whenever a non-hex char is seen — wrong status returned to callers. Fix constant. |
| drivers/acpi/acpica/utstring_rust.rs | DIVERGENT | `acpi_ut_repair_name` (lines 128–139) emits the repair notice via `acpi_os_printf`; C uses `ACPI_WARNING(acpi_warning)` and has a separate `ACPI_DEBUG_PRINT` branch when `enable_interpreter_slack` (utstring.c:166–179). Warning path/level and the slack branch differ. Use `acpi_warning` with `AE_INFO` semantics and add the debug branch. |
| drivers/acpi/debugfs_rust.rs | FAITHFUL | `acpi_debugfs_dir` exported GPL, `acpi_debugfs_init` creates the `acpi` dir. Matches. |
| drivers/acpi/reboot_rust.rs | FAITHFUL | Constants (`ACPI_FADT_RESET_REGISTER` 1<<10, space ids 0/1/2), PCI_DEVFN encoding, `acpi_reset`, and 15 ms delay all match. |
| drivers/acpi/thermal_lib_rust.rs | DIVERGENT (minor) | `acpi_handle_debug` in C is compiled out with this config (`!DYNAMIC_DEBUG`, no `DEBUG` → the `if(0)` no-op branch at include/linux/acpi.h:1332). Rust unconditionally calls `acpi_handle_printk(KERN_DEBUG,...)` (lines 46, 62), emitting messages C never prints. Also note `deci_kelvin_to_millicelsius` computed in i32 vs C `long` (safe for the 2180–4480 range). |
| drivers/base/container_rust.rs | FAITHFUL | `container_dev`/`to_container_dev` container_of emulation, `container_subsys` fields and `subsys_system_register` match. |
| drivers/base/firmware_loader/builtin/main_rust.rs | FAITHFUL | `__start/__end_builtin_fw` iteration, size==0 reject, copy/`firmware_is_builtin` semantics match. |
| drivers/base/firmware_rust.rs | FAITHFUL | `firmware_kobj` GPL export and `firmware_init` NULL→-ENOMEM match. (Duplicate `#[no_mangle]` is only an unused-attribute warning.) |
| drivers/base/init_rust.rs | FAITHFUL (caveat) | All 16 calls present in order; `of_core_init`/`hypervisor_init`/`memory_dev_init` guarded by cfg, matching the C static-inline stubs. `memory_dev_init` declared returning `c_int` vs C `void` (return ignored; ABI-compatible). |
| drivers/base/module_rust.rs | FAITHFUL (caveat) | Logic/error unwinding matches C. Caveat: `mutex_init_generic` exists only under `#ifndef CONFIG_DEBUG_LOCK_ALLOC`; with lockdep enabled this would fail to link. Also the static `lock_class_key` is initialized but never passed. |
| drivers/base/power/generic_ops_rust.rs | FAITHFUL | `CALL_PM_OP` equivalent; `prepare`/`complete` left unexported as in C, others `EXPORT_SYMBOL_GPL`. |
| drivers/base/test/root-device-test_rust.rs | DIVERGENT | Stub only: defines `TestPriv` and `DEVICE_NAME` and stops (comment admits "best-effort structural port"). No `root_device_devm_init`, no test cases, no `kunit_test_suite`, no module metadata. It cannot replace the C object. |
| drivers/gpu/drm/display/drm_display_helper_mod_rust.rs | FAITHFUL | `module!` init calls `drm_dp_aux_dev_init` (no-op when chardev off), exit in `Drop`; name/license matched. |
| drivers/gpu/drm/drm_bridge_helper_rust.rs | DIVERGENT | Private struct offsets are wrong; confirmed by objdump. C reads `bridge->encoder` at 0x60 (`mov 0x60(%rdi)`), `dev->mode_config` at 0x168 (`mov $0x168; add (%r15)`), `connector->state` at 0x7b8; Rust reads encoder at 0 (`mov (%rdi)`), mode_config at 0, and state at 0. Because `struct drm_bridge` starts with `struct drm_private_obj base`, `drm_device` has many fields before `mode_config`, and `drm_connector` has many before `state`, the Rust port locks/dereferences the wrong memory. Must use the real (generated) struct layouts. |
| drivers/gpu/drm/drm_buddy_rust.rs | FAITHFUL (caveat) | Masks (GENMASK 63:12 / 5:0) and print logic match; `driver_lock_held` is a no-op, dropping the C `gpu_buddy_driver_lock_held` lockdep assertion (debug-only). |
| drivers/gpu/drm/drm_timeout_rust.rs | FAITHFUL | abs/rel conversion, clamp to `MAX_SCHEDULE_TIMEOUT-1` and `MAX_JIFFY_OFFSET`, split secs/rem all match. |
| drivers/gpu/drm/i915/i915_mmio_range_rust.rs | FAITHFUL | Terminator/range scan identical. |
| drivers/gpu/drm/i915/i915_user_extensions_rust.rs | DIVERGENT (minor) | `array_index_nospec` (lines 44–48) is reimplemented as plain `index & mask` with no speculation barrier; the C macro (include/linux/nospec.h) emits the `lfence`/asm barrier. The Spectre-v1 mitigation is removed. `overflows_type(next,uintptr_t)` reduces to a never-true check on x86-64, which matches C there. |
| drivers/net/wireless/intel/iwlwifi/mvm/tests/module_rust.rs | FAITHFUL | Emits `license=GPL\0` and `description=kunit tests for iwlmvm\0` in `.modinfo`, matching the C `MODULE_LICENSE`/`MODULE_DESCRIPTION`. (Correct length/termination.) |

## Top divergences (ordered by severity)

1. `arch/x86/entry/common_rust.rs:8` — `EVENT_TYPE_EXTINT` is 1, must be 0; extint interrupts get routed down the NMI path.
2. `drivers/acpi/acpica/rsmemory_rust.rs:4-10, 96, 130-133` — conversion-table struct is the wrong size/layout (u8,u8,u16,u32 vs u8×4), `VENDOR_SMALL` is 0x0E vs 0x70, and INITGET sizes omit the +8 `ACPI_RS_SIZE_NO_DATA`; all memory/vendor tables are corrupt.
3. `crypto/asymmetric_keys/signature_rust.rs:12-35` — `key`, `asymmetric_key_subtype`, and `public_key_signature` field offsets/sizes are all wrong (fn-ptr reads at offset 0, auth_ids[2] instead of [3], missing s_size/m_size); leaks and wrong calls.
4. `crypto/krb5/rfc3962_aes_rust.rs:23-47` — `krb5_enctype` uses u32 instead of u16, wrong field order, and swapped `random_to_key`/`profile`; both exported descriptors are malformed.
5. `drivers/gpu/drm/drm_bridge_helper_rust.rs:5-33` — struct offsets wrong (encoder 0 vs 0x60, mode_config 0 vs 0x168, connector.state 0 vs 0x7b8), proven by objdump; locks/reads wrong memory.

## Integration caveat (important, not a per-file verdict)

The current `/home/ubuntu/k2c-build` archives contain the **C** objects for all 30
files (e.g. `drivers/acpi/acpica/rsmemory.o`, `utbuffer.o`, `drm_bridge_helper.o`),
not the `_rust.o` variants, and `/home/ubuntu/kernel2c` Makefiles reference the C
stems for these first 30. `verified_final.txt` was generated 2026-12-07 15:20 by
`w18/verified_final.py` (obj-exists + Makefile-ref check); it is now stale relative
to the tree. So "passed clean build + boot" does not currently mean these Rust
objects are linked — the evidence predates the revert to C objects. The semantic
findings above stand on the source comparison regardless of link status.

## Not audited
None within the first 30 entries — all 30 were read and compared. Entries 31–139
were out of scope for this pass.
