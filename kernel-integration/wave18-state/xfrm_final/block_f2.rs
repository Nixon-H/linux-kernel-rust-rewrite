
// ---------------------------------------------------------------------------
// State location, ACQ creation, add/update, GC and hash resize, init/fini
// ---------------------------------------------------------------------------

unsafe fn __xfrm_state_locate(
    x: *mut bindings::xfrm_state,
    use_spi: core::ffi::c_int,
    family: u16,
) -> *mut bindings::xfrm_state {
    let net = (*x).xs_net.net;
    let mark = (*x).mark.v & (*x).mark.m;
    let mut bydst = core::ptr::null_mut();
    let mut bysrc = core::ptr::null_mut();
    let mut byspi = core::ptr::null_mut();
    let mut hmask: u32 = 0;

    xfrm_hash_ptrs_get(net, &mut bydst, &mut bysrc, &mut byspi, &mut hmask);

    if use_spi != 0 {
        __xfrm_state_lookup(
            byspi,
            hmask,
            mark,
            0,
            false,
            core::ptr::addr_of!((*x).id.daddr),
            (*x).id.spi,
            (*x).id.proto,
            family,
        )
    } else {
        __xfrm_state_lookup_byaddr(
            bysrc,
            hmask,
            mark,
            core::ptr::addr_of!((*x).id.daddr),
            core::ptr::addr_of!((*x).props.saddr),
            (*x).id.proto,
            family,
        )
    }
}

