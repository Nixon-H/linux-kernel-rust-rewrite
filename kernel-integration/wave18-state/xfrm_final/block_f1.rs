
// ---------------------------------------------------------------------------
// Timer handlers and state allocation
// ---------------------------------------------------------------------------

const XFRM_INF_U64: u64 = u64::MAX;
const TIME64_MAX_I64: i64 = i64::MAX;

unsafe extern "C" fn xfrm_timer_handler(me: *mut bindings::hrtimer) -> bindings::hrtimer_restart {
    let x = (me as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_state, mtimer))
        as *mut bindings::xfrm_state;
    let mut ret = bindings::hrtimer_restart_HRTIMER_NORESTART;
    let now = bindings::ktime_get_real_seconds();
    let mut next: i64 = TIME64_MAX_I64;
    let mut warn: core::ffi::c_int = 0;

    bindings::spin_lock(core::ptr::addr_of_mut!((*x).lock));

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

    'out: {
        if (*x).km.state == bindings::XFRM_STATE_DEAD as u8 {
            break 'out;
        }
        if (*x).km.state == bindings::XFRM_STATE_EXPIRED as u8 {
            xfrm_timer_expire(x);
            break 'out;
        }
        if (*x).lft.hard_add_expires_seconds != 0 {
            let mut tmo = (*x).lft.hard_add_expires_seconds as i64
                + (*x).curlft.add_time as i64
                - now as i64;
            if tmo <= 0 {
                if ((*x).xflags & bindings::XFRM_SOFT_EXPIRE) != 0 {
                    (*x).curlft.add_time = (now - (*x).saved_tmo - 1) as u64;
                    tmo = (*x).lft.hard_add_expires_seconds as i64 - (*x).saved_tmo;
                } else {
                    xfrm_timer_expire(x);
                    break 'out;
                }
            }
            if tmo < next {
                next = tmo;
            }
        }
        if (*x).lft.hard_use_expires_seconds != 0 {
            let use_time = core::ptr::read_volatile(core::ptr::addr_of!((*x).curlft.use_time));
            let tmo = (*x).lft.hard_use_expires_seconds as i64
                + (if use_time != 0 { use_time as i64 } else { now as i64 })
                - now as i64;
            if tmo <= 0 {
                xfrm_timer_expire(x);
                break 'out;
            }
            if tmo < next {
                next = tmo;
            }
        }
        if (*x).km.dying != 0 {
            // goto resched
        } else {
            if (*x).lft.soft_add_expires_seconds != 0 {
                let tmo = (*x).lft.soft_add_expires_seconds as i64
                    + (*x).curlft.add_time as i64
                    - now as i64;
                if tmo <= 0 {
                    warn = 1;
                    (*x).xflags &= !bindings::XFRM_SOFT_EXPIRE;
                } else if tmo < next {
                    next = tmo;
                    (*x).xflags |= bindings::XFRM_SOFT_EXPIRE;
                    (*x).saved_tmo = tmo;
                }
            }
            if (*x).lft.soft_use_expires_seconds != 0 {
                let use_time = core::ptr::read_volatile(core::ptr::addr_of!((*x).curlft.use_time));
                let tmo = (*x).lft.soft_use_expires_seconds as i64
                    + (if use_time != 0 { use_time as i64 } else { now as i64 })
                    - now as i64;
                if tmo <= 0 {
                    warn = 1;
                } else if tmo < next {
                    next = tmo;
                }
            }

            (*x).km.dying = warn as u8;
            if warn != 0 {
                km_state_expired(x, 0, 0);
            }
        }

        if next != TIME64_MAX_I64 {
            bindings::hrtimer_forward_now(
                core::ptr::addr_of_mut!((*x).mtimer),
                bindings::ktime_set(next, 0),
            );
            ret = bindings::hrtimer_restart_HRTIMER_RESTART;
        }
    }

    bindings::spin_unlock(core::ptr::addr_of_mut!((*x).lock));
    ret
}

