
// ---------------------------------------------------------------------------
// GC destruction, hash resize, netns init/fini, user policy
// ---------------------------------------------------------------------------

unsafe fn xfrm_state_gc_destroy(x: *mut bindings::xfrm_state) {
    if !(*x).mode_cbs.is_null() {
        if let Some(destroy) = (*(*x).mode_cbs).destroy_state {
            destroy(x);
        }
    }
    bindings::hrtimer_cancel(core::ptr::addr_of_mut!((*x).mtimer));
    bindings::timer_delete_sync(core::ptr::addr_of_mut!((*x).rtimer));
    bindings::kfree_sensitive((*x).aead as *const core::ffi::c_void);
    bindings::kfree_sensitive((*x).aalg as *const core::ffi::c_void);
    bindings::kfree_sensitive((*x).ealg as *const core::ffi::c_void);
    bindings::kfree((*x).calg as *const core::ffi::c_void);
    bindings::kfree((*x).encap as *const core::ffi::c_void);
    bindings::kfree((*x).coaddr as *const core::ffi::c_void);
    bindings::kfree((*x).replay_esn as *const core::ffi::c_void);
    bindings::kfree((*x).preplay_esn as *const core::ffi::c_void);
    xfrm_state_delete_tunnel(x);
    if !(*x).type_.is_null() {
        if let Some(destructor) = (*(*x).type_).destructor {
            destructor(x);
        }
        bindings::module_put((*(*x).type_).owner);
    }
    if !(*x).xfrag.page.is_null() {
        bindings::put_page((*x).xfrag.page);
    }
    xfrm_dev_state_free(x);
    xfrm_state_free(x);
}

unsafe fn xfrm_hash_transfer(
    list: *mut bindings::hlist_head,
    ndsttable: *mut bindings::hlist_head,
    nsrctable: *mut bindings::hlist_head,
    nspitable: *mut bindings::hlist_head,
    nseqtable: *mut bindings::hlist_head,
    nhashmask: u32,
) {
    let mut pos = (*list).first;
    while !pos.is_null() {
        let next = (*pos).next;
        let x = (pos as *mut u8).sub(core::mem::offset_of!(
            bindings::xfrm_state,
            __bindgen_anon_1.bydst
        )) as *mut bindings::xfrm_state;
        let offload = bindings::xfrm_dev_offload::type__raw(core::ptr::addr_of!((*x).xso));

        let mut h = __xfrm_dst_hash(
            core::ptr::addr_of!((*x).id.daddr),
            core::ptr::addr_of!((*x).props.saddr),
            (*x).props.reqid,
            (*x).props.family,
            nhashmask,
        );
        xfrm_hlist_add_head(
            core::ptr::addr_of_mut!((*x).__bindgen_anon_1.bydst),
            ndsttable.add(h as usize),
            offload,
        );

        h = __xfrm_src_hash(
            core::ptr::addr_of!((*x).id.daddr),
            core::ptr::addr_of!((*x).props.saddr),
            (*x).props.family,
            nhashmask,
        );
        xfrm_hlist_add_head(
            core::ptr::addr_of_mut!((*x).__bindgen_anon_2.bysrc),
            nsrctable.add(h as usize),
            offload,
        );

        if (*x).id.spi != 0 {
            h = __xfrm_spi_hash(
                core::ptr::addr_of!((*x).id.daddr),
                (*x).id.spi,
                (*x).id.proto,
                (*x).props.family,
                nhashmask,
            );
            xfrm_hlist_add_head(
                core::ptr::addr_of_mut!((*x).byspi),
                nspitable.add(h as usize),
                offload,
            );
        }

        if (*x).km.seq != 0 {
            h = __xfrm_seq_hash((*x).km.seq, nhashmask);
            xfrm_hlist_add_head(
                core::ptr::addr_of_mut!((*x).byseq),
                nseqtable.add(h as usize),
                offload,
            );
        }

        pos = next;
    }
}

