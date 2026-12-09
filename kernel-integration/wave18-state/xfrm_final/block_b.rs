
// ---------------------------------------------------------------------------
// Flush, walk and expiry paths
// ---------------------------------------------------------------------------

static mut XFRM_STATE_GC_MUTEX: bindings::mutex = unsafe { core::mem::zeroed() };
static mut XFRM_STATE_DEV_GC_LIST: bindings::hlist_head =
    bindings::hlist_head { first: core::ptr::null_mut() };
static mut XFRM_STATE_DEV_GC_LOCK: bindings::spinlock_t = unsafe { core::mem::zeroed() };

unsafe fn addr_match(
    token1: *const core::ffi::c_void,
    token2: *const core::ffi::c_void,
    prefixlen: u32,
) -> bool {
    let a1 = token1 as *const u32;
    let a2 = token2 as *const u32;
    let pdw = prefixlen >> 5;
    let pbi = prefixlen & 0x1f;

    let mut i: u32 = 0;
    while i < pdw {
        if core::ptr::read_unaligned(a1.add(i as usize))
            != core::ptr::read_unaligned(a2.add(i as usize))
        {
            return false;
        }
        i += 1;
    }

    if pbi != 0 {
        let mask = u32::to_be(0xffff_ffffu32 << (32 - pbi));
        let d = core::ptr::read_unaligned(a1.add(pdw as usize))
            ^ core::ptr::read_unaligned(a2.add(pdw as usize));
        if (d & mask) != 0 {
            return false;
        }
    }

    true
}

unsafe fn __xfrm_state_filter_match(
    x: *mut bindings::xfrm_state,
    filter: *mut bindings::xfrm_address_filter,
) -> bool {
    if !filter.is_null() {
        let family = (*filter).family;
        if (family == 2 || family == 10) && (*x).props.family != family {
            return false;
        }
        return addr_match(
            core::ptr::addr_of!((*x).props.saddr) as *const core::ffi::c_void,
            core::ptr::addr_of!((*filter).saddr) as *const core::ffi::c_void,
            (*filter).splen as u32,
        ) && addr_match(
            core::ptr::addr_of!((*x).id.daddr) as *const core::ffi::c_void,
            core::ptr::addr_of!((*filter).daddr) as *const core::ffi::c_void,
            (*filter).dplen as u32,
        );
    }
    true
}

unsafe fn xfrm_state_flush_secctx_check(
    net: *mut bindings::net,
    proto: u8,
    task_valid: bool,
) -> core::ffi::c_int {
    let mut i: u32 = 0;
    while i <= (*net).xfrm.state_hmask {
        let head = (*net).xfrm.state_bydst.add(i as usize);
        let mut pos = (*head).first;
        while !pos.is_null() {
            let x = (pos as *mut u8).sub(core::mem::offset_of!(
                bindings::xfrm_state,
                __bindgen_anon_1.bydst
            )) as *mut bindings::xfrm_state;
            if xfrm_id_proto_match((*x).id.proto, proto) {
                let err = bindings::security_xfrm_state_delete(x);
                if err != 0 {
                    bindings::xfrm_audit_state_delete(x, 0, task_valid);
                    return err;
                }
            }
            pos = (*pos).next;
        }
        i += 1;
    }
    0
}

unsafe fn xfrm_dev_state_flush_secctx_check(
    net: *mut bindings::net,
    dev: *mut bindings::net_device,
    task_valid: bool,
) -> core::ffi::c_int {
    let mut i: u32 = 0;
    while i <= (*net).xfrm.state_hmask {
        let head = (*net).xfrm.state_bydst.add(i as usize);
        let mut pos = (*head).first;
        while !pos.is_null() {
            let x = (pos as *mut u8).sub(core::mem::offset_of!(
                bindings::xfrm_state,
                __bindgen_anon_1.bydst
            )) as *mut bindings::xfrm_state;
            if (*x).xso.dev == dev {
                let err = bindings::security_xfrm_state_delete(x);
                if err != 0 {
                    bindings::xfrm_audit_state_delete(x, 0, task_valid);
                    return err;
                }
            }
            pos = (*pos).next;
        }
        i += 1;
    }
    0
}

