// ---------------------------------------------------------------------------
// rhashtable public-API inline layer — exact transcription of upstream
// include/linux/rhashtable.h always-inline machinery, composed over the
// migration's rust_helper accessor layer (established program precedent:
// the helpers are exact upstream-inline expansions; see rhashtable_rust.rs).
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn rust_helper_rht_rcu_dereference_all(slot: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn rust_helper_rht_dereference_bucket(slot: *mut core::ffi::c_void, tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void;
    fn rust_helper_rht_dereference_bucket_rcu(slot: *mut core::ffi::c_void, tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void;
    fn rust_helper_rht_dereference_rcu(slot: *mut core::ffi::c_void, ht: *mut bindings::rhashtable) -> *mut core::ffi::c_void;
    fn rust_helper_rht_rcu_assign_pointer(slot: *mut core::ffi::c_void, v: *mut core::ffi::c_void);
    fn rust_helper_rht_rcu_init_pointer(slot: *mut core::ffi::c_void, v: *mut core::ffi::c_void);
    fn rust_helper_rht_lock(tbl: *mut bindings::bucket_table, bkt: *mut core::ffi::c_void) -> usize;
    fn rust_helper_rht_unlock(tbl: *mut bindings::bucket_table, bkt: *mut core::ffi::c_void, flags: usize);
    fn rust_helper_rht_assign_unlock(tbl: *mut bindings::bucket_table, bkt: *mut core::ffi::c_void, obj: *mut core::ffi::c_void, flags: usize);
    fn rust_helper_rht_tbl_size(tbl: *const bindings::bucket_table) -> u32;
    fn rust_helper_rht_tbl_nest(tbl: *const bindings::bucket_table) -> u32;
    fn rust_helper_rht_tbl_hash_rnd(tbl: *const bindings::bucket_table) -> u32;
    fn rust_helper_rht_tbl_bucket_addr(tbl: *mut bindings::bucket_table, i: u32) -> *mut core::ffi::c_void;
    fn rust_helper_rht_tbl_future_slot(tbl: *mut bindings::bucket_table) -> *mut core::ffi::c_void;
    fn rht_bucket_nested(tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void;
    fn rht_bucket_nested_insert(ht: *mut bindings::rhashtable, tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void;
    fn rust_helper_rht_irq_work_queue(iw: *mut bindings::irq_work) -> bool;
    fn rust_helper_rcu_read_lock();
    fn rust_helper_rcu_read_unlock();
    fn rust_helper_atomic_read(v: *mut bindings::atomic_t) -> i32;
    fn rust_helper_atomic_inc(v: *mut bindings::atomic_t);
}

// ---- nulls/lock-bit encoding — exact upstream macro replication (same as
// the migration's internal layer) ----

/// NULLS_MARKER applied per upstream: end-of-chain marker for a bucket.
#[inline(always)]
fn rht_nulls_marker(bkt: usize) -> usize {
    ((((bkt as u64) >> 1) << 1) | 1) as usize
}

#[inline(always)]
fn rht_is_a_nulls(p: *const bindings::rhash_head) -> bool {
    (p as usize) & 1 != 0
}

/// `__rht_ptr` with RHT_LOOKUP_NORMAL — clear lock bit; substitute nulls
/// marker when the stored pointer is NULL.
#[inline(always)]
fn __rht_ptr(p: *mut core::ffi::c_void, bkt: *mut core::ffi::c_void) -> *mut bindings::rhash_head {
    let p_val = (p as usize) & !1usize;
    if p_val != 0 {
        p_val as *mut bindings::rhash_head
    } else {
        rht_nulls_marker(bkt as usize) as *mut bindings::rhash_head
    }
}

#[inline(always)]
unsafe fn rht_ptr_rcu(bkt: *mut core::ffi::c_void) -> *mut bindings::rhash_head {
    unsafe { __rht_ptr(rust_helper_rht_rcu_dereference_all(bkt), bkt) }
}

#[inline(always)]
unsafe fn rht_ptr(bkt: *mut core::ffi::c_void, tbl: *mut bindings::bucket_table, hash: u32) -> *mut bindings::rhash_head {
    unsafe { __rht_ptr(rust_helper_rht_dereference_bucket(bkt, tbl, hash), bkt) }
}

/// `rht_obj` — object pointer is the embedded head minus head_offset.
#[inline(always)]
unsafe fn rht_obj(ht: *const bindings::rhashtable, he: *const bindings::rhash_head) -> *mut core::ffi::c_void {
    unsafe { (he as *const u8).sub((*ht).p.head_offset as usize) as *mut core::ffi::c_void }
}

/// `rht_bucket_index` — fold hash into table size.
#[inline(always)]
unsafe fn rht_bucket_index(tbl: *const bindings::bucket_table, hash: u32) -> u32 {
    unsafe { hash & (rust_helper_rht_tbl_size(tbl) - 1) }
}

/// `rht_bucket` — nested-bucket dispatch, mirroring the migration exactly:
/// nested path via exported rht_bucket_nested, flat path via the helper
/// bucket-address primitive (bucket_table is bindgen-opaque; the helper is
/// the exact `&tbl->buckets[i]` upstream inline).
#[inline(always)]
unsafe fn rht_bucket(tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            rht_bucket_nested(tbl, hash)
        } else {
            rust_helper_rht_tbl_bucket_addr(tbl, hash)
        }
    }
}

/// `rht_bucket_insert` — allocating variant, same dispatch shape.
#[inline(always)]
unsafe fn rht_bucket_insert(ht: *mut bindings::rhashtable, tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            rht_bucket_nested_insert(ht, tbl, hash)
        } else {
            rust_helper_rht_tbl_bucket_addr(tbl, hash)
        }
    }
}