unsafe fn __find_acq_core(
    net: *mut bindings::net,
    m: *const bindings::xfrm_mark,
    family: u16,
    mode: u8,
    reqid: u32,
    if_id: u32,
    pcpu_num: u32,
    proto: u8,
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    create: core::ffi::c_int,
) -> *mut bindings::xfrm_state {
    let mut h = xfrm_dst_hash(net, daddr, saddr, reqid, family);
    let mark = (*m).v & (*m).m;

    let head = (*net).xfrm.state_bydst.add(h as usize);
    let mut pos = (*head).first;
    while !pos.is_null() {
        let x = (pos as *mut u8).sub(core::mem::offset_of!(
            bindings::xfrm_state,
            __bindgen_anon_1.bydst
        )) as *mut bindings::xfrm_state;

        if (*x).props.reqid == reqid
            && (*x).props.mode == mode
            && (*x).props.family == family
            && (*x).km.state == bindings::XFRM_STATE_ACQ as u8
            && (*x).id.spi == 0
            && (*x).id.proto == proto
            && (mark & (*x).mark.m) == (*x).mark.v
            && (*x).pcpu_num == pcpu_num
            && xfrm_addr_equal_bytes(core::ptr::addr_of!((*x).id.daddr), daddr, family)
            && xfrm_addr_equal_bytes(core::ptr::addr_of!((*x).props.saddr), saddr, family)
        {
            xfrm_state_hold(x);
            return x;
        }
        pos = (*pos).next;
    }

    if create == 0 {
        return core::ptr::null_mut();
    }

    let x = xfrm_state_alloc(net);
    if !x.is_null() {
        match family {
            2 => {
                (*x).sel.daddr.a4 = (*daddr).a4;
                (*x).sel.saddr.a4 = (*saddr).a4;
                (*x).sel.prefixlen_d = 32;
                (*x).sel.prefixlen_s = 32;
                (*x).props.saddr.a4 = (*saddr).a4;
                (*x).id.daddr.a4 = (*daddr).a4;
            }
            10 => {
                (*x).sel.daddr.a6 = (*daddr).a6;
                (*x).sel.saddr.a6 = (*saddr).a6;
                (*x).sel.prefixlen_d = 128;
                (*x).sel.prefixlen_s = 128;
                (*x).props.saddr.a6 = (*saddr).a6;
                (*x).id.daddr.a6 = (*daddr).a6;
            }
            _ => {}
        }

        (*x).pcpu_num = pcpu_num;
        (*x).km.state = bindings::XFRM_STATE_ACQ as u8;
        (*x).id.proto = proto;
        (*x).props.family = family;
        (*x).props.mode = mode;
        (*x).props.reqid = reqid;
        (*x).if_id = if_id;
        (*x).mark.v = (*m).v;
        (*x).mark.m = (*m).m;
        (*x).lft.hard_add_expires_seconds = (*net).xfrm.sysctl_acq_expires as u64;
        xfrm_state_hold(x);
        bindings::hrtimer_start(
            core::ptr::addr_of_mut!((*x).mtimer),
            bindings::ktime_set((*net).xfrm.sysctl_acq_expires as isize, 0),
            bindings::hrtimer_mode_HRTIMER_MODE_REL_SOFT,
        );
        bindings::list_add(
            core::ptr::addr_of_mut!((*x).km.all),
            core::ptr::addr_of_mut!((*net).xfrm.state_all),
        );
        let offload = bindings::xfrm_dev_offload::type__raw(core::ptr::addr_of!((*x).xso));
        xfrm_hlist_add_head(
            core::ptr::addr_of_mut!((*x).__bindgen_anon_1.bydst),
            (*net).xfrm.state_bydst.add(h as usize),
            offload,
        );
        h = xfrm_src_hash(net, daddr, saddr, family);
        xfrm_hlist_add_head(
            core::ptr::addr_of_mut!((*x).__bindgen_anon_2.bysrc),
            (*net).xfrm.state_bysrc.add(h as usize),
            offload,
        );

        (*net).xfrm.state_num += 1;
        xfrm_hash_grow_check(
            net,
            (!(*x).__bindgen_anon_1.bydst.next.is_null()) as core::ffi::c_int,
        );
    }

    x
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_find_acq(
    net: *mut bindings::net,
    mark: *const bindings::xfrm_mark,
    mode: u8,
    reqid: u32,
    if_id: u32,
    pcpu_num: u32,
    proto: u8,
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    create: core::ffi::c_int,
    family: u16,
) -> *mut bindings::xfrm_state {
    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    let x = __find_acq_core(
        net, mark, family, mode, reqid, if_id, pcpu_num, proto, daddr, saddr, create,
    );
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    x
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_add(x: *mut bindings::xfrm_state) -> core::ffi::c_int {
    let net = (*x).xs_net.net;
    let family = (*x).props.family;
    let mark = (*x).mark.v & (*x).mark.m;
    let use_spi = xfrm_id_proto_match((*x).id.proto, IPSEC_PROTO_ANY);
    let mut err: core::ffi::c_int;
    let mut to_put: *mut bindings::xfrm_state = core::ptr::null_mut();

    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));

    let mut x1 = __xfrm_state_locate(x, use_spi as core::ffi::c_int, family);
    if !x1.is_null() {
        to_put = x1;
        x1 = core::ptr::null_mut();
        err = -(bindings::EEXIST as core::ffi::c_int);
    } else {
        if use_spi && (*x).km.seq != 0 {
            x1 = __xfrm_find_acq_byseq(net, mark, (*x).km.seq, (*x).pcpu_num);
            if !x1.is_null()
                && ((*x1).id.proto != (*x).id.proto
                    || !xfrm_addr_equal_bytes(
                        core::ptr::addr_of!((*x1).id.daddr),
                        core::ptr::addr_of!((*x).id.daddr),
                        family,
                    ))
            {
                to_put = x1;
                x1 = core::ptr::null_mut();
            }
        }

        if use_spi && x1.is_null() {
            x1 = __find_acq_core(
                net,
                core::ptr::addr_of!((*x).mark),
                family,
                (*x).props.mode,
                (*x).props.reqid,
                (*x).if_id,
                (*x).pcpu_num,
                (*x).id.proto,
                core::ptr::addr_of!((*x).id.daddr),
                core::ptr::addr_of!((*x).props.saddr),
                0,
            );
        }

        __xfrm_state_bump_genids(x);
        __xfrm_state_insert(x);
        err = 0;
    }

    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));

    if !x1.is_null() {
        xfrm_state_delete(x1);
        xfrm_state_put(x1);
    }
    if !to_put.is_null() {
        xfrm_state_put(to_put);
    }

    err
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_update(x: *mut bindings::xfrm_state) -> core::ffi::c_int {
    let net = (*x).xs_net.net;
    let use_spi = xfrm_id_proto_match((*x).id.proto, IPSEC_PROTO_ANY);
    let mut to_put: *mut bindings::xfrm_state = core::ptr::null_mut();

    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    let mut x1 = __xfrm_state_locate(x, use_spi as core::ffi::c_int, (*x).props.family);
    let mut err: core::ffi::c_int = -(bindings::ESRCH as core::ffi::c_int);

    if x1.is_null() {
        bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
        return err;
    }
    if xfrm_state_kern(x1) != 0 {
        to_put = x1;
        err = -(bindings::EEXIST as core::ffi::c_int);
    } else if (*x1).km.state == bindings::XFRM_STATE_ACQ as u8 {
        if (*x).dir != 0 && (*x1).dir != (*x).dir {
            to_put = x1;
        } else {
            __xfrm_state_insert(x);
            x1 = core::ptr::null_mut();
            err = 0;
        }
    } else if (*x1).dir != (*x).dir {
        to_put = x1;
    } else {
        err = 0;
    }
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));

    if !to_put.is_null() {
        xfrm_state_put(to_put);
    }
    if err != 0 {
        return err;
    }
    if x1.is_null() {
        return 0;
    }

    err = -(bindings::EINVAL as core::ffi::c_int);
    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*x1).lock));
    if (*x1).km.state == bindings::XFRM_STATE_VALID as u8 {
        let mut ok = true;
        if !(*x).encap.is_null() && !(*x1).encap.is_null()
            && (*(*x).encap).encap_type == (*(*x1).encap).encap_type
        {
            core::ptr::copy_nonoverlapping((*x).encap, (*x1).encap, 1);
        } else if !(*x).encap.is_null() || !(*x1).encap.is_null() {
            ok = false;
        }

        if ok {
            if !(*x).coaddr.is_null() && !(*x1).coaddr.is_null() {
                core::ptr::copy_nonoverlapping((*x).coaddr, (*x1).coaddr, 1);
            }
            if !use_spi
                && core::slice::from_raw_parts(
                    core::ptr::addr_of!((*x1).sel) as *const u8,
                    core::mem::size_of::<bindings::xfrm_selector>(),
                ) != core::slice::from_raw_parts(
                    core::ptr::addr_of!((*x).sel) as *const u8,
                    core::mem::size_of::<bindings::xfrm_selector>(),
                )
            {
                core::ptr::copy_nonoverlapping(
                    core::ptr::addr_of!((*x).sel),
                    core::ptr::addr_of_mut!((*x1).sel),
                    1,
                );
            }
            core::ptr::copy_nonoverlapping(
                core::ptr::addr_of!((*x).lft),
                core::ptr::addr_of_mut!((*x1).lft),
                1,
            );
            (*x1).km.dying = 0;

            bindings::hrtimer_start(
                core::ptr::addr_of_mut!((*x1).mtimer),
                bindings::ktime_set(1, 0),
                bindings::hrtimer_mode_HRTIMER_MODE_REL_SOFT,
            );
            if core::ptr::read_volatile(core::ptr::addr_of!((*x1).curlft.use_time)) != 0 {
                xfrm_state_check_expire(x1);
            }

            if (*x).props.smark.m != 0 || (*x).props.smark.v != 0 || (*x).if_id != 0 {
                bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
                if (*x).props.smark.m != 0 || (*x).props.smark.v != 0 {
                    (*x1).props.smark = (*x).props.smark;
                }
                if (*x).if_id != 0 {
                    (*x1).if_id = (*x).if_id;
                }
                __xfrm_state_bump_genids(x1);
                bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
            }

            err = 0;
            (*x).km.state = bindings::XFRM_STATE_DEAD as u8;
            xfrm_dev_state_delete(x);
            xfrm_state_put(x);
        }
    }
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*x1).lock));

    xfrm_state_put(x1);
    err
}
