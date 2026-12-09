# xfrm_state.c port status (2026-12-10)

Honest correction: earlier `apply_chunk2` used `chk_one.py`, which compiled the
stale `kernel2c` copy instead of the edited `kernel2` file. Every prior
"compile-verified" claim from that path was therefore not evidence about the
draft. Both scripts are fixed; `chk_one.py` now compiles the exact file given.

Current state of `net/xfrm/xfrm_state_rust.rs`:
- 54 of 60 config-active functions implemented, compiled with kbuild's real
  rustc command line against freshly generated bindings (rc=0).
- Added in this pass: real hash keys (dst/src/spi/seq), SPI lookup, refcount
  hold/put/rcu-hold, kern/id-proto predicates, tunnel delete, registry
  unregister (km, mode_cbs, type, type_offload), state insertion + genid bump,
  acq-by-seq lookup, SAD getinfo, state free, lookup_byspi, walk init/done,
  update_stats.
- 54 of 60 now compile (added: dev_state_flush, input_state_lookup,
  check_expire, state_flush, state_mtu, state_walk, flush secctx checks).
- 6 remain: state_add, state_alloc, state_fini, state_init, state_update,
  user_policy. All need the file-local timer/gc/hash-resize handlers and the
  netns cache/work initialization layer, which are not yet ported.
- Binding helpers added (C, `__rust_helper`): jhash2/jhash_2words, netdev_put,
  audit_context/get_loginuid/get_sessionid, spin_lock_init, hrtimer_start,
  timer_setup, crypto_aead_blocksize/authsize, xfrm_hash_alloc/free,
  security_xfrm_state_delete, ktime_set, list_del_init, hlist_unhashed, net_eq,
  write_pnet, alloc_percpu, get_random_u32_inclusive, kmem_cache_create_args,
  memdup_sockptr, sk_dst_reset, xfrm_pol_put, in_compat_syscall,
  sockptr_is_null.