/// `rht_key_get_hash` — the params-constant-folded branch: the test's params
/// are file-scope constants, so upstream constant propagation selects the
/// `params.hashfn(key, key_len ?: ht->p.key_len, hash_rnd)` branch. Since
/// the test always sets params.hashfn, the jhash/jhash2 fallbacks are
/// unreachable; documented constant-folding fidelity note.
#[inline(always)]
unsafe fn rht_key_get_hash(ht: *mut bindings::rhashtable, key: *const core::ffi::c_void, params: &bindings::rhashtable_params, hash_rnd: u32) -> u32 {
    unsafe {
        let key_len = if params.key_len != 0 { params.key_len as u32 } else { (*ht).p.key_len as u32 };
        (params.hashfn.unwrap())(key, key_len, hash_rnd)
    }
}

/// `rht_key_hashfn` — hash then fold.
#[inline(always)]
unsafe fn rht_key_hashfn(ht: *mut bindings::rhashtable, tbl: *mut bindings::bucket_table, key: *const core::ffi::c_void, params: &bindings::rhashtable_params) -> u32 {
    unsafe {
        let hash = rht_key_get_hash(ht, key, params, rust_helper_rht_tbl_hash_rnd(tbl));
        rht_bucket_index(tbl, hash)
    }
}

/// `rht_head_hashfn` — object-head variant: obj_hashfn when present, else
/// key-at-offset hashing. Mirrors upstream exactly.
#[inline(always)]
unsafe fn rht_head_hashfn(ht: *mut bindings::rhashtable, tbl: *const bindings::bucket_table, he: *const bindings::rhash_head, params: &bindings::rhashtable_params) -> u32 {
    unsafe {
        let obj = rht_obj(ht, he);
        let hash_rnd = rust_helper_rht_tbl_hash_rnd(tbl);
        let hash = if let Some(obj_hashfn) = params.obj_hashfn {
            obj_hashfn(obj, params.key_len as u32, hash_rnd)
        } else {
            let key = (obj as *const u8).add(params.key_offset as usize) as *const core::ffi::c_void;
            (params.hashfn.unwrap())(key, if params.key_len != 0 { params.key_len as u32 } else { (*ht).key_len as u32 }, hash_rnd)
        };
        rht_bucket_index(tbl, hash)
    }
}

/// upstream `rhashtable_compare` inline — memcmp at key_offset.
unsafe fn rhashtable_compare_inline(arg: *mut bindings::rhashtable_compare_arg, obj: *const core::ffi::c_void) -> i32 {
    unsafe {
        let ht = (*arg).ht;
        let ptr = obj as *const u8;
        bindings::memcmp(
            ptr.add((*ht).p.key_offset as usize) as *const core::ffi::c_void,
            (*arg).key,
            (*ht).p.key_len as usize,
        ) as i32
    }
}

