
// ---------------------------------------------------------------------------
// xfrm_state_find and its file-local helpers
// ---------------------------------------------------------------------------

static mut SADDR_WILDCARD: bindings::xfrm_address_t = unsafe { core::mem::zeroed() };

unsafe fn xfrm_ipv6_addr_any(a: *const bindings::xfrm_address_t) -> bool {
    let p = a as *const u8;
    let mut i = 0;
    while i < 16 {
        if *p.add(i) != 0 {
            return false;
        }
        i += 1;
    }
    true
}

unsafe fn __xfrm4_init_tempsel(sel: *mut bindings::xfrm_selector, fl: *const bindings::flowi) {
    let fl4 = &(*fl).u.ip4;
    (*sel).daddr.a4 = fl4.daddr;
    (*sel).saddr.a4 = fl4.saddr;
    (*sel).dport = bindings::xfrm_flowi_dport(fl, core::ptr::addr_of!(fl4.uli));
    (*sel).dport_mask = 0xffffu16.to_be();
    (*sel).sport = bindings::xfrm_flowi_sport(fl, core::ptr::addr_of!(fl4.uli));
    (*sel).sport_mask = 0xffffu16.to_be();
    (*sel).family = 2;
    (*sel).prefixlen_d = 32;
    (*sel).prefixlen_s = 32;
    (*sel).proto = fl4.__fl_common.flowic_proto;
    (*sel).ifindex = fl4.__fl_common.flowic_oif;
}

unsafe fn __xfrm6_init_tempsel(sel: *mut bindings::xfrm_selector, fl: *const bindings::flowi) {
    let fl6 = &(*fl).u.ip6;
    core::ptr::copy_nonoverlapping(
        core::ptr::addr_of!(fl6.daddr) as *const u8,
        core::ptr::addr_of_mut!((*sel).daddr) as *mut u8,
        16,
    );
    core::ptr::copy_nonoverlapping(
        core::ptr::addr_of!(fl6.saddr) as *const u8,
        core::ptr::addr_of_mut!((*sel).saddr) as *mut u8,
        16,
    );
    (*sel).dport = bindings::xfrm_flowi_dport(fl, core::ptr::addr_of!(fl6.uli));
    (*sel).dport_mask = 0xffffu16.to_be();
    (*sel).sport = bindings::xfrm_flowi_sport(fl, core::ptr::addr_of!(fl6.uli));
    (*sel).sport_mask = 0xffffu16.to_be();
    (*sel).family = 10;
    (*sel).prefixlen_d = 128;
    (*sel).prefixlen_s = 128;
    (*sel).proto = fl6.__fl_common.flowic_proto;
    (*sel).ifindex = fl6.__fl_common.flowic_oif;
}

unsafe fn xfrm_init_tempstate(
    x: *mut bindings::xfrm_state,
    fl: *const bindings::flowi,
    tmpl: *const bindings::xfrm_tmpl,
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    family: u16,
) {
    match family {
        2 => __xfrm4_init_tempsel(core::ptr::addr_of_mut!((*x).sel), fl),
        10 => __xfrm6_init_tempsel(core::ptr::addr_of_mut!((*x).sel), fl),
        _ => {}
    }

    (*x).id = (*tmpl).id;

    match (*tmpl).encap_family {
        2 => {
            if (*x).id.daddr.a4 == 0 {
                (*x).id.daddr.a4 = (*daddr).a4;
            }
            (*x).props.saddr = (*tmpl).saddr;
            if (*x).props.saddr.a4 == 0 {
                (*x).props.saddr.a4 = (*saddr).a4;
            }
        }
        10 => {
            if xfrm_ipv6_addr_any(core::ptr::addr_of!((*x).id.daddr)) {
                core::ptr::copy_nonoverlapping(
                    daddr as *const u8,
                    core::ptr::addr_of_mut!((*x).id.daddr) as *mut u8,
                    16,
                );
            }
            (*x).props.saddr = (*tmpl).saddr;
            if xfrm_ipv6_addr_any(core::ptr::addr_of!((*x).props.saddr)) {
                core::ptr::copy_nonoverlapping(
                    saddr as *const u8,
                    core::ptr::addr_of_mut!((*x).props.saddr) as *mut u8,
                    16,
                );
            }
        }
        _ => {}
    }

    (*x).props.mode = (*tmpl).mode;
    (*x).props.reqid = (*tmpl).reqid;
    (*x).props.family = (*tmpl).encap_family;
}

unsafe fn __xfrm_state_lookup_all(
    byspi: *mut bindings::hlist_head,
    hmask: u32,
    mark: u32,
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
            && (mark & (*x).mark.m) == (*x).mark.v
            && xfrm_state_hold_rcu(x)
        {
            return x;
        }
        pos = (*pos).next;
    }
    core::ptr::null_mut()
}

unsafe fn km_is_alive(c: *const bindings::km_event) -> bool {
    let mut alive = false;
    bindings::rcu_read_lock();
    let head = core::ptr::addr_of_mut!(xfrm_km_list);
    let mut pos = (*head).next;
    while pos != head {
        let km = (pos as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_mgr, list))
            as *mut bindings::xfrm_mgr;
        if let Some(is_alive) = (*km).is_alive {
            if is_alive(c) {
                alive = true;
                break;
            }
        }
        pos = (*pos).next;
    }
    bindings::rcu_read_unlock();
    alive
}

unsafe fn xfrm_state_look_at(
    pol: *mut bindings::xfrm_policy,
    x: *mut bindings::xfrm_state,
    fl: *const bindings::flowi,
    family: u16,
    best: *mut *mut bindings::xfrm_state,
    acq_in_progress: *mut core::ffi::c_int,
    error: *mut core::ffi::c_int,
    pcpu_id: u32,
) {
    if (*x).km.state == bindings::XFRM_STATE_VALID as u8 {
        if ((*x).sel.family != 0
            && ((*x).sel.family != family
                || !bindings::xfrm_selector_match(
                    core::ptr::addr_of!((*x).sel),
                    fl,
                    family,
                )))
        {
            return;
        }

        if (*x).pcpu_num != u32::MAX && (*x).pcpu_num != pcpu_id {
            return;
        }

        if (*best).is_null()
            || ((**best).pcpu_num == u32::MAX && (*x).pcpu_num == pcpu_id)
            || (**best).km.dying as core::ffi::c_int > (*x).km.dying as core::ffi::c_int
            || ((**best).km.dying == (*x).km.dying
                && (**best).curlft.add_time < (*x).curlft.add_time)
        {
            *best = x;
        }
    } else if (*x).km.state == bindings::XFRM_STATE_ACQ as u8 {
        if (*best).is_null() || (*x).pcpu_num == pcpu_id {
            *acq_in_progress = 1;
        }
    } else if (*x).km.state == bindings::XFRM_STATE_ERROR as u8
        || (*x).km.state == bindings::XFRM_STATE_EXPIRED as u8
    {
        if ((*x).sel.family == 0
            || ((*x).sel.family == family
                && bindings::xfrm_selector_match(
                    core::ptr::addr_of!((*x).sel),
                    fl,
                    family,
                )))
        {
            *error = -(bindings::ESRCH as core::ffi::c_int);
        }
    }
}