unsafe fn xfrm_timer_expire(x: *mut bindings::xfrm_state) {
    if (*x).km.state == bindings::XFRM_STATE_ACQ as u8 && (*x).id.spi == 0 {
        (*x).km.state = bindings::XFRM_STATE_EXPIRED as u8;
    }
    let err = __xfrm_state_delete(x);
    if err == 0 {
        km_state_expired(x, 1, 0);
    }
    bindings::xfrm_audit_state_delete(x, if err != 0 { 0 } else { 1 }, true);
}

unsafe extern "C" fn xfrm_replay_timer_handler(t: *mut bindings::timer_list) {
    let x = (t as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_state, rtimer))
        as *mut bindings::xfrm_state;

    bindings::spin_lock(core::ptr::addr_of_mut!((*x).lock));

    if (*x).km.state == bindings::XFRM_STATE_VALID as u8 {
        if bindings::xfrm_aevent_is_on((*x).xs_net.net) != 0 {
            bindings::xfrm_replay_notify(x, bindings::XFRM_AE_CE);
        } else {
            (*x).xflags |= bindings::XFRM_TIME_DEFER;
        }
    }

    bindings::spin_unlock(core::ptr::addr_of_mut!((*x).lock));
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_alloc(net: *mut bindings::net) -> *mut bindings::xfrm_state {
    let x = bindings::kmem_cache_alloc(XFRM_STATE_CACHE, bindings::GFP_ATOMIC) as *mut bindings::xfrm_state;

    if !x.is_null() {
        core::ptr::write_bytes(x, 0, 1);

        bindings::write_pnet(core::ptr::addr_of_mut!((*x).xs_net), net);
        bindings::refcount_set(core::ptr::addr_of_mut!((*x).refcnt), 1);
        bindings::atomic_set(core::ptr::addr_of_mut!((*x).tunnel_users), 0);

        (*x).km.all.next = core::ptr::addr_of_mut!((*x).km.all);
        (*x).km.all.prev = core::ptr::addr_of_mut!((*x).km.all);

        (*x).state_cache.next = core::ptr::null_mut();
        (*x).state_cache.pprev = core::ptr::null_mut();
        (*x).__bindgen_anon_1.bydst.next = core::ptr::null_mut();
        (*x).__bindgen_anon_1.bydst.pprev = core::ptr::null_mut();
        (*x).__bindgen_anon_2.bysrc.next = core::ptr::null_mut();
        (*x).__bindgen_anon_2.bysrc.pprev = core::ptr::null_mut();
        (*x).byspi.next = core::ptr::null_mut();
        (*x).byspi.pprev = core::ptr::null_mut();
        (*x).byseq.next = core::ptr::null_mut();
        (*x).byseq.pprev = core::ptr::null_mut();
        (*x).state_cache_input.next = core::ptr::null_mut();
        (*x).state_cache_input.pprev = core::ptr::null_mut();

        bindings::hrtimer_setup(
            core::ptr::addr_of_mut!((*x).mtimer),
            Some(xfrm_timer_handler),
            bindings::CLOCK_BOOTTIME as bindings::clockid_t,
            bindings::hrtimer_mode_HRTIMER_MODE_ABS_SOFT,
        );
        bindings::timer_setup(
            core::ptr::addr_of_mut!((*x).rtimer),
            Some(xfrm_replay_timer_handler),
            0,
        );

        (*x).curlft.add_time = bindings::ktime_get_real_seconds() as u64;
        (*x).lft.soft_byte_limit = XFRM_INF_U64;
        (*x).lft.soft_packet_limit = XFRM_INF_U64;
        (*x).lft.hard_byte_limit = XFRM_INF_U64;
        (*x).lft.hard_packet_limit = XFRM_INF_U64;
        (*x).replay_maxage = 0;
        (*x).replay_maxdiff = 0;
        (*x).pcpu_num = u32::MAX;
        bindings::spin_lock_init(core::ptr::addr_of_mut!((*x).lock));
        (*x).mode_data = core::ptr::null_mut();
    }

    x
}
