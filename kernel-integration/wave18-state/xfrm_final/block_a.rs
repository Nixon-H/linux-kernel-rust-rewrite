
// ---------------------------------------------------------------------------
// Registry teardown, state insertion and walk primitives (1:1 with xfrm_state.c)
// ---------------------------------------------------------------------------

static mut XFRM_STATE_HASHMAX: u32 = 1 * 1024 * 1024;
static mut XFRM_STATE_CACHE: *mut bindings::kmem_cache = core::ptr::null_mut();

unsafe fn xfrm_hlist_add_head(
    node: *mut bindings::hlist_node,
    head: *mut bindings::hlist_head,
    offload: u8,
) {
    let first = (*head).first;
    (*node).next = first;
    if !first.is_null() {
        if offload != 0 {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*first).pprev),
                core::ptr::addr_of_mut!((*node).next),
            );
        } else {
            (*first).pprev = core::ptr::addr_of_mut!((*node).next);
        }
    }
    if offload != 0 {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).first), node);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*node).pprev),
            core::ptr::addr_of_mut!((*head).first),
        );
    } else {
        (*head).first = node;
        (*node).pprev = core::ptr::addr_of_mut!((*head).first);
    }
}

unsafe fn xfrm_hash_grow_check(net: *mut bindings::net, have_hash_collision: core::ffi::c_int) {
    if have_hash_collision != 0
        && ((*net).xfrm.state_hmask + 1) < XFRM_STATE_HASHMAX
        && (*net).xfrm.state_num > (*net).xfrm.state_hmask
    {
        bindings::schedule_work(core::ptr::addr_of_mut!((*net).xfrm.state_hash_work));
    }
}

unsafe fn __xfrm_state_insert(x: *mut bindings::xfrm_state) {
    let net = (*x).xs_net.net;

    bindings::list_add(
        core::ptr::addr_of_mut!((*x).km.all),
        core::ptr::addr_of_mut!((*net).xfrm.state_all),
    );

    (*x).mark.v &= (*x).mark.m;

    let mut h = xfrm_dst_hash(
        net,
        core::ptr::addr_of!((*x).id.daddr),
        core::ptr::addr_of!((*x).props.saddr),
        (*x).props.reqid,
        (*x).props.family,
    );
    let offload = bindings::xfrm_dev_offload::type__raw(core::ptr::addr_of!((*x).xso));
    xfrm_hlist_add_head(
        core::ptr::addr_of_mut!((*x).__bindgen_anon_1.bydst),
        (*net).xfrm.state_bydst.add(h as usize),
        offload,
    );

    h = xfrm_src_hash(
        net,
        core::ptr::addr_of!((*x).id.daddr),
        core::ptr::addr_of!((*x).props.saddr),
        (*x).props.family,
    );
    xfrm_hlist_add_head(
        core::ptr::addr_of_mut!((*x).__bindgen_anon_2.bysrc),
        (*net).xfrm.state_bysrc.add(h as usize),
        offload,
    );

    if (*x).id.spi != 0 {
        h = xfrm_spi_hash(
            net,
            core::ptr::addr_of!((*x).id.daddr),
            (*x).id.spi,
            (*x).id.proto,
            (*x).props.family,
        );
        xfrm_hlist_add_head(
            core::ptr::addr_of_mut!((*x).byspi),
            (*net).xfrm.state_byspi.add(h as usize),
            offload,
        );
    }

    if (*x).km.seq != 0 {
        h = xfrm_seq_hash(net, (*x).km.seq);
        xfrm_hlist_add_head(
            core::ptr::addr_of_mut!((*x).byseq),
            (*net).xfrm.state_byseq.add(h as usize),
            offload,
        );
    }

    bindings::hrtimer_start(
        core::ptr::addr_of_mut!((*x).mtimer),
        bindings::ktime_set(1, 0),
        bindings::hrtimer_mode_HRTIMER_MODE_REL_SOFT,
    );
    if (*x).replay_maxage != 0 {
        bindings::mod_timer(
            core::ptr::addr_of_mut!((*x).rtimer),
            bindings::jiffies + (*x).replay_maxage as core::ffi::c_ulong,
        );
    }

    (*net).xfrm.state_num += 1;

    xfrm_hash_grow_check(
        net,
        (!(*x).__bindgen_anon_1.bydst.next.is_null()) as core::ffi::c_int,
    );
    xfrm_nat_keepalive_state_updated(x);
}