unsafe extern "C" fn xfrm_hash_resize(work: *mut bindings::work_struct) {
    let net = (work as *mut u8).sub(core::mem::offset_of!(
        bindings::net,
        xfrm.state_hash_work
    )) as *mut bindings::net;

    let nsize = xfrm_hash_new_size((*net).xfrm.state_hmask);
    let ndst = bindings::xfrm_hash_alloc(nsize as core::ffi::c_uint);
    if ndst.is_null() {
        return;
    }
    let nsrc = bindings::xfrm_hash_alloc(nsize as core::ffi::c_uint);
    if nsrc.is_null() {
        bindings::xfrm_hash_free(ndst, nsize as core::ffi::c_uint);
        return;
    }
    let nspi = bindings::xfrm_hash_alloc(nsize as core::ffi::c_uint);
    if nspi.is_null() {
        bindings::xfrm_hash_free(ndst, nsize as core::ffi::c_uint);
        bindings::xfrm_hash_free(nsrc, nsize as core::ffi::c_uint);
        return;
    }
    let nseq = bindings::xfrm_hash_alloc(nsize as core::ffi::c_uint);
    if nseq.is_null() {
        bindings::xfrm_hash_free(ndst, nsize as core::ffi::c_uint);
        bindings::xfrm_hash_free(nsrc, nsize as core::ffi::c_uint);
        bindings::xfrm_hash_free(nspi, nsize as core::ffi::c_uint);
        return;
    }

    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    bindings::write_seqcount_begin(
        core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_hash_generation)
            as *mut bindings::seqcount_t,
    );

    let nhashmask = (nsize / core::mem::size_of::<bindings::hlist_head>()) as u32 - 1;
    let odst = (*net).xfrm.state_bydst;
    let mut i = (*net).xfrm.state_hmask as i32;
    while i >= 0 {
        xfrm_hash_transfer(odst.add(i as usize), ndst, nsrc, nspi, nseq, nhashmask);
        i -= 1;
    }

    let osrc = (*net).xfrm.state_bysrc;
    let ospi = (*net).xfrm.state_byspi;
    let oseq = (*net).xfrm.state_byseq;
    let ohashmask = (*net).xfrm.state_hmask;

    core::ptr::write_volatile(core::ptr::addr_of_mut!((*net).xfrm.state_bydst), ndst);
    core::ptr::write_volatile(core::ptr::addr_of_mut!((*net).xfrm.state_bysrc), nsrc);
    core::ptr::write_volatile(core::ptr::addr_of_mut!((*net).xfrm.state_byspi), nspi);
    core::ptr::write_volatile(core::ptr::addr_of_mut!((*net).xfrm.state_byseq), nseq);
    (*net).xfrm.state_hmask = nhashmask;

    bindings::write_seqcount_end(
        core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_hash_generation)
            as *mut bindings::seqcount_t,
    );
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));

    let osize = (ohashmask + 1) * core::mem::size_of::<bindings::hlist_head>() as u32;
    bindings::synchronize_rcu();
    bindings::xfrm_hash_free(odst, osize);
    bindings::xfrm_hash_free(osrc, osize);
    bindings::xfrm_hash_free(ospi, osize);
    bindings::xfrm_hash_free(oseq, osize);
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_init(net: *mut bindings::net) -> core::ffi::c_int {
    if bindings::net_eq(net, core::ptr::addr_of!(bindings::init_net)) != 0 {
        XFRM_STATE_CACHE = bindings::xfrm_state_cache_create();
    }

    (*net).xfrm.state_all.next = core::ptr::addr_of_mut!((*net).xfrm.state_all);
    (*net).xfrm.state_all.prev = core::ptr::addr_of_mut!((*net).xfrm.state_all);

    let sz = core::mem::size_of::<bindings::hlist_head>() * 8;

    let ndst = bindings::xfrm_hash_alloc(sz as core::ffi::c_uint);
    if ndst.is_null() {
        return -(bindings::ENOMEM as core::ffi::c_int);
    }
    (*net).xfrm.state_bydst = ndst;

    let nsrc = bindings::xfrm_hash_alloc(sz as core::ffi::c_uint);
    if nsrc.is_null() {
        bindings::xfrm_hash_free(ndst, sz as core::ffi::c_uint);
        return -(bindings::ENOMEM as core::ffi::c_int);
    }
    (*net).xfrm.state_bysrc = nsrc;

    let nspi = bindings::xfrm_hash_alloc(sz as core::ffi::c_uint);
    if nspi.is_null() {
        bindings::xfrm_hash_free(nsrc, sz as core::ffi::c_uint);
        bindings::xfrm_hash_free(ndst, sz as core::ffi::c_uint);
        return -(bindings::ENOMEM as core::ffi::c_int);
    }
    (*net).xfrm.state_byspi = nspi;

    let nseq = bindings::xfrm_hash_alloc(sz as core::ffi::c_uint);
    if nseq.is_null() {
        bindings::xfrm_hash_free(nspi, sz as core::ffi::c_uint);
        bindings::xfrm_hash_free(nsrc, sz as core::ffi::c_uint);
        bindings::xfrm_hash_free(ndst, sz as core::ffi::c_uint);
        return -(bindings::ENOMEM as core::ffi::c_int);
    }
    (*net).xfrm.state_byseq = nseq;

    (*net).xfrm.state_cache_input = bindings::alloc_percpu(
        core::mem::size_of::<bindings::hlist_head>(),
        core::mem::align_of::<bindings::hlist_head>(),
    ) as *mut bindings::hlist_head;
    if (*net).xfrm.state_cache_input.is_null() {
        bindings::xfrm_hash_free(nseq, sz as core::ffi::c_uint);
        bindings::xfrm_hash_free(nspi, sz as core::ffi::c_uint);
        bindings::xfrm_hash_free(nsrc, sz as core::ffi::c_uint);
        bindings::xfrm_hash_free(ndst, sz as core::ffi::c_uint);
        return -(bindings::ENOMEM as core::ffi::c_int);
    }

    (*net).xfrm.state_hmask = 7;
    (*net).xfrm.state_num = 0;
    bindings::init_work(
        core::ptr::addr_of_mut!((*net).xfrm.state_hash_work),
        Some(xfrm_hash_resize),
    );
    bindings::spin_lock_init(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    bindings::seqcount_spinlock_init(
        core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_hash_generation),
        core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock),
    );

    0
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_fini(net: *mut bindings::net) {
    bindings::flush_work(core::ptr::addr_of_mut!((*net).xfrm.state_hash_work));
    xfrm_state_flush(net, 0, false);
    bindings::flush_work(core::ptr::addr_of_mut!(xfrm_state_gc_work));

    bindings::WARN_ON((*net).xfrm.state_all.next != core::ptr::addr_of_mut!((*net).xfrm.state_all));

    let mut i: u32 = 0;
    while i <= (*net).xfrm.state_hmask {
        bindings::WARN_ON((*((*net).xfrm.state_byseq).add(i as usize)).first.is_null() == false);
        bindings::WARN_ON((*((*net).xfrm.state_byspi).add(i as usize)).first.is_null() == false);
        bindings::WARN_ON((*((*net).xfrm.state_bysrc).add(i as usize)).first.is_null() == false);
        bindings::WARN_ON((*((*net).xfrm.state_bydst).add(i as usize)).first.is_null() == false);
        i += 1;
    }

    let sz = ((*net).xfrm.state_hmask + 1) * core::mem::size_of::<bindings::hlist_head>() as u32;
    bindings::xfrm_hash_free((*net).xfrm.state_byseq, sz);
    bindings::xfrm_hash_free((*net).xfrm.state_byspi, sz);
    bindings::xfrm_hash_free((*net).xfrm.state_bysrc, sz);
    bindings::xfrm_hash_free((*net).xfrm.state_bydst, sz);
    bindings::free_percpu((*net).xfrm.state_cache_input as *mut core::ffi::c_void);
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_user_policy(
    sk: *mut bindings::sock,
    optname: core::ffi::c_int,
    optval: bindings::sockptr_t,
    optlen: core::ffi::c_int,
) -> core::ffi::c_int {
    if bindings::sockptr_is_null(optval) != 0 && optlen == 0 {
        bindings::xfrm_sk_policy_insert(sk, bindings::XFRM_POLICY_IN, core::ptr::null_mut());
        bindings::xfrm_sk_policy_insert(sk, bindings::XFRM_POLICY_OUT, core::ptr::null_mut());
        bindings::sk_dst_reset(sk);
        return 0;
    }

    if optlen <= 0 || optlen as usize > bindings::PAGE_SIZE {
        return -(bindings::EMSGSIZE as core::ffi::c_int);
    }

    let mut data = bindings::memdup_sockptr(optval, optlen) as *mut u8;
    if (data as isize) < 0 {
        return -(data as isize) as core::ffi::c_int;
    }

    let mut err: core::ffi::c_int = -(bindings::EINVAL as core::ffi::c_int);
    bindings::rcu_read_lock();
    let head = core::ptr::addr_of_mut!(xfrm_km_list);
    let mut pos = (*head).next;
    let mut pol: *mut bindings::xfrm_policy = core::ptr::null_mut();
    while pos != head {
        let km = (pos as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_mgr, list))
            as *mut bindings::xfrm_mgr;
        if let Some(compile) = (*km).compile_policy {
            pol = compile(sk, optname, data, optlen, &mut err);
        }
        if err >= 0 {
            break;
        }
        pos = (*pos).next;
    }
    bindings::rcu_read_unlock();

    if err >= 0 {
        bindings::xfrm_sk_policy_insert(sk, err, pol);
        bindings::xfrm_pol_put(pol);
        bindings::sk_dst_reset(sk);
        err = 0;
    }

    bindings::kfree(data as *const core::ffi::c_void);
    err
}