unsafe fn xfrm_flush_bucket(
    net: *mut bindings::net,
    i: u32,
    proto: u8,
    dev: *mut bindings::net_device,
    by_dev: bool,
    task_valid: bool,
    cnt: &mut core::ffi::c_int,
) -> core::ffi::c_int {
    let mut err: core::ffi::c_int = -(bindings::ESRCH as core::ffi::c_int);
    let head = (*net).xfrm.state_bydst.add(i as usize);

    loop {
        let mut found: *mut bindings::xfrm_state = core::ptr::null_mut();
        let mut pos = (*head).first;
        while !pos.is_null() {
            let x = (pos as *mut u8).sub(core::mem::offset_of!(
                bindings::xfrm_state,
                __bindgen_anon_1.bydst
            )) as *mut bindings::xfrm_state;
            let match_ = if by_dev {
                xfrm_state_kern(x) == 0 && (*x).xso.dev == dev
            } else {
                xfrm_state_kern(x) == 0 && xfrm_id_proto_match((*x).id.proto, proto)
            };
            if match_ {
                found = x;
                break;
            }
            pos = (*pos).next;
        }

        if found.is_null() {
            break;
        }

        xfrm_state_hold(found);
        bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));

        err = xfrm_state_delete(found);
        if by_dev {
            xfrm_dev_state_free(found);
        }
        bindings::xfrm_audit_state_delete(found, if err != 0 { 0 } else { 1 }, task_valid);
        xfrm_state_put(found);
        if err == 0 {
            *cnt += 1;
        }

        bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    }

    err
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_flush(
    net: *mut bindings::net,
    proto: u8,
    task_valid: bool,
) -> core::ffi::c_int {
    let mut err: core::ffi::c_int = 0;
    let mut cnt: core::ffi::c_int = 0;

    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    err = xfrm_state_flush_secctx_check(net, proto, task_valid);
    if err == 0 {
        let mut i: u32 = 0;
        while i <= (*net).xfrm.state_hmask {
            err = xfrm_flush_bucket(
                net,
                i,
                proto,
                core::ptr::null_mut(),
                false,
                task_valid,
                &mut cnt,
            );
            i += 1;
        }
    }
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    if cnt != 0 {
        err = 0;
    }
    err
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_dev_state_flush(
    net: *mut bindings::net,
    dev: *mut bindings::net_device,
    task_valid: bool,
) -> core::ffi::c_int {
    let mut err: core::ffi::c_int = 0;
    let mut cnt: core::ffi::c_int = 0;

    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    err = xfrm_dev_state_flush_secctx_check(net, dev, task_valid);
    if err == 0 {
        let mut i: u32 = 0;
        while i <= (*net).xfrm.state_hmask {
            err = xfrm_flush_bucket(net, i, 0, dev, true, task_valid, &mut cnt);
            i += 1;
        }
    }
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));

    bindings::mutex_lock(core::ptr::addr_of_mut!(XFRM_STATE_GC_MUTEX));
    bindings::spin_lock_bh(core::ptr::addr_of_mut!(XFRM_STATE_DEV_GC_LOCK));
    loop {
        let mut found = core::ptr::null_mut();
        let mut pos = XFRM_STATE_DEV_GC_LIST.first;
        while !pos.is_null() {
            let x = (pos as *mut u8).sub(core::mem::offset_of!(
                bindings::xfrm_state,
                __bindgen_anon_2.dev_gclist
            )) as *mut bindings::xfrm_state;
            if (*x).xso.dev == dev {
                found = x;
                break;
            }
            pos = (*pos).next;
        }
        if found.is_null() {
            break;
        }
        bindings::spin_unlock_bh(core::ptr::addr_of_mut!(XFRM_STATE_DEV_GC_LOCK));
        xfrm_dev_state_free(found);
        bindings::spin_lock_bh(core::ptr::addr_of_mut!(XFRM_STATE_DEV_GC_LOCK));
    }
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!(XFRM_STATE_DEV_GC_LOCK));
    bindings::mutex_unlock(core::ptr::addr_of_mut!(XFRM_STATE_GC_MUTEX));

    xfrm_flush_gc();

    err
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_check_expire(x: *mut bindings::xfrm_state) -> core::ffi::c_int {
    if bindings::xfrm_dev_offload::type__raw(core::ptr::addr_of!((*x).xso))
        == bindings::XFRM_DEV_OFFLOAD_PACKET as u8
    {
        #[cfg(CONFIG_XFRM_OFFLOAD)]
        {
            let xdo = core::ptr::addr_of!((*x).xso);
            let dev = core::ptr::read_volatile(core::ptr::addr_of!((*xdo).dev));
            if !dev.is_null() && !(*dev).xfrmdev_ops.is_null() {
                if let Some(update) = (*(*dev).xfrmdev_ops).xdo_dev_state_update_stats {
                    update(x);
                }
            }
        }
    }

    if core::ptr::read_volatile(core::ptr::addr_of!((*x).curlft.use_time)) == 0 {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*x).curlft.use_time),
            bindings::ktime_get_real_seconds(),
        );
    }

    if (*x).curlft.bytes >= (*x).lft.hard_byte_limit
        || (*x).curlft.packets >= (*x).lft.hard_packet_limit
    {
        (*x).km.state = bindings::XFRM_STATE_EXPIRED as u8;
        bindings::hrtimer_start(
            core::ptr::addr_of_mut!((*x).mtimer),
            0,
            bindings::hrtimer_mode_HRTIMER_MODE_REL_SOFT,
        );
        return -(bindings::EINVAL as core::ffi::c_int);
    }

    if (*x).km.dying == 0
        && ((*x).curlft.bytes >= (*x).lft.soft_byte_limit
            || (*x).curlft.packets >= (*x).lft.soft_packet_limit)
    {
        (*x).km.dying = 1;
        km_state_expired(x, 0, 0);
    }

    0
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_walk(
    net: *mut bindings::net,
    walk: *mut bindings::xfrm_state_walk,
    func: Option<unsafe extern "C" fn(*mut bindings::xfrm_state, core::ffi::c_int, *mut core::ffi::c_void) -> core::ffi::c_int>,
    data: *mut core::ffi::c_void,
) -> core::ffi::c_int {
    let mut err: core::ffi::c_int = 0;
    let net_all = core::ptr::addr_of_mut!((*net).xfrm.state_all);
    let walk_all = core::ptr::addr_of_mut!((*walk).all);

    if (*walk).seq != 0 && (*walk_all).next == walk_all {
        return 0;
    }

    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));

    let mut pos = if (*walk_all).next == walk_all {
        (*net_all).next
    } else {
        (*walk_all).next
    };

    while pos != net_all {
        let x = (pos as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_state, km))
            as *mut bindings::xfrm_state;
        let w = core::ptr::addr_of_mut!((*x).km);

        if (*w).state != bindings::XFRM_STATE_DEAD as u8
            && xfrm_id_proto_match((*x).id.proto, (*walk).proto)
            && __xfrm_state_filter_match(x, (*walk).filter)
        {
            if let Some(f) = func {
                err = f(x, (*walk).seq as core::ffi::c_int, data);
                if err != 0 {
                    bindings::list_move_tail(walk_all, core::ptr::addr_of_mut!((*x).km.all));
                    bindings::spin_unlock_bh(core::ptr::addr_of_mut!(
                        (*net).xfrm.xfrm_state_lock
                    ));
                    return err;
                }
            }
            (*walk).seq += 1;
        }

        pos = (*pos).next;
    }

    if (*walk).seq == 0 {
        err = -(bindings::ENOENT as core::ffi::c_int);
    } else {
        let next = (*walk_all).next;
        let prev = (*walk_all).prev;
        (*prev).next = next;
        (*next).prev = prev;
        (*walk_all).next = walk_all;
        (*walk_all).prev = walk_all;
    }

    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    err
}