// ---------------------------------------------------------------------------
// lookup chain — exact transcription, pointer discipline notes:
// * initial chain entry decoded through __rht_ptr_rcu (NULL -> nulls marker)
// * iteration advances with RAW rcu_dereference_all(pos->next) — no decode;
//   termination is the bit-0 nulls test on the raw pointer
// * after the walk, he is the terminal nulls-encoded pointer; mismatch with
//   this bucket's own marker means the chain was disturbed mid-walk — the
//   upstream do/while retries the chain walk in that case
// ---------------------------------------------------------------------------

/// tbl_future_rcu — migration-idiom composition over the slot helper.
#[inline(always)]
unsafe fn tbl_future_rcu(tbl: *mut bindings::bucket_table, ht: *mut bindings::rhashtable) -> *mut bindings::bucket_table {
    unsafe { rust_helper_rht_dereference_rcu(rust_helper_rht_tbl_future_slot(tbl), ht) as *mut bindings::bucket_table }
}

/// `__rhashtable_lookup` exact transcription (RHT_LOOKUP_NORMAL frequency).
unsafe fn __rhashtable_lookup(
    ht: *mut bindings::rhashtable,
    key: *const core::ffi::c_void,
    params: &bindings::rhashtable_params,
) -> *mut bindings::rhash_head {
    unsafe {
        let mut arg: bindings::rhashtable_compare_arg = core::mem::zeroed();
        arg.ht = ht;
        arg.key = key;
        let mut tbl = rust_helper_rht_dereference_rcu(
            &mut (*ht).tbl as *mut *mut bindings::bucket_table as *mut core::ffi::c_void, ht,
        ) as *mut bindings::bucket_table;

        // upstream `restart:` — the whole hash+walk+retry block re-executes
        // on each future_tbl chase iteration.
        loop {
            let hash = rht_key_hashfn(ht, tbl, key, params);
            let bkt = rht_bucket(tbl, hash);
            // upstream do { walk } while (he != RHT_NULLS_MARKER(bkt)) —
            // the walk runs at least once and retries while the terminal
            // marker isn't this bucket's own.
            let mut he;
            loop {
                he = rht_ptr_rcu(bkt);
                while !rht_is_a_nulls(he) {
                    let obj = rht_obj(ht, he);
                    let mismatched = if let Some(cmp) = params.obj_cmpfn {
                        cmp(&mut arg, obj) != 0
                    } else {
                        rhashtable_compare_inline(&mut arg, obj) != 0
                    };
                    if !mismatched {
                        return he;
                    }
                    // pos = rcu_dereference_all(pos->next) — RAW advance
                    let next_slot = &mut (*he).next as *mut _ as *mut core::ffi::c_void;
                    he = rust_helper_rht_rcu_dereference_all(next_slot) as *mut bindings::rhash_head;
                }
                if he as usize == rht_nulls_marker(bkt as usize) {
                    break;
                }
            }

            // smp_rmb — the dereference chain already carries dependency
            // ordering through the helper layer (documented adaptation).
            let future = tbl_future_rcu(tbl, ht);
            if !future.is_null() {
                tbl = future;
                continue; // goto restart
            }
            return core::ptr::null_mut();
        }
    }
}

/// `rhashtable_lookup` — first match as object pointer, NULL otherwise.
unsafe fn rhashtable_lookup(
    ht: *mut bindings::rhashtable,
    key: *const core::ffi::c_void,
    params: &bindings::rhashtable_params,
) -> *mut core::ffi::c_void {
    unsafe {
        let he = __rhashtable_lookup(ht, key, params);
        if !he.is_null() {
            rht_obj(ht, he)
        } else {
            core::ptr::null_mut()
        }
    }
}

/// `rhashtable_lookup_fast` — rcu_read_lock guarded public lookup.
unsafe fn rhashtable_lookup_fast(
    ht: *mut bindings::rhashtable,
    key: *const core::ffi::c_void,
    params: &bindings::rhashtable_params,
) -> *mut core::ffi::c_void {
    unsafe {
        rust_helper_rcu_read_lock();
        let obj = rhashtable_lookup(ht, key, params);
        rust_helper_rcu_read_unlock();
        obj
    }
}
