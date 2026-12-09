
// ---------------------------------------------------------------------------
// Public lookup entry points (1:1 with xfrm_state.c)
// ---------------------------------------------------------------------------

unsafe fn __xfrm_state_lookup_exact(
    byspi: *mut bindings::hlist_head,
    hmask: u32,
    mark: *const bindings::xfrm_mark,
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
            && (*x).mark.v == (*mark).v
            && (*x).mark.m == (*mark).m
            && xfrm_state_hold_rcu(x)
        {
            return x;
        }
        pos = (*pos).next;
    }
    core::ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_lookup(
    net: *mut bindings::net,
    mark: u32,
    daddr: *const bindings::xfrm_address_t,
    spi: u32,
    proto: u8,
    family: u16,
) -> *mut bindings::xfrm_state {
    let mut bydst = core::ptr::null_mut();
    let mut bysrc = core::ptr::null_mut();
    let mut byspi = core::ptr::null_mut();
    let mut hmask: u32 = 0;

    bindings::rcu_read_lock();
    xfrm_hash_ptrs_get(net, &mut bydst, &mut bysrc, &mut byspi, &mut hmask);
    let x = __xfrm_state_lookup(byspi, hmask, mark, 0, false, daddr, spi, proto, family);
    bindings::rcu_read_unlock();
    x
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_lookup_byaddr(
    net: *mut bindings::net,
    mark: u32,
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    proto: u8,
    family: u16,
) -> *mut bindings::xfrm_state {
    let mut bydst = core::ptr::null_mut();
    let mut bysrc = core::ptr::null_mut();
    let mut byspi = core::ptr::null_mut();
    let mut hmask: u32 = 0;

    bindings::rcu_read_lock();
    xfrm_hash_ptrs_get(net, &mut bydst, &mut bysrc, &mut byspi, &mut hmask);
    let x = __xfrm_state_lookup_byaddr(bysrc, hmask, mark, daddr, saddr, proto, family);
    bindings::rcu_read_unlock();
    x
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_lookup_exact(
    net: *mut bindings::net,
    mark: *const bindings::xfrm_mark,
    daddr: *const bindings::xfrm_address_t,
    spi: u32,
    proto: u8,
    family: u16,
) -> *mut bindings::xfrm_state {
    let mut bydst = core::ptr::null_mut();
    let mut bysrc = core::ptr::null_mut();
    let mut byspi = core::ptr::null_mut();
    let mut hmask: u32 = 0;

    bindings::rcu_read_lock();
    xfrm_hash_ptrs_get(net, &mut bydst, &mut bysrc, &mut byspi, &mut hmask);
    let x = __xfrm_state_lookup_exact(byspi, hmask, mark, daddr, spi, proto, family);
    bindings::rcu_read_unlock();
    x
}

unsafe fn xfrm_addr_any(addr: *const bindings::xfrm_address_t, family: u16) -> bool {
    let len = if family == 2 { 4 } else { 16 };
    let p = addr as *const u8;
    let mut i = 0;
    while i < len {
        if *p.add(i) != 0 {
            return false;
        }
        i += 1;
    }
    true
}

unsafe fn xfrm_state_addr_check(
    x: *mut bindings::xfrm_state,
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    family: u16,
) -> bool {
    if !xfrm_addr_equal_bytes(core::ptr::addr_of!((*x).id.daddr), daddr, family) {
        return false;
    }
    if xfrm_addr_any(saddr, family) {
        return true;
    }
    xfrm_addr_equal_bytes(core::ptr::addr_of!((*x).props.saddr), saddr, family)
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_stateonly_find(
    net: *mut bindings::net,
    mark: u32,
    if_id: u32,
    daddr: *mut bindings::xfrm_address_t,
    saddr: *mut bindings::xfrm_address_t,
    family: u16,
    mode: u8,
    proto: u8,
    reqid: u32,
) -> *mut bindings::xfrm_state {
    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));

    let h = xfrm_dst_hash(net, daddr, saddr, reqid, family);
    let head = (*net).xfrm.state_bydst.add(h as usize);
    let mut rx: *mut bindings::xfrm_state = core::ptr::null_mut();
    let mut pos = (*head).first;
    while !pos.is_null() {
        let x = (pos as *mut u8).sub(core::mem::offset_of!(
            bindings::xfrm_state,
            __bindgen_anon_1.bydst
        )) as *mut bindings::xfrm_state;

        if (*x).props.family == family
            && (*x).props.reqid == reqid
            && (mark & (*x).mark.m) == (*x).mark.v
            && (*x).if_id == if_id
            && ((*x).props.flags as u32 & bindings::XFRM_STATE_WILDRECV as u32) == 0
            && xfrm_state_addr_check(x, daddr, saddr, family)
            && mode == (*x).props.mode
            && proto == (*x).id.proto
            && (*x).km.state == bindings::XFRM_STATE_VALID as u8
        {
            rx = x;
            break;
        }
        pos = (*pos).next;
    }

    if !rx.is_null() {
        xfrm_state_hold(rx);
    }
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    rx
}
