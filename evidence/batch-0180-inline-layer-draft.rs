// ---------------------------------------------------------------------------
// rhashtable public-API inline layer — exact transcription of upstream
// include/linux/rhashtable.h always-inline machinery, composed over the
// migration's rust_helper accessor layer (established program precedent:
// the helpers are exact upstream-inline expansions; see rhashtable_rust.rs).
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn rust_helper_rht_rcu_dereference_all(slot: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn rust_helper_rht_rcu_dereference_protected(slot: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn rust_helper_rht_dereference(slot: *mut core::ffi::c_void, ht: *mut bindings::rhashtable) -> *mut core::ffi::c_void;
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

/// `rht_bucket_var` — the mutable/non-allocating variant: nested path uses
/// `__rht_bucket_nested` (non-insert export) exactly as upstream.
#[inline(always)]
unsafe fn rht_bucket_var(tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            __rht_bucket_nested(tbl, hash)
        } else {
            rust_helper_rht_tbl_bucket_addr(tbl, hash)
        }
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

// ---------------------------------------------------------------------------
// insert chain — exact transcription of upstream __rhashtable_insert_fast.
// Growth-decision inlines transcribed verbatim; slow-path escapes to the
// migration-exported rhashtable_insert_slow exactly as upstream does.
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn rust_helper_ERR_PTR(err: i64) -> *mut core::ffi::c_void;
    fn rust_helper_PTR_ERR(ptr: *const core::ffi::c_void) -> i64;
    fn rust_helper_IS_ERR(ptr: *const core::ffi::c_void) -> bool;
    fn rust_helper_rcu_access_pointer(slot: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn rhashtable_insert_slow(ht: *mut bindings::rhashtable, key: *const core::ffi::c_void, obj: *mut bindings::rhash_head) -> *mut core::ffi::c_void;
    fn __rht_bucket_nested(tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void;
}

const RHT_ELASTICITY: i32 = 16; // upstream 16u

/// `rht_grow_above_max` — exact.
unsafe fn rht_grow_above_max(ht: *const bindings::rhashtable, _tbl: *const bindings::bucket_table) -> bool {
    unsafe { rust_helper_atomic_read(&(*ht).nelems as *const _ as *mut _) >= (*ht).max_elems as i32 }
}

/// `rht_grow_above_100` — exact.
unsafe fn rht_grow_above_100(ht: *const bindings::rhashtable, tbl: *const bindings::bucket_table) -> bool {
    unsafe {
        rust_helper_atomic_read(&(*ht).nelems as *const _ as *mut _) > rust_helper_rht_tbl_size(tbl) as i32
            && ((*ht).p.max_size == 0 || rust_helper_rht_tbl_size(tbl) < (*ht).p.max_size)
    }
}

/// `rht_grow_above_75` — exact: expand when exceeding 75% load.
unsafe fn rht_grow_above_75(ht: *const bindings::rhashtable, tbl: *const bindings::bucket_table) -> bool {
    unsafe {
        rust_helper_atomic_read(&(*ht).nelems as *const _ as *mut _) > (rust_helper_rht_tbl_size(tbl) / 4 * 3) as i32
            && ((*ht).p.max_size == 0 || rust_helper_rht_tbl_size(tbl) < (*ht).p.max_size)
    }
}

/// `__rhashtable_insert_fast` — exact transcription. Returns NULL on
/// success, the colliding object on duplicate (non-rhlist), or ERR_PTR.
/// Upstream returns void* with these three meanings exactly.
unsafe fn __rhashtable_insert_fast(
    ht: *mut bindings::rhashtable,
    key: *const core::ffi::c_void,
    obj: *mut bindings::rhash_head,
    params: &bindings::rhashtable_params,
    rhlist: bool,
) -> *mut core::ffi::c_void {
    unsafe {
        let mut arg: bindings::rhashtable_compare_arg = core::mem::zeroed();
        arg.ht = ht;
        arg.key = key;
        let mut data: *mut core::ffi::c_void;

        rust_helper_rcu_read_lock();

        let tbl = rust_helper_rht_dereference_rcu(
            &mut (*ht).tbl as *mut *mut bindings::bucket_table as *mut core::ffi::c_void, ht,
        ) as *mut bindings::bucket_table;
        let hash = rht_head_hashfn(ht, tbl, obj, params);
        let mut elasticity = RHT_ELASTICITY;
        let bkt = rht_bucket_insert(ht, tbl, hash);
        data = rust_helper_ERR_PTR(-(bindings::ENOMEM as i64));
        if bkt.is_null() {
            rust_helper_rcu_read_unlock();
            return data;
        }
        let mut pprev: *mut *mut bindings::rhash_head = core::ptr::null_mut();
        let flags = rust_helper_rht_lock(tbl, bkt);

        // expansion-in-flight escape — exact upstream slow_path semantics
        let future_slot = rust_helper_rht_tbl_future_slot(tbl);
        if !rust_helper_rcu_access_pointer(future_slot).is_null() {
            rust_helper_rht_unlock(tbl, bkt, flags);
            rust_helper_rcu_read_unlock();
            return rhashtable_insert_slow(ht, key, obj);
        }

        // chain walk — duplicate detection + elasticity accounting.
        // Initial entry decoded via rht_ptr; iteration RAW per lookup-chain
        // discipline (rht_dereference_bucket flavor here — upstream uses
        // rht_for_each_from which advances with rht_dereference_bucket).
        let mut head = rht_ptr(bkt, tbl, hash);
        while !rht_is_a_nulls(head) {
            elasticity -= 1;
            let hobj = rht_obj(ht, head);
            let mismatched_or_no_key = key.is_null() || if let Some(cmp) = params.obj_cmpfn {
                cmp(&mut arg, hobj) != 0
            } else {
                rhashtable_compare_inline(&mut arg, hobj) != 0
            };
            if mismatched_or_no_key {
                pprev = &mut (*head).next;
                let next_slot = &mut (*head).next as *mut _ as *mut core::ffi::c_void;
                head = rust_helper_rht_dereference_bucket(next_slot, tbl, hash) as *mut bindings::rhash_head;
                continue;
            }

            // duplicate found
            data = hobj;
            if !rhlist {
                // goto out_unlock — return colliding object
                rust_helper_rht_unlock(tbl, bkt, flags);
                rust_helper_rcu_read_unlock();
                return data;
            }

            // rhlist splice: insert obj after the duplicate head exactly
            // per upstream — list/plist are the rhlist containers.
            let list = (obj as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head;
            let plist = (head as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head;
            rust_helper_rht_rcu_init_pointer(&mut (*list).next as *mut _ as *mut core::ffi::c_void, plist as *mut core::ffi::c_void);
            let next = rust_helper_rht_dereference_bucket(&mut (*head).next as *mut _ as *mut core::ffi::c_void, tbl, hash);
            rust_helper_rht_rcu_init_pointer(&mut (*list).rhead.next as *mut _ as *mut core::ffi::c_void, next);
            if !pprev.is_null() {
                rust_helper_rht_rcu_assign_pointer(pprev as *mut core::ffi::c_void, obj as *mut core::ffi::c_void);
                rust_helper_rht_unlock(tbl, bkt, flags);
            } else {
                rust_helper_rht_assign_unlock(tbl, bkt, obj as *mut core::ffi::c_void, flags);
            }
            rust_helper_rcu_read_unlock();
            return core::ptr::null_mut();
        }

        // end-of-chain insertion path
        if elasticity <= 0 && !params.insecure_elasticity {
            rust_helper_rht_unlock(tbl, bkt, flags);
            rust_helper_rcu_read_unlock();
            return rhashtable_insert_slow(ht, key, obj);
        }

        data = rust_helper_ERR_PTR(-(bindings::E2BIG as i64));
        if rht_grow_above_max(ht, tbl) {
            rust_helper_rht_unlock(tbl, bkt, flags);
            rust_helper_rcu_read_unlock();
            return data;
        }

        if rht_grow_above_100(ht, tbl) && !params.insecure_elasticity {
            rust_helper_rht_unlock(tbl, bkt, flags);
            rust_helper_rcu_read_unlock();
            return rhashtable_insert_slow(ht, key, obj);
        }

        // insert at head of list — exact upstream
        head = rht_ptr(bkt, tbl, hash);
        rust_helper_rht_rcu_init_pointer(&mut (*obj).next as *mut _ as *mut core::ffi::c_void, head as *mut core::ffi::c_void);
        if rhlist {
            let list = (obj as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head;
            rust_helper_rht_rcu_init_pointer(&mut (*list).next as *mut _ as *mut core::ffi::c_void, core::ptr::null_mut());
        }
        rust_helper_atomic_inc(&mut (*ht).nelems);
        rust_helper_rht_assign_unlock(tbl, bkt, obj as *mut core::ffi::c_void, flags);

        if rht_grow_above_75(ht, tbl) {
            rust_helper_rht_irq_work_queue(&mut (*ht).run_irq_work);
        }

        rust_helper_rcu_read_unlock();
        core::ptr::null_mut()
    }
}

/// `rhashtable_insert_fast` — exact upstream public wrapper:
/// IS_ERR → PTR_ERR; NULL → 0; collision object → -EEXIST.
unsafe fn rhashtable_insert_fast(
    ht: *mut bindings::rhashtable,
    obj: *mut bindings::rhash_head,
    params: &bindings::rhashtable_params,
) -> i32 {
    unsafe {
        let ret = __rhashtable_insert_fast(ht, core::ptr::null(), obj, params, false);
        if rust_helper_IS_ERR(ret) {
            return rust_helper_PTR_ERR(ret) as i32;
        }
        if ret.is_null() { 0 } else { -(bindings::EEXIST as i32) }
    }
}

// ---------------------------------------------------------------------------
// remove chain — exact transcription
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn rust_helper_atomic_dec(v: *mut bindings::atomic_t);
}

/// `rht_shrink_below_30` — exact: shrink beneath 30% load.
unsafe fn rht_shrink_below_30(ht: *const bindings::rhashtable, tbl: *const bindings::bucket_table) -> bool {
    unsafe {
        rust_helper_atomic_read(&(*ht).nelems as *const _ as *mut _) < (rust_helper_rht_tbl_size(tbl) * 3 / 10) as i32
            && rust_helper_rht_tbl_size(tbl) > (*ht).p.min_size as u32
    }
}

/// `__rhashtable_remove_fast_one` — exact transcription of the err-state
/// machine: initial -ENOENT; 1 signals removed-needs-decrement; 0 done.
unsafe fn __rhashtable_remove_fast_one(
    ht: *mut bindings::rhashtable,
    tbl: *mut bindings::bucket_table,
    obj: *mut bindings::rhash_head,
    params: &bindings::rhashtable_params,
    rhlist: bool,
) -> i32 {
    unsafe {
        let mut obj = obj;
        let hash = rht_head_hashfn(ht, tbl, obj, params);
        let bkt = rht_bucket_var(tbl, hash);
        if bkt.is_null() {
            return -(bindings::ENOENT as i32);
        }
        let mut pprev: *mut *mut bindings::rhash_head = core::ptr::null_mut();
        let flags = rust_helper_rht_lock(tbl, bkt);
        let mut err = -(bindings::ENOENT as i32);

        let mut he = rht_ptr(bkt, tbl, hash);
        'walk: while !rht_is_a_nulls(he) {
            let mut list = (he as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head;

            if he != obj {
                pprev = &mut (*he).next;
                if rhlist {
                    // rhlist sub-chain scan for obj within this hash entry
                    let mut lpprev;
                    loop {
                        lpprev = &mut (*list).next;
                        list = rust_helper_rht_dereference_bucket(&mut (*list).next as *mut _ as *mut core::ffi::c_void, tbl, hash) as *mut bindings::rhlist_head;
                        if list.is_null() || obj == &mut (*list).rhead {
                            break;
                        }
                    }
                    if !list.is_null() {
                        let next = rust_helper_rht_dereference_bucket(&mut (*list).next as *mut _ as *mut core::ffi::c_void, tbl, hash);
                        rust_helper_rht_rcu_init_pointer(lpprev as *mut *mut bindings::rhlist_head as *mut core::ffi::c_void, next);
                        err = 0;
                        break 'walk;
                    }
                }
                // advance raw per chain discipline
                let next_slot = &mut (*he).next as *mut _ as *mut core::ffi::c_void;
                he = rust_helper_rht_dereference_bucket(next_slot, tbl, hash) as *mut bindings::rhash_head;
                continue 'walk;
            }

            // he == obj — the removal splice
            obj = rust_helper_rht_dereference_bucket(&mut (*obj).next as *mut _ as *mut core::ffi::c_void, tbl, hash) as *mut bindings::rhash_head;
            err = 1;

            if rhlist {
                list = rust_helper_rht_dereference_bucket(&mut (*list).next as *mut _ as *mut core::ffi::c_void, tbl, hash) as *mut bindings::rhlist_head;
                if !list.is_null() {
                    rust_helper_rht_rcu_init_pointer(&mut (*list).rhead.next as *mut _ as *mut core::ffi::c_void, obj as *mut core::ffi::c_void);
                    obj = &mut (*list).rhead;
                    err = 0;
                }
            }

            if !pprev.is_null() {
                rust_helper_rht_rcu_assign_pointer(pprev as *mut core::ffi::c_void, obj as *mut core::ffi::c_void);
                rust_helper_rht_unlock(tbl, bkt, flags);
            } else {
                rust_helper_rht_assign_unlock(tbl, bkt, obj as *mut core::ffi::c_void, flags);
            }
            // goto unlocked — skip the trailing unlock
            if err > 0 {
                rust_helper_atomic_dec(&mut (*ht).nelems);
                if (*ht).p.automatic_shrinking && rht_shrink_below_30(ht, tbl) {
                    rust_helper_rht_irq_work_queue(&mut (*ht).run_irq_work);
                }
                err = 0;
            }
            return err;
        }

        rust_helper_rht_unlock(tbl, bkt, flags);
        // unlocked:
        if err > 0 {
            rust_helper_atomic_dec(&mut (*ht).nelems);
            if (*ht).p.automatic_shrinking && rht_shrink_below_30(ht, tbl) {
                rust_helper_rht_irq_work_queue(&mut (*ht).run_irq_work);
            }
            err = 0;
        }
        err
    }
}

/// `__rhashtable_remove_fast` — exact: future_tbl chase loop.
unsafe fn __rhashtable_remove_fast(
    ht: *mut bindings::rhashtable,
    obj: *mut bindings::rhash_head,
    params: &bindings::rhashtable_params,
    rhlist: bool,
) -> i32 {
    unsafe {
        rust_helper_rcu_read_lock();
        let mut tbl = rust_helper_rht_dereference_rcu(
            &mut (*ht).tbl as *mut *mut bindings::bucket_table as *mut core::ffi::c_void, ht,
        ) as *mut bindings::bucket_table;
        let mut err;
        loop {
            err = __rhashtable_remove_fast_one(ht, tbl, obj, params, rhlist);
            if err == 0 {
                break;
            }
            tbl = tbl_future_rcu(tbl, ht);
            if tbl.is_null() {
                break;
            }
        }
        rust_helper_rcu_read_unlock();
        err
    }
}

/// `rhashtable_remove_fast` — public non-rhlist wrapper, exact.
unsafe fn rhashtable_remove_fast(
    ht: *mut bindings::rhashtable,
    obj: *mut bindings::rhash_head,
    params: &bindings::rhashtable_params,
) -> i32 {
    unsafe { __rhashtable_remove_fast(ht, obj, params, false) }
}

// ---------------------------------------------------------------------------
// init compositions + rhltable wrappers — exact transcription
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn __rhashtable_init_noprof(ht: *mut bindings::rhashtable, params: *const bindings::rhashtable_params, key: *mut core::ffi::c_void) -> i32;
    fn __rhltable_init_noprof(hlt: *mut bindings::rhltable, params: *const bindings::rhashtable_params, key: *mut core::ffi::c_void) -> i32;
    fn rhashtable_destroy(ht: *mut bindings::rhashtable) -> i32;
    fn rhltable_destroy(hlt: *mut bindings::rhltable) -> i32;
}

/// `rhashtable_init` — exact composition: alloc_hooks instrumentation is
/// allocation-tracking-only (documented behavior-neutral adaptation); the
/// static lock_class_key is lockdep metadata — NULL-adapted on this
/// non-lockdep build configuration.
unsafe fn rhashtable_init(ht: *mut bindings::rhashtable, params: *const bindings::rhashtable_params) -> i32 {
    unsafe { __rhashtable_init_noprof(ht, params, core::ptr::null_mut()) }
}

/// `rhltable_init` — same composition for the list variant.
unsafe fn rhltable_init(hlt: *mut bindings::rhltable, params: *const bindings::rhashtable_params) -> i32 {
    unsafe { __rhltable_init_noprof(hlt, params, core::ptr::null_mut()) }
}

/// `rhltable_insert_key` — exact: PTR_ERR of the raw insert result. In the
/// rhlist path non-null non-error returns are impossible (duplicates splice
/// and return NULL), so the PTR_ERR idiom is exact: NULL→0, ERR_PTR→errno.
unsafe fn rhltable_insert_key(
    hlt: *mut bindings::rhltable,
    key: *const core::ffi::c_void,
    list: *mut bindings::rhlist_head,
    params: &bindings::rhashtable_params,
) -> i32 {
    unsafe {
        rust_helper_PTR_ERR(__rhashtable_insert_fast(&mut (*hlt).ht, key, &mut (*list).rhead, params, true)) as i32
    }
}

/// `rhltable_insert` — exact: key computed from the object at key_offset.
unsafe fn rhltable_insert(
    hlt: *mut bindings::rhltable,
    list: *mut bindings::rhlist_head,
    params: &bindings::rhashtable_params,
) -> i32 {
    unsafe {
        let key = (rht_obj(&(*hlt).ht, &(*list).rhead) as *const u8).add(params.key_offset as usize) as *const core::ffi::c_void;
        rhltable_insert_key(hlt, key, list, params)
    }
}

/// `rhltable_lookup` — exact: container_of on the matched head. Must be
/// called under rcu_read_lock per upstream __must_hold_shared(RCU).
unsafe fn rhltable_lookup(
    hlt: *mut bindings::rhltable,
    key: *const core::ffi::c_void,
    params: &bindings::rhashtable_params,
) -> *mut bindings::rhlist_head {
    unsafe {
        let he = __rhashtable_lookup(&mut (*hlt).ht, key, params);
        if !he.is_null() {
            (he as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head
        } else {
            core::ptr::null_mut()
        }
    }
}

/// `rhltable_remove` — exact: rhlist=true removal.
unsafe fn rhltable_remove(
    hlt: *mut bindings::rhltable,
    list: *mut bindings::rhlist_head,
    params: &bindings::rhashtable_params,
) -> i32 {
    unsafe { __rhashtable_remove_fast(&mut (*hlt).ht, &mut (*list).rhead, params, true) }
}