unsafe fn __xfrm_state_bump_genids(xnew: *mut bindings::xfrm_state) {
    let net = (*xnew).xs_net.net;
    let family = (*xnew).props.family;
    let reqid = (*xnew).props.reqid;
    let if_id = (*xnew).if_id;
    let cpu_id = (*xnew).pcpu_num;
    let mark = (*xnew).mark.v & (*xnew).mark.m;

    let h = xfrm_dst_hash(
        net,
        core::ptr::addr_of!((*xnew).id.daddr),
        core::ptr::addr_of!((*xnew).props.saddr),
        reqid,
        family,
    );

    let head = (*net).xfrm.state_bydst.add(h as usize);
    let mut pos = (*head).first;
    while !pos.is_null() {
        let x = (pos as *mut u8).sub(core::mem::offset_of!(
            bindings::xfrm_state,
            __bindgen_anon_1.bydst
        )) as *mut bindings::xfrm_state;

        if (*x).props.family == family
            && (*x).props.reqid == reqid
            && (*x).if_id == if_id
            && (*x).pcpu_num == cpu_id
            && (mark & (*x).mark.m) == (*x).mark.v
            && xfrm_addr_equal_bytes(
                core::ptr::addr_of!((*x).id.daddr),
                core::ptr::addr_of!((*xnew).id.daddr),
                family,
            )
            && xfrm_addr_equal_bytes(
                core::ptr::addr_of!((*x).props.saddr),
                core::ptr::addr_of!((*xnew).props.saddr),
                family,
            )
        {
            (*x).genid = (*x).genid.wrapping_add(1);
        }
        pos = (*pos).next;
    }
}

