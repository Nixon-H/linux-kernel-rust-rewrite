
// ---------------------------------------------------------------------------
// MTU and input-path lookup (hash snapshot + per-cpu cache)
// ---------------------------------------------------------------------------

unsafe fn xfrm_state_mark_matches(
    x: *mut bindings::xfrm_state,
    mark: u32,
    mask: u32,
    exact: bool,
) -> bool {
    if exact {
        (*x).mark.v == mark && (*x).mark.m == mask
    } else {
        (mark & (*x).mark.m) == (*x).mark.v
    }
}

unsafe fn __xfrm_state_lookup(
    byspi: *mut bindings::hlist_head,
    hmask: u32,
    mark: u32,
    mask: u32,
    exact: bool,
    daddr: *const bindings::xfrm_address_t,
    spi: u32,
    proto: u8,
    family: u16,
) -> *mut bindings::xfrm_state {
    let h = __xfrm_spi_hash(daddr, spi, proto, family, hmask);
    let head = byspi.add(h as usize);
    let mut pos = (*head).first;
    while !pos.is_null() {
        let x = (pos as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_state, byspi))
            as *mut bindings::xfrm_state;
        if (*x).props.family == family
            && (*x).id.spi == spi
            && (*x).id.proto == proto
            && xfrm_addr_equal_bytes(core::ptr::addr_of!((*x).id.daddr), daddr, family)
            && xfrm_state_mark_matches(x, mark, mask, exact)
            && xfrm_state_hold_rcu(x)
        {
            return x;
        }
        pos = (*pos).next;
    }
    core::ptr::null_mut()
}

unsafe fn __xfrm_state_lookup_byaddr(
    bysrc: *mut bindings::hlist_head,
    hmask: u32,
    mark: u32,
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    proto: u8,
    family: u16,
) -> *mut bindings::xfrm_state {
    let h = __xfrm_src_hash(daddr, saddr, family, hmask);
    let head = bysrc.add(h as usize);
    let mut pos = (*head).first;
    while !pos.is_null() {
        let x = (pos as *mut u8)
            .sub(core::mem::offset_of!(bindings::xfrm_state, __bindgen_anon_2.bysrc))
            as *mut bindings::xfrm_state;
        if (*x).props.family == family
            && (*x).id.proto == proto
            && xfrm_addr_equal_bytes(core::ptr::addr_of!((*x).id.daddr), daddr, family)
            && xfrm_addr_equal_bytes(core::ptr::addr_of!((*x).props.saddr), saddr, family)
            && (mark & (*x).mark.m) == (*x).mark.v
            && xfrm_state_hold_rcu(x)
        {
            return x;
        }
        pos = (*pos).next;
    }
    core::ptr::null_mut()
}

unsafe fn xfrm_hash_ptrs_get(
    net: *mut bindings::net,
    bydst: &mut *mut bindings::hlist_head,
    bysrc: &mut *mut bindings::hlist_head,
    byspi: &mut *mut bindings::hlist_head,
    hmask: &mut u32,
) {
    loop {
        let seq = bindings::read_seqcount_begin(
            core::ptr::addr_of!((*net).xfrm.xfrm_state_hash_generation)
                as *const bindings::seqcount_t,
        );
        *bydst = (*net).xfrm.state_bydst;
        *bysrc = (*net).xfrm.state_bysrc;
        *byspi = (*net).xfrm.state_byspi;
        *hmask = (*net).xfrm.state_hmask;
        if bindings::read_seqcount_retry(
            core::ptr::addr_of!((*net).xfrm.xfrm_state_hash_generation)
                as *const bindings::seqcount_t,
            seq,
        ) == 0
        {
            break;
        }
    }
}

unsafe fn hlist_del_rcu(node: *mut bindings::hlist_node) {
    let next = (*node).next;
    let pprev = (*node).pprev;
    if !pprev.is_null() {
        core::ptr::write_volatile(pprev, next);
        if !next.is_null() {
            (*next).pprev = pprev;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_input_state_lookup(
    net: *mut bindings::net,
    mark: u32,
    daddr: *const bindings::xfrm_address_t,
    spi: u32,
    proto: u8,
    family: u16,
) -> *mut bindings::xfrm_state {
    let state_cache_input = bindings::raw_cpu_ptr_hlist((*net).xfrm.state_cache_input);

    let mut pos = (*state_cache_input).first;
    while !pos.is_null() {
        let x = (pos as *mut u8).sub(core::mem::offset_of!(
            bindings::xfrm_state,
            state_cache_input
        )) as *mut bindings::xfrm_state;

        if (*x).props.family == family
            && (*x).id.spi == spi
            && (*x).id.proto == proto
            && xfrm_addr_equal_bytes(core::ptr::addr_of!((*x).id.daddr), daddr, family)
            && (mark & (*x).mark.m) == (*x).mark.v
            && xfrm_state_hold_rcu(x)
        {
            return x;
        }
        pos = (*pos).next;
    }

    let mut bydst = core::ptr::null_mut();
    let mut bysrc = core::ptr::null_mut();
    let mut byspi = core::ptr::null_mut();
    let mut hmask: u32 = 0;
    xfrm_hash_ptrs_get(net, &mut bydst, &mut bysrc, &mut byspi, &mut hmask);

    let x = __xfrm_state_lookup(byspi, hmask, mark, 0, false, daddr, spi, proto, family);
    if !x.is_null() {
        bindings::spin_lock(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
        if (*x).km.state == bindings::XFRM_STATE_VALID as u8 {
            let node = core::ptr::addr_of_mut!((*x).state_cache_input);
            if (*node).pprev.is_null() {
                xfrm_hlist_add_head(node, state_cache_input, 1);
            } else {
                hlist_del_rcu(node);
                xfrm_hlist_add_head(node, state_cache_input, 1);
            }
        }
        bindings::spin_unlock(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    }

    x
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_mtu(x: *mut bindings::xfrm_state, mtu: core::ffi::c_int) -> u32 {
    let type_ = core::ptr::read_volatile(core::ptr::addr_of!((*x).type_));
    let mut net_adj: u32 = 0;

    if (*x).km.state != bindings::XFRM_STATE_VALID as u8
        || type_.is_null()
        || (*type_).proto as core::ffi::c_int != 50
    {
        if mtu <= (*x).props.header_len {
            return 1;
        }
        return (mtu - (*x).props.header_len) as u32;
    }

    let aead = (*x).data as *mut bindings::crypto_aead;
    let blksize = (bindings::crypto_aead_blocksize(aead) + 3) & !3u32;

    match (*x).props.mode as usize {
        0 | 4 => {
            if (*x).props.family == 2 {
                net_adj = core::mem::size_of::<bindings::iphdr>() as u32;
            } else if (*x).props.family == 10 {
                net_adj = core::mem::size_of::<bindings::ipv6hdr>() as u32;
            }
        }
        1 => {}
        _ => {
            if !(*x).mode_cbs.is_null() && (*((*x).mode_cbs)).get_inner_mtu.is_some() {
                return ((*((*x).mode_cbs)).get_inner_mtu.unwrap())(x, mtu);
            }
            bindings::WARN_ON_ONCE(true);
        }
    }

    let overhead = (*x).props.header_len as u32 + bindings::crypto_aead_authsize(aead) + net_adj;
    if mtu as u32 <= overhead {
        return 1;
    }

    let payload_mtu = ((mtu as u32) - overhead) & !(blksize - 1);
    if payload_mtu <= 2 {
        return 1;
    }

    payload_mtu + net_adj - 2
}