unsafe fn __xfrm_find_acq_byseq(
    net: *mut bindings::net,
    mark: u32,
    seq: u32,
    pcpu_num: u32,
) -> *mut bindings::xfrm_state {
    let h = xfrm_seq_hash(net, seq);
    let head = (*net).xfrm.state_byseq.add(h as usize);
    let mut pos = (*head).first;
    while !pos.is_null() {
        let x = (pos as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_state, byseq))
            as *mut bindings::xfrm_state;
        if (*x).km.seq == seq
            && (mark & (*x).mark.m) == (*x).mark.v
            && (*x).pcpu_num == pcpu_num
            && (*x).km.state == bindings::XFRM_STATE_ACQ as u8
        {
            xfrm_state_hold(x);
            return x;
        }
        pos = (*pos).next;
    }
    core::ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_insert(x: *mut bindings::xfrm_state) {
    let net = (*x).xs_net.net;
    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    __xfrm_state_bump_genids(x);
    __xfrm_state_insert(x);
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_find_acq_byseq(
    net: *mut bindings::net,
    mark: u32,
    seq: u32,
    pcpu_num: u32,
) -> *mut bindings::xfrm_state {
    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    let x = __xfrm_find_acq_byseq(net, mark, seq, pcpu_num);
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    x
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_sad_getinfo(
    net: *mut bindings::net,
    si: *mut bindings::xfrmk_sadinfo,
) {
    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    (*si).sadcnt = (*net).xfrm.state_num;
    (*si).sadhcnt = (*net).xfrm.state_hmask + 1;
    (*si).sadhmcnt = XFRM_STATE_HASHMAX;
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_free(x: *mut bindings::xfrm_state) {
    bindings::kmem_cache_free(XFRM_STATE_CACHE, x as *mut core::ffi::c_void);
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_lookup_byspi(
    net: *mut bindings::net,
    spi: u32,
    family: u16,
) -> *mut bindings::xfrm_state {
    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    let head = core::ptr::addr_of_mut!((*net).xfrm.state_all);
    let mut pos = (*head).next;
    while pos != head {
        let x = (pos as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_state, km))
            as *mut bindings::xfrm_state;
        if (*x).props.family == family && (*x).id.spi == spi {
            xfrm_state_hold(x);
            bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
            return x;
        }
        pos = (*pos).next;
    }
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    core::ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_walk_init(
    walk: *mut bindings::xfrm_state_walk,
    proto: u8,
    filter: *mut bindings::xfrm_address_filter,
) {
    (*walk).all.next = core::ptr::addr_of_mut!((*walk).all);
    (*walk).all.prev = core::ptr::addr_of_mut!((*walk).all);
    (*walk).proto = proto;
    (*walk).state = bindings::XFRM_STATE_DEAD as u8;
    (*walk).seq = 0;
    (*walk).filter = filter;
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_walk_done(
    walk: *mut bindings::xfrm_state_walk,
    net: *mut bindings::net,
) {
    bindings::kfree((*walk).filter as *const core::ffi::c_void);
    let head = core::ptr::addr_of_mut!((*walk).all);
    if (*head).next == head {
        return;
    }
    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    let next = (*head).next;
    let prev = (*head).prev;
    (*prev).next = next;
    (*next).prev = prev;
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_update_stats(net: *mut bindings::net) {
    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    let mut i: u32 = 0;
    while i <= (*net).xfrm.state_hmask {
        let head = (*net).xfrm.state_bydst.add(i as usize);
        let mut pos = (*head).first;
        while !pos.is_null() {
            let x = (pos as *mut u8).sub(core::mem::offset_of!(
                bindings::xfrm_state,
                __bindgen_anon_1.bydst
            )) as *mut bindings::xfrm_state;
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
            #[cfg(not(CONFIG_XFRM_OFFLOAD))]
            {
                let _ = &x;
            }
            pos = (*pos).next;
        }
        i += 1;
    }
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_unregister_km(km: *mut bindings::xfrm_mgr) {
    bindings::spin_lock_bh(core::ptr::addr_of_mut!(xfrm_km_lock));
    let node = core::ptr::addr_of_mut!((*km).list);
    let next = (*node).next;
    let prev = (*node).prev;
    (*prev).next = next;
    (*next).prev = prev;
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!(xfrm_km_lock));
    bindings::synchronize_rcu();
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_unregister_mode_cbs(mode: u8) {
    if mode as usize >= XFRM_MODE_MAX_USIZE {
        return;
    }
    bindings::spin_lock_bh(core::ptr::addr_of_mut!(XFRM_MODE_CBS_MAP_LOCK_FILE));
    core::ptr::write_volatile(
        core::ptr::addr_of_mut!(XFRM_MODE_CBS_MAP[mode as usize]),
        core::ptr::null(),
    );
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!(XFRM_MODE_CBS_MAP_LOCK_FILE));
    bindings::synchronize_rcu();
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_unregister_type(
    type_: *const bindings::xfrm_type,
    family: u16,
) {
    let afinfo = xfrm_state_get_afinfo(family);
    if afinfo.is_null() {
        return;
    }
    match (*type_).proto as core::ffi::c_int {
        108 => {
            bindings::WARN_ON(!(*afinfo).type_comp.is_null());
            (*afinfo).type_comp = core::ptr::null_mut();
        }
        51 => {
            bindings::WARN_ON(!(*afinfo).type_ah.is_null());
            (*afinfo).type_ah = core::ptr::null_mut();
        }
        50 => {
            bindings::WARN_ON(!(*afinfo).type_esp.is_null());
            (*afinfo).type_esp = core::ptr::null_mut();
        }
        4 => {
            bindings::WARN_ON(!(*afinfo).type_ipip.is_null());
            (*afinfo).type_ipip = core::ptr::null_mut();
        }
        60 => {
            bindings::WARN_ON(!(*afinfo).type_dstopts.is_null());
            (*afinfo).type_dstopts = core::ptr::null_mut();
        }
        43 => {
            bindings::WARN_ON(!(*afinfo).type_routing.is_null());
            (*afinfo).type_routing = core::ptr::null_mut();
        }
        41 => {
            bindings::WARN_ON(!(*afinfo).type_ipip6.is_null());
            (*afinfo).type_ipip6 = core::ptr::null_mut();
        }
        _ => bindings::WARN_ON(true),
    }
    bindings::rcu_read_unlock();
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_unregister_type_offload(
    type_: *const bindings::xfrm_type_offload,
    family: u16,
) {
    let afinfo = xfrm_state_get_afinfo(family);
    if afinfo.is_null() {
        return;
    }
    match (*type_).proto as core::ffi::c_int {
        50 => {
            bindings::WARN_ON(!(*afinfo).type_offload_esp.is_null());
            (*afinfo).type_offload_esp = core::ptr::null_mut();
        }
        _ => bindings::WARN_ON(true),
    }
    bindings::rcu_read_unlock();
}
