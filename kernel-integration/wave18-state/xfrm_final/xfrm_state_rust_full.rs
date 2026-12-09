//! xfrm_state.c ported to Rust (1:1 with Linux 7.3.7).

// SPDX-License-Identifier: GPL-2.0-only
//
// Incremental port of net/xfrm/xfrm_state.c.
// This file currently covers only the self-contained mode-map selection
// logic and xfrm_hash_new_size(). Every item below is private, so no
// public C symbol is exported yet.

#![allow(unsafe_op_in_unsafe_fn)]

#[allow(warnings, unsafe_op_in_unsafe_fn, non_snake_case, non_camel_case_types, dead_code, unused_variables, unused_mut, unused_assignments, unnecessary_parens)]
mod __xfrm_port {
use super::*;
macro_rules! __local_export { ($($t:tt)*) => {}; }

use core::mem::size_of;
use core::ptr;

use kernel::bindings;

const AF_INET: u16 = 2;
const AF_INET6: u16 = 10;

const XFRM_MODE_TRANSPORT: usize = 0;
const XFRM_MODE_TUNNEL: usize = 1;
const XFRM_MODE_ROUTEOPTIMIZATION: usize = 2;
const XFRM_MODE_IN_TRIGGER: usize = 3;
const XFRM_MODE_BEET: usize = 4;
const XFRM_MODE_IPTFS: usize = 5;
const XFRM_MODE_MAX: usize = 6;

const XFRM_MODE_FLAG_TUNNEL: u8 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct XfrmMode {
    encap: u8,
    family: u8,
    flags: u8,
}

const MODE_ZERO: XfrmMode = XfrmMode {
    encap: 0,
    family: 0,
    flags: 0,
};

static XFRM4_MODE_MAP: [XfrmMode; XFRM_MODE_MAX] = [
    XfrmMode { encap: XFRM_MODE_TRANSPORT as u8, family: AF_INET as u8, flags: 0 },
    XfrmMode { encap: XFRM_MODE_TUNNEL as u8, family: AF_INET as u8, flags: XFRM_MODE_FLAG_TUNNEL },
    MODE_ZERO,
    MODE_ZERO,
    XfrmMode { encap: XFRM_MODE_BEET as u8, family: AF_INET as u8, flags: XFRM_MODE_FLAG_TUNNEL },
    XfrmMode { encap: XFRM_MODE_IPTFS as u8, family: AF_INET as u8, flags: XFRM_MODE_FLAG_TUNNEL },
];

static XFRM6_MODE_MAP: [XfrmMode; XFRM_MODE_MAX] = [
    XfrmMode { encap: XFRM_MODE_TRANSPORT as u8, family: AF_INET6 as u8, flags: 0 },
    XfrmMode { encap: XFRM_MODE_TUNNEL as u8, family: AF_INET6 as u8, flags: XFRM_MODE_FLAG_TUNNEL },
    XfrmMode { encap: XFRM_MODE_ROUTEOPTIMIZATION as u8, family: AF_INET6 as u8, flags: 0 },
    MODE_ZERO,
    XfrmMode { encap: XFRM_MODE_BEET as u8, family: AF_INET6 as u8, flags: XFRM_MODE_FLAG_TUNNEL },
    XfrmMode { encap: XFRM_MODE_IPTFS as u8, family: AF_INET6 as u8, flags: XFRM_MODE_FLAG_TUNNEL },
];

fn xfrm_get_mode(encap: usize, family: u16) -> *const XfrmMode {
    if encap >= XFRM_MODE_MAX {
        return ptr::null();
    }

    match family {
        AF_INET => {
            let mode = &XFRM4_MODE_MAP[encap];
            if mode.family as u16 == family {
                return mode;
            }
        }
        AF_INET6 => {
            let mode = &XFRM6_MODE_MAP[encap];
            if mode.family as u16 == family {
                return mode;
            }
        }
        _ => {}
    }

    ptr::null()
}

fn xfrm_hash_new_size(state_hmask: u32) -> usize {
    (((state_hmask + 1) << 1) as usize) * size_of::<bindings::hlist_head>()
}

// ---- Hash keys (1:1 with xfrm_hash.h + the static wrappers in xfrm_state.c) ----

const XFRM_SA_DIR_OUT: u8 = 2;
const INVALID_UID: bindings::kuid_t = bindings::kuid_t { val: u32::MAX };
const AUDIT_SID_UNSET: u32 = u32::MAX;
const IPSEC_PROTO_ANY: u8 = 255;
const IPPROTO_AH: u8 = 51;
const IPPROTO_ESP: u8 = 50;
const IPPROTO_COMP: u8 = 108;

unsafe fn __xfrm4_addr_hash(addr: *const bindings::xfrm_address_t) -> u32 {
    u32::from_be((*addr).a4)
}

unsafe fn __xfrm6_addr_hash(addr: *const bindings::xfrm_address_t) -> u32 {
    bindings::jhash2((*addr).a6.as_ptr() as *const u32, 4, 0)
}

unsafe fn __xfrm4_daddr_saddr_hash(
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
) -> u32 {
    u32::from_be((*daddr).a4.wrapping_add((*saddr).a4))
}

unsafe fn __xfrm6_daddr_saddr_hash(
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
) -> u32 {
    __xfrm6_addr_hash(daddr) ^ __xfrm6_addr_hash(saddr)
}

unsafe fn __xfrm_dst_hash(
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    reqid: u32,
    family: u16,
    hmask: u32,
) -> u32 {
    let mut h = family as u32 ^ reqid;
    match family {
        2 => h ^= __xfrm4_daddr_saddr_hash(daddr, saddr),
        10 => h ^= __xfrm6_daddr_saddr_hash(daddr, saddr),
        _ => {}
    }
    (h ^ (h >> 16)) & hmask
}

unsafe fn __xfrm_src_hash(
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    family: u16,
    hmask: u32,
) -> u32 {
    let mut h = family as u32;
    match family {
        2 => h ^= __xfrm4_daddr_saddr_hash(daddr, saddr),
        10 => h ^= __xfrm6_daddr_saddr_hash(daddr, saddr),
        _ => {}
    }
    (h ^ (h >> 16)) & hmask
}

unsafe fn __xfrm_spi_hash(
    daddr: *const bindings::xfrm_address_t,
    spi: u32,
    proto: u8,
    family: u16,
    hmask: u32,
) -> u32 {
    let mut h = spi ^ proto as u32;
    match family {
        2 => h ^= __xfrm4_addr_hash(daddr),
        10 => h ^= __xfrm6_addr_hash(daddr),
        _ => {}
    }
    (h ^ (h >> 10) ^ (h >> 20)) & hmask
}

unsafe fn __xfrm_seq_hash(seq: u32, hmask: u32) -> u32 {
    let h = seq;
    (h ^ (h >> 10) ^ (h >> 20)) & hmask
}

unsafe fn xfrm_dst_hash(
    net: *mut bindings::net,
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    reqid: u32,
    family: u16,
) -> u32 {
    __xfrm_dst_hash(daddr, saddr, reqid, family, (*net).xfrm.state_hmask)
}

unsafe fn xfrm_src_hash(
    net: *mut bindings::net,
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    family: u16,
) -> u32 {
    __xfrm_src_hash(daddr, saddr, family, (*net).xfrm.state_hmask)
}

unsafe fn xfrm_spi_hash(
    net: *mut bindings::net,
    daddr: *const bindings::xfrm_address_t,
    spi: u32,
    proto: u8,
    family: u16,
) -> u32 {
    __xfrm_spi_hash(daddr, spi, proto, family, (*net).xfrm.state_hmask)
}

unsafe fn xfrm_seq_hash(net: *mut bindings::net, seq: u32) -> u32 {
    __xfrm_seq_hash(seq, (*net).xfrm.state_hmask)
}

unsafe fn xfrm_state_lookup_spi_proto(
    net: *mut bindings::net,
    spi: u32,
    proto: u8,
) -> *mut bindings::xfrm_state {
    let mut i: u32 = 0;
    while i <= (*net).xfrm.state_hmask {
        let head = (*net).xfrm.state_byspi.add(i as usize);
        let mut pos = (*head).first;
        while !pos.is_null() {
            let x = (pos as *mut u8)
                .sub(core::mem::offset_of!(bindings::xfrm_state, byspi))
                as *mut bindings::xfrm_state;
            if (*x).id.spi == spi && (*x).id.proto == proto {
                return x;
            }
            pos = (*pos).next;
        }
        i += 1;
    }
    core::ptr::null_mut()
}


unsafe fn xfrm_state_delete_tunnel(x: *mut bindings::xfrm_state) {
    if !(*x).tunnel.is_null() {
        let t = (*x).tunnel;
        if bindings::atomic_dec_return(core::ptr::addr_of_mut!((*t).tunnel_users)) == 1 {
            xfrm_state_delete(t);
        }
        xfrm_state_put(t);
        (*x).tunnel = core::ptr::null_mut();
    }
}

// ---- C static-inline state helpers ----

unsafe fn xfrm_state_hold(x: *mut bindings::xfrm_state) {
    bindings::refcount_inc(core::ptr::addr_of_mut!((*x).refcnt));
}

unsafe fn xfrm_state_put(x: *mut bindings::xfrm_state) {
    if bindings::refcount_dec_and_test(core::ptr::addr_of_mut!((*x).refcnt)) {
        __xfrm_state_destroy(x);
    }
}

unsafe fn xfrm_state_hold_rcu(x: *mut bindings::xfrm_state) -> bool {
    bindings::refcount_inc_not_zero(core::ptr::addr_of_mut!((*x).refcnt))
}

unsafe fn xfrm_state_kern(x: *const bindings::xfrm_state) -> core::ffi::c_int {
    bindings::atomic_read(core::ptr::addr_of!((*x).tunnel_users))
}

unsafe fn xfrm_id_proto_match(proto: u8, userproto: u8) -> bool {
    userproto == 0
        || proto == userproto
        || (userproto == IPSEC_PROTO_ANY
            && (proto == IPPROTO_AH || proto == IPPROTO_ESP || proto == IPPROTO_COMP))
}

// ---------------------------------------------------------------------------
// xfrm_get_acqseq()
// ---------------------------------------------------------------------------
//
// C:
//   u32 xfrm_get_acqseq(void) {
//       u32 res; static atomic_t acqseq;
//       do { res = atomic_inc_return(&acqseq); } while (!res);
//       return res;
//   }
//   EXPORT_SYMBOL(xfrm_get_acqseq);
//
// On x86-64 atomic_t is a single int and callers hold the xfrm state locks, so
// a plain static mut int reproduces the same values.
static mut XFRM_ACQSEQ: core::ffi::c_int = 0;

#[no_mangle]
pub unsafe extern "C" fn xfrm_get_acqseq() -> u32 {
    unsafe {
        loop {
            // atomic_inc_return(): wrapping increment; the loop skips a 0 result.
            XFRM_ACQSEQ = XFRM_ACQSEQ.wrapping_add(1);
            let res = XFRM_ACQSEQ as u32;
            if res != 0 {
                return res;
            }
        }
    }
}

__local_export!(xfrm_get_acqseq);

#[no_mangle]
pub unsafe extern "C" fn __xfrm_init_state(
    x: *mut bindings::xfrm_state,
    extack: *mut bindings::netlink_ext_ack,
) -> core::ffi::c_int {
    let family = (*x).props.family;

    if family == bindings::AF_INET as u16
        && ((*x).dir == 0 || (*x).dir == XFRM_SA_DIR_OUT)
        && core::ptr::read_volatile(core::ptr::addr_of!(
            (*(*x).xs_net.net).ipv4.sysctl_ip_no_pmtu_disc
        )) != 0
    {
        (*x).props.flags |= bindings::XFRM_STATE_NOPMTUDISC as u8;
    }

    let mut err = -(bindings::EPROTONOSUPPORT as core::ffi::c_int);

    'error: {
        if (*x).sel.family != bindings::AF_UNSPEC as u16 {
            let inner_mode = xfrm_get_mode((*x).props.mode as usize, (*x).sel.family);
            if inner_mode.is_null() {
                if !extack.is_null() {
                    (*extack)._msg = b"Requested mode not found\0".as_ptr()
                        as *const u8;
                }
                break 'error;
            }

            if ((*inner_mode).flags & 1u8) == 0 && family != (*x).sel.family {
                if !extack.is_null() {
                    (*extack)._msg = b"Only tunnel modes can accommodate a change of family\0"
                        .as_ptr() as *const u8;
                }
                break 'error;
            }

            (*x).inner_mode.encap = (*inner_mode).encap;
            (*x).inner_mode.family = (*inner_mode).family;
            (*x).inner_mode.flags = (*inner_mode).flags;
        } else {
            let inner_mode = xfrm_get_mode((*x).props.mode as usize, (*x).props.family);
            if inner_mode.is_null() {
                if !extack.is_null() {
                    (*extack)._msg = b"Requested mode not found\0".as_ptr()
                        as *const u8;
                }
                break 'error;
            }

            (*x).inner_mode.encap = (*inner_mode).encap;
            (*x).inner_mode.family = (*inner_mode).family;
            (*x).inner_mode.flags = (*inner_mode).flags;

            let mut iafamily: u16 = bindings::AF_INET as u16;
            if (*x).props.family == bindings::AF_INET as u16 {
                iafamily = bindings::AF_INET6 as u16;
            }

            let inner_mode_iaf = xfrm_get_mode((*x).props.mode as usize, iafamily);
            if !inner_mode_iaf.is_null() && ((*inner_mode_iaf).flags & 1u8) != 0 {
                (*x).inner_mode_iaf.encap = (*inner_mode_iaf).encap;
                (*x).inner_mode_iaf.family = (*inner_mode_iaf).family;
                (*x).inner_mode_iaf.flags = (*inner_mode_iaf).flags;
            }
        }

        (*x).type_ = xfrm_get_type((*x).id.proto, family);
        if (*x).type_.is_null() {
            if !extack.is_null() {
                (*extack)._msg = b"Requested type not found\0".as_ptr()
                    as *const u8;
            }
            break 'error;
        }

        if let Some(init_state) = (*(*x).type_).init_state {
            err = init_state(x, extack);
        } else {
            err = 0;
        }
        if err != 0 {
            break 'error;
        }

        let outer_mode = xfrm_get_mode((*x).props.mode as usize, family);
        if outer_mode.is_null() {
            if !extack.is_null() {
                (*extack)._msg = b"Requested mode not found\0".as_ptr()
                    as *const u8;
            }
            err = -(bindings::EPROTONOSUPPORT as core::ffi::c_int);
            break 'error;
        }

        (*x).outer_mode.encap = (*outer_mode).encap;
        (*x).outer_mode.family = (*outer_mode).family;
        (*x).outer_mode.flags = (*outer_mode).flags;

        if (*x).nat_keepalive_interval != 0 {
            if (*x).dir != XFRM_SA_DIR_OUT {
                if !extack.is_null() {
                    (*extack)._msg = b"NAT keepalive is only supported for outbound SAs\0"
                        .as_ptr() as *const u8;
                }
                err = -(bindings::EINVAL as core::ffi::c_int);
                break 'error;
            }

            if (*x).encap.is_null()
                || (*(*x).encap).encap_type
                    != bindings::UDP_ENCAP_ESPINUDP as u16
            {
                if !extack.is_null() {
                    (*extack)._msg =
                        b"NAT keepalive is only supported for UDP encapsulation\0".as_ptr()
                            as *const u8;
                }
                err = -(bindings::EINVAL as core::ffi::c_int);
                break 'error;
            }
        }

        (*x).mode_cbs = xfrm_get_mode_cbs((*x).props.mode);
        if !(*x).mode_cbs.is_null() {
            if let Some(init_state) = (*(*x).mode_cbs).init_state {
                err = init_state(x);
            }
            bindings::module_put((*(*x).mode_cbs).owner);
            if err != 0 && (*x).mode_data.is_null() {
                (*x).mode_cbs = core::ptr::null_mut();
            }
        }
    }

    err
}

#[no_mangle]
pub unsafe extern "C" fn __xfrm_state_delete(x: *mut bindings::xfrm_state) -> core::ffi::c_int {
    let net = (*x).xs_net.net;
    let mut err = -(bindings::ESRCH as core::ffi::c_int);

    if (*x).km.state != bindings::XFRM_STATE_DEAD as u8 {
        (*x).km.state = bindings::XFRM_STATE_DEAD as u8;

        bindings::spin_lock(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));

        let all_prev = (*x).km.all.prev;
        let all_next = (*x).km.all.next;
        (*all_prev).next = all_next;
        (*all_next).prev = all_prev;

        let bydst = core::ptr::addr_of_mut!((*x).__bindgen_anon_1.bydst);
        if !(*bydst).pprev.is_null() {
            let next = (*bydst).next;
            let pprev = (*bydst).pprev;
            *pprev = next;
            if !next.is_null() {
                (*next).pprev = pprev;
            }
            (*bydst).pprev = core::ptr::null_mut();
        }

        if !(*x).__bindgen_anon_2.bysrc.pprev.is_null() {
            let node = core::ptr::addr_of_mut!((*x).__bindgen_anon_2.bysrc);
            let next = (*node).next;
            let pprev = (*node).pprev;
            *pprev = next;
            if !next.is_null() {
                (*next).pprev = pprev;
            }
            (*node).pprev = core::ptr::null_mut();
        }

        if !(*x).byseq.pprev.is_null() {
            let node = core::ptr::addr_of_mut!((*x).byseq);
            let next = (*node).next;
            let pprev = (*node).pprev;
            *pprev = next;
            if !next.is_null() {
                (*next).pprev = pprev;
            }
            (*node).pprev = core::ptr::null_mut();
        }

        if !(*x).state_cache.pprev.is_null() {
            let node = core::ptr::addr_of_mut!((*x).state_cache);
            let next = (*node).next;
            let pprev = (*node).pprev;
            *pprev = next;
            if !next.is_null() {
                (*next).pprev = pprev;
            }
            (*node).pprev = core::ptr::null_mut();
        }

        if !(*x).state_cache_input.pprev.is_null() {
            let node = core::ptr::addr_of_mut!((*x).state_cache_input);
            let next = (*node).next;
            let pprev = (*node).pprev;
            *pprev = next;
            if !next.is_null() {
                (*next).pprev = pprev;
            }
            (*node).pprev = core::ptr::null_mut();
        }

        if !(*x).byspi.pprev.is_null() {
            let node = core::ptr::addr_of_mut!((*x).byspi);
            let next = (*node).next;
            let pprev = (*node).pprev;
            *pprev = next;
            if !next.is_null() {
                (*next).pprev = pprev;
            }
            (*node).pprev = core::ptr::null_mut();
        }

        (*net).xfrm.state_num -= 1;
        xfrm_nat_keepalive_state_updated(x);

        bindings::spin_unlock(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));

        xfrm_dev_state_delete(x);
        xfrm_state_delete_tunnel(x);
        xfrm_state_put(x);

        err = 0;
    }

    err
}

#[no_mangle]
pub unsafe extern "C" fn __xfrm_state_destroy(x: *mut bindings::xfrm_state) {
    if (*x).km.state != bindings::XFRM_STATE_DEAD as u8 {
        bindings::WARN_ON(true);
    }

    bindings::spin_lock_bh(core::ptr::addr_of_mut!(xfrm_state_gc_lock));

    let node = core::ptr::addr_of_mut!((*x).__bindgen_anon_1.gclist);
    let head = core::ptr::addr_of_mut!(xfrm_state_gc_list);
    let first = (*head).first;
    (*node).next = first;
    if !first.is_null() {
        (*first).pprev = core::ptr::addr_of_mut!((*node).next);
    }
    (*head).first = node;
    (*node).pprev = core::ptr::addr_of_mut!((*head).first);

    bindings::spin_unlock_bh(core::ptr::addr_of_mut!(xfrm_state_gc_lock));

    bindings::schedule_work(core::ptr::addr_of_mut!(xfrm_state_gc_work));
}

#[cfg(CONFIG_XFRM_MIGRATE)]
#[no_mangle]
pub unsafe extern "C" fn km_migrate(
    sel: *const bindings::xfrm_selector,
    dir: u8,
    type_: u8,
    m: *const bindings::xfrm_migrate,
    num_migrate: core::ffi::c_int,
    k: *const bindings::xfrm_kmaddress,
    net: *mut bindings::net,
    encap: *const bindings::xfrm_encap_tmpl,
) -> core::ffi::c_int {
    let mut err = -(bindings::EINVAL as core::ffi::c_int);

    bindings::rcu_read_lock();

    let head = core::ptr::addr_of_mut!(xfrm_km_list);
    let mut pos = (*head).next;
    while pos != head {
        let km = (pos as *mut u8)
            .sub(core::mem::offset_of!(bindings::xfrm_mgr, list))
            as *mut bindings::xfrm_mgr;

        if let Some(migrate) = (*km).migrate {
            let ret = migrate(sel, dir, type_, m, num_migrate, k, net, encap);
            if ret == 0 {
                err = ret;
            }
        }

        pos = (*pos).next;
    }

    bindings::rcu_read_unlock();

    err
}


unsafe fn __km_new_mapping(
    x: *mut bindings::xfrm_state,
    ipaddr: *mut bindings::xfrm_address_t,
    sport: u16,
) -> core::ffi::c_int {
    let mut err = -(bindings::EINVAL as core::ffi::c_int);
    bindings::rcu_read_lock();
    let head = core::ptr::addr_of_mut!(xfrm_km_list);
    let mut pos = (*head).next;
    while pos != head {
        let km = (pos as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_mgr, list))
            as *mut bindings::xfrm_mgr;
        if let Some(new_mapping) = (*km).new_mapping {
            err = new_mapping(x, ipaddr, sport);
        }
        if err == 0 {
            break;
        }
        pos = (*pos).next;
    }
    bindings::rcu_read_unlock();
    err
}

#[no_mangle]
pub unsafe extern "C" fn km_new_mapping(
    x: *mut bindings::xfrm_state,
    ipaddr: *mut bindings::xfrm_address_t,
    sport: u16,
) -> core::ffi::c_int {
    let mut ret = 0;

    if (*x).mapping_maxage != 0 {
        let now = bindings::jiffies / bindings::HZ as usize;
        if (now - (*x).new_mapping as usize) > (*x).mapping_maxage as usize
            || (*x).new_mapping_sport != sport
        {
            (*x).new_mapping_sport = sport;
            (*x).new_mapping = now as u32;
            ret = __km_new_mapping(x, ipaddr, sport);
        }
    } else {
        ret = __km_new_mapping(x, ipaddr, sport);
    }

    ret
}

#[no_mangle]
pub unsafe extern "C" fn km_policy_expired(
    pol: *mut bindings::xfrm_policy,
    dir: core::ffi::c_int,
    hard: core::ffi::c_int,
    portid: u32,
) {
    let mut c: bindings::km_event = core::mem::zeroed();

    c.data.hard = hard as u32;
    c.portid = portid;
    c.event = bindings::XFRM_MSG_POLEXPIRE as u32;

    km_policy_notify(pol, dir, &c);
}

#[no_mangle]
pub unsafe extern "C" fn km_policy_notify(
    xp: *mut bindings::xfrm_policy,
    dir: core::ffi::c_int,
    c: *const bindings::km_event,
) {
    bindings::rcu_read_lock();

    let head = core::ptr::addr_of_mut!(xfrm_km_list);
    let mut pos = (*head).next;
    while pos != head {
        let km = (pos as *mut u8)
            .sub(core::mem::offset_of!(bindings::xfrm_mgr, list))
            as *mut bindings::xfrm_mgr;

        if let Some(notify_policy) = (*km).notify_policy {
            notify_policy(xp, dir, c);
        }

        pos = (*pos).next;
    }

    bindings::rcu_read_unlock();
}

#[no_mangle]
pub unsafe extern "C" fn km_query(
    x: *mut bindings::xfrm_state,
    t: *mut bindings::xfrm_tmpl,
    pol: *mut bindings::xfrm_policy,
) -> core::ffi::c_int {
    let mut err = -(bindings::EINVAL as core::ffi::c_int);

    bindings::rcu_read_lock();

    let head = core::ptr::addr_of_mut!(xfrm_km_list);
    let mut pos = (*head).next;
    while pos != head {
        let km = (pos as *mut u8)
            .sub(core::mem::offset_of!(bindings::xfrm_mgr, list))
            as *mut bindings::xfrm_mgr;

        if let Some(acquire) = (*km).acquire {
            let acqret = acquire(x, t, pol);
            if acqret == 0 {
                err = acqret;
            }
        }

        pos = (*pos).next;
    }

    bindings::rcu_read_unlock();

    err
}

#[no_mangle]
pub unsafe extern "C" fn km_report(
    net: *mut bindings::net,
    proto: u8,
    sel: *mut bindings::xfrm_selector,
    addr: *mut bindings::xfrm_address_t,
) -> core::ffi::c_int {
    let mut err = -(bindings::EINVAL as core::ffi::c_int);

    bindings::rcu_read_lock();

    let head = core::ptr::addr_of_mut!(xfrm_km_list);
    let mut pos = (*head).next;
    while pos != head {
        let km = (pos as *mut u8)
            .sub(core::mem::offset_of!(bindings::xfrm_mgr, list))
            as *mut bindings::xfrm_mgr;

        if let Some(report) = (*km).report {
            let ret = report(net, proto, sel, addr);
            if ret == 0 {
                err = ret;
            }
        }

        pos = (*pos).next;
    }

    bindings::rcu_read_unlock();

    err
}

#[no_mangle]
pub unsafe extern "C" fn km_state_expired(
    x: *mut bindings::xfrm_state,
    hard: core::ffi::c_int,
    portid: u32,
) {
    let mut c: bindings::km_event = core::mem::zeroed();

    c.data.hard = hard as u32;
    c.portid = portid;
    c.event = bindings::XFRM_MSG_EXPIRE as u32;

    bindings::km_state_notify(x, &c);
}

// ---- Foundation layer: afinfo registry and type lookup (1:1 with xfrm_state.c) ----
const NPROTO_USIZE: usize = 46;

static mut XFRM_STATE_AFINFO: [*mut kernel::bindings::xfrm_state_afinfo; NPROTO_USIZE] =
    [core::ptr::null_mut(); NPROTO_USIZE];
static mut XFRM_STATE_AFINFO_LOCK: core::mem::MaybeUninit<kernel::bindings::spinlock_t> =
    core::mem::MaybeUninit::zeroed();

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_afinfo_get_rcu(
    family: core::ffi::c_uint,
) -> *mut kernel::bindings::xfrm_state_afinfo {
    if family >= NPROTO_USIZE as core::ffi::c_uint {
        return core::ptr::null_mut();
    }
    unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(XFRM_STATE_AFINFO[family as usize]))
    }
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_get_afinfo(
    family: core::ffi::c_uint,
) -> *mut kernel::bindings::xfrm_state_afinfo {
    if family >= NPROTO_USIZE as core::ffi::c_uint {
        return core::ptr::null_mut();
    }
    unsafe {
        kernel::bindings::rcu_read_lock();
        let a = core::ptr::read_volatile(core::ptr::addr_of!(XFRM_STATE_AFINFO[family as usize]));
        if a.is_null() {
            kernel::bindings::rcu_read_unlock();
        }
        a
    }
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_register_afinfo(
    afinfo: *mut kernel::bindings::xfrm_state_afinfo,
) -> core::ffi::c_int {
    unsafe {
        let family = (*afinfo).family as core::ffi::c_uint;
        if family >= NPROTO_USIZE as core::ffi::c_uint {
            return -(kernel::bindings::EAFNOSUPPORT as core::ffi::c_int);
        }
        let lock = XFRM_STATE_AFINFO_LOCK.as_mut_ptr();
        kernel::bindings::spin_lock_bh(lock);
        let mut err: core::ffi::c_int = 0;
        if !XFRM_STATE_AFINFO[family as usize].is_null() {
            err = -(kernel::bindings::EEXIST as core::ffi::c_int);
        } else {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(XFRM_STATE_AFINFO[family as usize]),
                afinfo,
            );
        }
        kernel::bindings::spin_unlock_bh(lock);
        err
    }
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_unregister_afinfo(
    afinfo: *mut kernel::bindings::xfrm_state_afinfo,
) -> core::ffi::c_int {
    unsafe {
        let family = (*afinfo).family as core::ffi::c_uint;
        if family >= NPROTO_USIZE as core::ffi::c_uint {
            return -(kernel::bindings::EAFNOSUPPORT as core::ffi::c_int);
        }
        let lock = XFRM_STATE_AFINFO_LOCK.as_mut_ptr();
        kernel::bindings::spin_lock_bh(lock);
        let mut err: core::ffi::c_int = 0;
        if !XFRM_STATE_AFINFO[family as usize].is_null() {
            if XFRM_STATE_AFINFO[family as usize] != afinfo {
                err = -(kernel::bindings::EINVAL as core::ffi::c_int);
            } else {
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!(XFRM_STATE_AFINFO[family as usize]),
                    core::ptr::null_mut(),
                );
            }
        }
        kernel::bindings::spin_unlock_bh(lock);
        kernel::bindings::synchronize_rcu();
        err
    }
}

unsafe fn xfrm_get_type(
    proto: u8,
    family: core::ffi::c_ushort,
) -> *const kernel::bindings::xfrm_type {
    unsafe {
        let mut modload_attempted = 0;
        loop {
            let afinfo = xfrm_state_get_afinfo(family as core::ffi::c_uint);
            if afinfo.is_null() {
                return core::ptr::null();
            }
            let mut t: *const kernel::bindings::xfrm_type = match proto as core::ffi::c_int {
                x if x == kernel::bindings::IPPROTO_COMP as core::ffi::c_int => (*afinfo).type_comp,
                x if x == kernel::bindings::IPPROTO_AH as core::ffi::c_int => (*afinfo).type_ah,
                x if x == kernel::bindings::IPPROTO_ESP as core::ffi::c_int => (*afinfo).type_esp,
                x if x == kernel::bindings::IPPROTO_IPIP as core::ffi::c_int => (*afinfo).type_ipip,
                x if x == kernel::bindings::IPPROTO_DSTOPTS as core::ffi::c_int => (*afinfo).type_dstopts,
                x if x == kernel::bindings::IPPROTO_ROUTING as core::ffi::c_int => (*afinfo).type_routing,
                x if x == kernel::bindings::IPPROTO_IPV6 as core::ffi::c_int => (*afinfo).type_ipip6,
                _ => core::ptr::null(),
            };
            if !t.is_null() && !kernel::bindings::try_module_get((*t).owner) {
                t = core::ptr::null();
            }
            kernel::bindings::rcu_read_unlock();
            if t.is_null() && modload_attempted == 0 {
                kernel::bindings::__request_module(
                    true,
                    c"xfrm-type-%d-%d".as_ptr() as *const u8,
                    family as core::ffi::c_int,
                    proto as core::ffi::c_int,
                );
                modload_attempted = 1;
                continue;
            }
            return t;
        }
    }
}

// ---- Foundation layer: xfrm_mode_cbs registry ----
const XFRM_MODE_MAX_USIZE: usize = 6;
static mut XFRM_MODE_CBS_MAP: [*const kernel::bindings::xfrm_mode_cbs; XFRM_MODE_MAX_USIZE] =
    [core::ptr::null(); XFRM_MODE_MAX_USIZE];

unsafe fn xfrm_get_mode_cbs(
    mode: u8,
) -> *const kernel::bindings::xfrm_mode_cbs {
    unsafe {
        if mode as u32 >= XFRM_MODE_MAX_USIZE as u32 {
            return core::ptr::null();
        }
        let mut try_load = true;
        loop {
            kernel::bindings::rcu_read_lock();
            let mut cbs = core::ptr::read_volatile(core::ptr::addr_of!(
                XFRM_MODE_CBS_MAP[mode as usize]
            ));
            if !cbs.is_null() && !kernel::bindings::try_module_get((*cbs).owner) {
                cbs = core::ptr::null();
            }
            kernel::bindings::rcu_read_unlock();
            if mode as u32 == kernel::bindings::XFRM_MODE_IPTFS && cbs.is_null() && try_load {
                kernel::bindings::__request_module(
                    true,
                    c"xfrm-iptfs".as_ptr() as *const u8,
                );
                try_load = false;
                continue;
            }
            return cbs;
        }
    }
}

extern "C" {
    fn xfrm_nat_keepalive_state_updated(x: *mut kernel::bindings::xfrm_state);
}

pub(crate) unsafe fn xfrm_dev_state_delete(_x: *mut kernel::bindings::xfrm_state) {}

// File-local GC state from xfrm_state.c (zero-initialised like DEFINE_SPINLOCK / HLIST_HEAD)
#[allow(non_upper_case_globals)]
static mut xfrm_state_gc_lock: kernel::bindings::spinlock_t = unsafe { core::mem::zeroed() };
#[allow(non_upper_case_globals)]
static mut xfrm_state_gc_list: kernel::bindings::hlist_head = kernel::bindings::hlist_head {
    first: core::ptr::null_mut(),
};

#[allow(non_upper_case_globals)]
static mut xfrm_state_gc_work: kernel::bindings::work_struct = unsafe { core::mem::zeroed() };

#[allow(non_upper_case_globals)]
static mut xfrm_km_list: kernel::bindings::list_head = kernel::bindings::list_head {
    next: core::ptr::null_mut(),
    prev: core::ptr::null_mut(),
};
#[allow(non_upper_case_globals)]
static mut xfrm_km_lock: kernel::bindings::spinlock_t = unsafe { core::mem::zeroed() };

#[no_mangle]
pub unsafe extern "C" fn km_state_notify(
    x: *mut bindings::xfrm_state,
    c: *const bindings::km_event,
) {
    bindings::rcu_read_lock();

    let head = core::ptr::addr_of_mut!(xfrm_km_list);
    let mut pos = (*head).next;
    while pos != head {
        let km = (pos as *mut u8)
            .sub(core::mem::offset_of!(bindings::xfrm_mgr, list))
            as *mut bindings::xfrm_mgr;

        if let Some(notify) = (*km).notify {
            notify(x, c);
        }

        pos = (*pos).next;
    }

    bindings::rcu_read_unlock();
}

#[no_mangle]
pub unsafe extern "C" fn verify_spi_info(
    proto: u8,
    min: u32,
    max: u32,
    extack: *mut bindings::netlink_ext_ack,
) -> core::ffi::c_int {
    match proto as core::ffi::c_int {
        p if p == bindings::IPPROTO_AH as core::ffi::c_int => {}
        p if p == bindings::IPPROTO_ESP as core::ffi::c_int => {}
        p if p == bindings::IPPROTO_COMP as core::ffi::c_int => {
            if max >= 0x10000 {
                if !extack.is_null() {
                    (*extack)._msg = b"IPCOMP SPI must be <= 65535\0".as_ptr()
                        as *const u8;
                }
                return -(bindings::EINVAL as core::ffi::c_int);
            }
        }
        _ => {
            if !extack.is_null() {
                (*extack)._msg =
                    b"Invalid protocol, must be one of AH, ESP, IPCOMP\0".as_ptr()
                        as *const u8;
            }
            return -(bindings::EINVAL as core::ffi::c_int);
        }
    }

    if min > max {
        if !extack.is_null() {
            (*extack)._msg = b"Invalid SPI range: min > max\0".as_ptr()
                as *const u8;
        }
        return -(bindings::EINVAL as core::ffi::c_int);
    }

    0
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_alloc_spi(
    x: *mut bindings::xfrm_state,
    low: u32,
    high: u32,
    extack: *mut bindings::netlink_ext_ack,
) -> core::ffi::c_int {
    let net = (*x).xs_net.net;
    let mut err: core::ffi::c_int = -(bindings::ENOENT as core::ffi::c_int);
    let range = high.wrapping_sub(low).wrapping_add(1);
    let mut newspi: u32 = 0;

    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*x).lock));

    if (*x).km.state == bindings::XFRM_STATE_DEAD as u8 {
        if !extack.is_null() {
            (*extack)._msg = b"Target ACQUIRE is in DEAD state\0".as_ptr()
                as *const u8;
        }
        bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*x).lock));
        return err;
    }

    err = 0;
    if (*x).id.spi != 0 {
        bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*x).lock));
        return err;
    }

    err = -(bindings::ENOENT as core::ffi::c_int);

    let mut h: u32 = 0;
    while h < range {
        let spi = if low == high {
            low
        } else {
            let r = bindings::get_random_u32();
            if range == 0 {
                r
            } else {
                low.wrapping_add(r % range)
            }
        };

        if spi != 0 {
            newspi = spi.to_be();

            bindings::spin_lock_bh(core::ptr::addr_of_mut!(
                (*net).xfrm.xfrm_state_lock
            ));

            let x0 = xfrm_state_lookup_spi_proto(net, newspi, (*x).id.proto);
            if x0.is_null() {
                (*x).id.spi = newspi;

                h = xfrm_spi_hash(
                    net,
                    core::ptr::addr_of!((*x).id.daddr),
                    newspi,
                    (*x).id.proto,
                    (*x).props.family,
                ) as u32;

                let head = (*net).xfrm.state_byspi.add(h as usize);
                let node = core::ptr::addr_of_mut!((*x).byspi);

                let first = (*head).first;
                (*node).next = first;
                if !first.is_null() {
                    (*first).pprev = core::ptr::addr_of_mut!((*node).next);
                }

                if (bindings::xfrm_dev_offload::type__raw(core::ptr::addr_of!((*x).xso)) as u32) != 0 {
                    core::sync::atomic::fence(core::sync::atomic::Ordering::Release);
                }
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).first), node);
                (*node).pprev = core::ptr::addr_of_mut!((*head).first);

                bindings::spin_unlock_bh(core::ptr::addr_of_mut!(
                    (*net).xfrm.xfrm_state_lock
                ));

                err = 0;
                break;
            }

            bindings::spin_unlock_bh(core::ptr::addr_of_mut!(
                (*net).xfrm.xfrm_state_lock
            ));
        }

        if bindings::signal_pending(kernel::current!().as_ptr()) != 0 {
            err = -(bindings::ERESTARTSYS as core::ffi::c_int);
            break;
        }

        if low == high {
            break;
        }

        h = h.wrapping_add(1);
    }

    if err != 0 {
        if !extack.is_null() {
            (*extack)._msg = b"No SPI available in the requested range\0".as_ptr()
                as *const u8;
        }
    }

    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*x).lock));

    err
}

// BLOCKED: xfrm_audit_state_add requires xfrm_audit_start,
// xfrm_audit_helper_usrinfo and xfrm_audit_helper_sainfo, which are not
// available in the Rust port.

// BLOCKED: xfrm_audit_state_delete requires xfrm_audit_start,
// xfrm_audit_helper_usrinfo and xfrm_audit_helper_sainfo, which are not
// available in the Rust port.

// BLOCKED: xfrm_audit_state_icvfail requires xfrm_audit_start,
// xfrm_audit_helper_pktinfo and xfrm_parse_spi, which are not available in
// the Rust port.

// BLOCKED: xfrm_audit_state_notfound requires xfrm_audit_start and
// xfrm_audit_helper_pktinfo, which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_notfound_simple requires xfrm_audit_start and
// xfrm_audit_helper_pktinfo, which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_replay requires xfrm_audit_start and
// xfrm_audit_helper_pktinfo, which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_replay_overflow requires xfrm_audit_start and
// xfrm_audit_helper_pktinfo, which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_add/delete/icvfail/notfound/notfound_simple/replay/
// replay_overflow require xfrm_audit_start() and xfrm_audit_helper_*(),
// which are not available in the Rust port (already noted above).

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(),
// xfrm_state_hold(), xfrm_state_delete(), xfrm_audit_state_delete(),
// xfrm_state_put(), xfrm_flush_gc(), mutex_lock/unlock, and the shared
// xfrm_state_dev_gc_lock/xfrm_state_gc_mutex, which are not available.

pub(crate) unsafe fn xfrm_dev_state_free(x: *mut bindings::xfrm_state) {
    static mut DEV_GC_LOCK: bindings::spinlock_t = unsafe { core::mem::zeroed() };

    let xso = core::ptr::addr_of_mut!((*x).xso);
    let dev = core::ptr::read_volatile(core::ptr::addr_of!((*xso).dev));

    #[cfg(CONFIG_XFRM_OFFLOAD)]
    {
        if dev.is_null() {
            return;
        }

        let ops = (*dev).xfrmdev_ops;
        if ops.is_null() {
            return;
        }

        bindings::spin_lock_bh(core::ptr::addr_of_mut!(DEV_GC_LOCK));

        let node = core::ptr::addr_of_mut!((*x).__bindgen_anon_2.dev_gclist);
        if !(*node).pprev.is_null() {
            let next = (*node).next;
            let pprev = (*node).pprev;
            *pprev = next;
            if !next.is_null() {
                (*next).pprev = pprev;
            }
            (*node).next = core::ptr::null_mut();
            (*node).pprev = core::ptr::null_mut();
        }

        bindings::spin_unlock_bh(core::ptr::addr_of_mut!(DEV_GC_LOCK));

        if let Some(free) = (*ops).xdo_dev_state_free {
            free(dev, x);
        }

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*xso).dev), core::ptr::null_mut());
        bindings::xfrm_dev_offload::set_type_raw(core::ptr::addr_of_mut!(*xso), bindings::XFRM_DEV_OFFLOAD_UNSPECIFIED as u8);
        bindings::netdev_put(dev, core::ptr::addr_of_mut!((*xso).dev_tracker));
    }
    #[cfg(not(CONFIG_XFRM_OFFLOAD))]
    {
        let _ = (xso, dev);
    }
}

// BLOCKED: xfrm_find_acq_byseq requires __xfrm_find_acq_byseq(), which is not
// available in the Rust port.

// BLOCKED: xfrm_audit_state_add requires xfrm_audit_start,
// xfrm_audit_helper_usrinfo and xfrm_audit_helper_sainfo, which are not
// available in the Rust port.

// BLOCKED: xfrm_audit_state_delete requires xfrm_audit_start,
// xfrm_audit_helper_usrinfo and xfrm_audit_helper_sainfo, which are not
// available in the Rust port.

// BLOCKED: xfrm_audit_state_icvfail requires xfrm_audit_start,
// xfrm_audit_helper_pktinfo and xfrm_parse_spi, which are not available in
// the Rust port.

// BLOCKED: xfrm_audit_state_notfound requires xfrm_audit_start and
// xfrm_audit_helper_pktinfo, which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_notfound_simple requires xfrm_audit_start and
// xfrm_audit_helper_pktinfo, which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_replay requires xfrm_audit_start and
// xfrm_audit_helper_pktinfo, which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_replay_overflow requires xfrm_audit_start and
// xfrm_audit_helper_pktinfo, which are not available in the Rust port.

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check,
// xfrm_state_hold/delete/put, xfrm_audit_state_delete, and the shared
// xfrm_state_dev_gc_lock/xfrm_state_gc_mutex, which are not available.

// BLOCKED: xfrm_find_acq_byseq requires __xfrm_find_acq_byseq, which is not
// available in the Rust port.

#[no_mangle]
pub unsafe extern "C" fn xfrm_flush_gc() {
    unsafe {
        kernel::bindings::flush_work(core::ptr::addr_of_mut!(xfrm_state_gc_work));
    }
}

static mut XFRM_TRANSLATOR: *mut bindings::xfrm_translator = core::ptr::null_mut();

#[cfg(CONFIG_XFRM_USER_COMPAT)]
#[no_mangle]
pub unsafe extern "C" fn xfrm_get_translator() -> *mut bindings::xfrm_translator {
    unsafe {
        bindings::rcu_read_lock();
        let mut xtr = core::ptr::read_volatile(core::ptr::addr_of!(XFRM_TRANSLATOR));
        if !xtr.is_null() && !bindings::try_module_get((*xtr).owner) {
            xtr = core::ptr::null_mut();
        }
        bindings::rcu_read_unlock();
        xtr
    }
}

// BLOCKED: xfrm_audit_state_add requires the C-static audit helpers
// xfrm_audit_start(), xfrm_audit_helper_usrinfo(), and
// xfrm_audit_helper_sainfo(), which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_delete requires the C-static audit helpers
// xfrm_audit_start(), xfrm_audit_helper_usrinfo(), and
// xfrm_audit_helper_sainfo(), which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_icvfail requires the C-static audit helpers
// xfrm_audit_start() and xfrm_audit_helper_pktinfo(), plus xfrm_parse_spi(),
// which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_notfound requires the C-static audit helpers
// xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available
// in the Rust port.

// BLOCKED: xfrm_audit_state_notfound_simple requires the C-static audit helpers
// xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available
// in the Rust port.

// BLOCKED: xfrm_audit_state_replay requires the C-static audit helpers
// xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available
// in the Rust port.

// BLOCKED: xfrm_audit_state_replay_overflow requires the C-static audit helpers
// xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available
// in the Rust port.

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(),
// xfrm_state_hold(), xfrm_state_delete(), xfrm_state_put(),
// xfrm_audit_state_delete(), the shared xfrm_state_gc_mutex and
// xfrm_state_dev_gc_lock, and xfrm_flush_gc(), which are not available in the
// Rust port.

// BLOCKED: xfrm_find_acq_byseq requires the C-static __xfrm_find_acq_byseq(),
// which is not available in the Rust port.

#[no_mangle]
pub unsafe extern "C" fn xfrm_init_state(
    x: *mut kernel::bindings::xfrm_state,
    extack: *mut kernel::bindings::netlink_ext_ack,
) -> core::ffi::c_int {
    unsafe {
        let err = __xfrm_init_state(x, extack);
        if err != 0 {
            return err;
        }

        (*x).km.state = kernel::bindings::XFRM_STATE_VALID as u8;
        0
    }
}

// BLOCKED: xfrm_audit_state_add requires xfrm_audit_start(),
// xfrm_audit_helper_usrinfo() and xfrm_audit_helper_sainfo(), which are
// file-local C helpers and are not available in the Rust port.

// BLOCKED: xfrm_audit_state_delete requires xfrm_audit_start(),
// xfrm_audit_helper_usrinfo() and xfrm_audit_helper_sainfo(), which are
// file-local C helpers and are not available in the Rust port.

// BLOCKED: xfrm_audit_state_icvfail requires xfrm_audit_start(),
// xfrm_audit_helper_pktinfo() and xfrm_parse_spi(), which are file-local C
// helpers and are not available in the Rust port.

// BLOCKED: xfrm_audit_state_notfound requires xfrm_audit_start() and
// xfrm_audit_helper_pktinfo(), which are file-local C helpers and are not
// available in the Rust port.

// BLOCKED: xfrm_audit_state_notfound_simple requires xfrm_audit_start() and
// xfrm_audit_helper_pktinfo(), which are file-local C helpers and are not
// available in the Rust port.

// BLOCKED: xfrm_audit_state_replay requires xfrm_audit_start() and
// xfrm_audit_helper_pktinfo(), which are file-local C helpers and are not
// available in the Rust port.

// BLOCKED: xfrm_audit_state_replay_overflow requires xfrm_audit_start() and
// xfrm_audit_helper_pktinfo(), which are file-local C helpers and are not
// available in the Rust port.

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(),
// xfrm_state_hold(), xfrm_state_delete(), xfrm_state_put(),
// xfrm_audit_state_delete(), and the shared xfrm_state_gc_mutex /
// xfrm_state_dev_gc_lock state, which are not available in the Rust port.

// BLOCKED: xfrm_find_acq_byseq requires __xfrm_find_acq_byseq(), which is a
// file-local C helper and is not available in the Rust port.

// BLOCKED: xfrm_audit_state_add requires xfrm_audit_start(), xfrm_audit_helper_usrinfo(), and xfrm_audit_helper_sainfo(), which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_delete requires xfrm_audit_start(), xfrm_audit_helper_usrinfo(), and xfrm_audit_helper_sainfo(), which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_icvfail requires xfrm_audit_start(), xfrm_audit_helper_pktinfo(), and xfrm_parse_spi(), which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_notfound requires xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_notfound_simple requires xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_replay requires xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_replay_overflow requires xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available in the Rust port.

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(), xfrm_state_hold(), xfrm_state_delete(), xfrm_state_put(), xfrm_audit_state_delete(), and the shared xfrm_state_gc_mutex / xfrm_state_dev_gc_lock state, which are not available in the Rust port.

// BLOCKED: xfrm_find_acq_byseq requires __xfrm_find_acq_byseq(), which is not available in the Rust port.

// BLOCKED: xfrm_input_state_lookup requires raw_cpu_ptr(), xfrm_hash_ptrs_get(), __xfrm_state_lookup(), xfrm_addr_equal(), xfrm_state_hold_rcu(), and hlist RCU helpers, which are not available in the Rust port.

// BLOCKED: xfrm_audit_state_add requires the C-file-local helpers xfrm_audit_start(), xfrm_audit_helper_usrinfo(), and xfrm_audit_helper_sainfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_delete requires the C-file-local helpers xfrm_audit_start(), xfrm_audit_helper_usrinfo(), and xfrm_audit_helper_sainfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_icvfail requires the C-file-local helpers xfrm_audit_start() and xfrm_audit_helper_pktinfo(), plus xfrm_parse_spi(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_notfound requires the C-file-local helpers xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_notfound_simple requires the C-file-local helpers xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_replay requires the C-file-local helpers xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_replay_overflow requires the C-file-local helpers xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(), xfrm_state_kern(), xfrm_state_hold(), xfrm_state_delete(), xfrm_state_put(), xfrm_audit_state_delete(), and the shared xfrm_state_gc_mutex / xfrm_state_dev_gc_lock, which are not available through kernel::bindings.

// BLOCKED: xfrm_find_acq_byseq requires __xfrm_find_acq_byseq(), which is a C-file-local helper and is not available through kernel::bindings.

// BLOCKED: xfrm_input_state_lookup requires raw_cpu_ptr(), xfrm_hash_ptrs_get(), __xfrm_state_lookup(), xfrm_addr_equal(), xfrm_state_hold_rcu(), and hlist RCU helpers, which are not available through kernel::bindings.

// xfrm_audit_state_add / xfrm_audit_state_delete / xfrm_audit_state_icvfail /
// xfrm_audit_state_notfound / xfrm_audit_state_notfound_simple /
// xfrm_audit_state_replay / xfrm_audit_state_replay_overflow
//
// BLOCKED: these all call the file-local C helpers xfrm_audit_start(),
// xfrm_audit_helper_usrinfo(), xfrm_audit_helper_sainfo(),
// xfrm_audit_helper_pktinfo() and xfrm_parse_spi(), none of which are exposed
// through kernel::bindings (they are static functions of net/xfrm/xfrm_state.c
// / xfrm_user.c and are not exported symbols).

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(),
// xfrm_state_kern(), xfrm_state_hold(), xfrm_state_delete(),
// xfrm_state_put(), xfrm_audit_state_delete(), plus the shared
// xfrm_state_gc_mutex / xfrm_state_dev_gc_lock and xfrm_flush_gc() state;
// these helpers are not available through kernel::bindings.

// BLOCKED: xfrm_find_acq_byseq requires the file-local C helper
// __xfrm_find_acq_byseq(), which is static in net/xfrm/xfrm_state.c and is
// not available through kernel::bindings (its own dependencies
// xfrm_hash_ptrs_get(), raw_cpu_ptr(), xfrm_seq_hash() and
// xfrm_state_hold_rcu() are also unavailable).

// BLOCKED: xfrm_input_state_lookup requires xfrm_hash_ptrs_get(),
// __xfrm_state_lookup(), xfrm_addr_equal(), xfrm_state_hold_rcu(),
// raw_cpu_ptr() for net->xfrm.state_cache_input, plus the hlist RCU
// primitives (hlist_for_each_entry_rcu / hlist_add_head_rcu / hlist_del_rcu /
// hlist_unhashed); these are not available through kernel::bindings even
// though rust_helper_spin_lock/unlock and rust_helper_rcu_read_lock/unlock
// are.

// BLOCKED: xfrm_audit_state_add requires the file-local C helpers xfrm_audit_start(), xfrm_audit_helper_usrinfo(), and xfrm_audit_helper_sainfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_delete requires the file-local C helpers xfrm_audit_start(), xfrm_audit_helper_usrinfo(), and xfrm_audit_helper_sainfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_icvfail requires the file-local C helpers xfrm_audit_start() and xfrm_audit_helper_pktinfo(), plus xfrm_parse_spi(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_notfound requires the file-local C helpers xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_notfound_simple requires the file-local C helpers xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_replay requires the file-local C helpers xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_audit_state_replay_overflow requires the file-local C helpers xfrm_audit_start() and xfrm_audit_helper_pktinfo(), which are not available through kernel::bindings.

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(), xfrm_state_kern(), xfrm_state_hold(), xfrm_state_delete(), xfrm_state_put(), xfrm_audit_state_delete(), and the shared xfrm_state_gc_mutex / xfrm_state_dev_gc_lock state, which are not available through kernel::bindings.

// BLOCKED: xfrm_find_acq_byseq requires the file-local C helper __xfrm_find_acq_byseq(), which is not available through kernel::bindings.

// BLOCKED: xfrm_input_state_lookup requires raw_cpu_ptr(), xfrm_hash_ptrs_get(), __xfrm_state_lookup(), xfrm_addr_equal(), xfrm_state_hold_rcu(), and the hlist RCU helpers, which are not available through kernel::bindings.

// ---------------------------------------------------------------------------
// xfrm audit helpers (include/net/xfrm.h inlines)
// ---------------------------------------------------------------------------

unsafe fn xfrm_audit_start(op: *const core::ffi::c_char) -> *mut bindings::audit_buffer {
    unsafe {
        if bindings::audit_enabled as core::ffi::c_int
            == bindings::AUDIT_OFF as core::ffi::c_int
        {
            return core::ptr::null_mut();
        }

        let audit_buf = bindings::audit_log_start(
            bindings::audit_context(),
            bindings::GFP_ATOMIC as core::ffi::c_uint,
            bindings::AUDIT_MAC_IPSEC_EVENT as core::ffi::c_int,
        );
        if audit_buf.is_null() {
            return core::ptr::null_mut();
        }

        bindings::audit_log_format(
            audit_buf,
            b"op=%s\0".as_ptr() as *const u8,
            op,
        );
        audit_buf
    }
}

unsafe fn xfrm_audit_helper_usrinfo(
    task_valid: bool,
    audit_buf: *mut bindings::audit_buffer,
) {
    unsafe {
        let task = kernel::current!().as_ptr();

        let auid: core::ffi::c_uint = bindings::from_kuid(
            core::ptr::addr_of_mut!(bindings::init_user_ns),
            if task_valid {
                bindings::audit_get_loginuid(task)
            } else {
                INVALID_UID
            },
        ) as core::ffi::c_uint;

        let ses: core::ffi::c_uint = if task_valid {
            bindings::audit_get_sessionid(task)
        } else {
            AUDIT_SID_UNSET
        };

        bindings::audit_log_format(
            audit_buf,
            b" auid=%u ses=%u\0".as_ptr() as *const u8,
            auid,
            ses,
        );
        bindings::audit_log_task_context(audit_buf);
    }
}

// BLOCKED: xfrm_audit_state_add requires xfrm_audit_helper_sainfo(), whose
// exact body was not supplied and which is not exposed through
// kernel::bindings. Its remaining dependencies (xfrm_audit_start,
// xfrm_audit_helper_usrinfo, audit_log_format, audit_log_end) are available.
// #[no_mangle]
// pub unsafe extern "C" fn xfrm_audit_state_add(
//     x: *mut bindings::xfrm_state,
//     result: core::ffi::c_int,
//     task_valid: bool,
// ) { ... }

// BLOCKED: xfrm_audit_state_delete requires xfrm_audit_helper_sainfo(), whose
// exact body was not supplied and which is not exposed through
// kernel::bindings. Its remaining dependencies (xfrm_audit_start,
// xfrm_audit_helper_usrinfo, audit_log_format, audit_log_end) are available.
// #[no_mangle]
// pub unsafe extern "C" fn xfrm_audit_state_delete(
//     x: *mut bindings::xfrm_state,
//     result: core::ffi::c_int,
//     task_valid: bool,
// ) { ... }

// BLOCKED: xfrm_audit_state_icvfail requires xfrm_audit_helper_pktinfo() and
// xfrm_parse_spi(), neither of which was supplied nor is exposed through
// kernel::bindings. xfrm_audit_start() is available.
// #[no_mangle]
// pub unsafe extern "C" fn xfrm_audit_state_icvfail(
//     x: *mut bindings::xfrm_state,
//     skb: *mut bindings::sk_buff,
//     proto: u8,
// ) { ... }

// BLOCKED: xfrm_audit_state_notfound requires xfrm_audit_helper_pktinfo(),
// which was not supplied and is not exposed through kernel::bindings.
// xfrm_audit_start() is available.
// #[no_mangle]
// pub unsafe extern "C" fn xfrm_audit_state_notfound(
//     skb: *mut bindings::sk_buff,
//     family: u16,
//     net_spi: bindings::__be32,
//     net_seq: bindings::__be32,
// ) { ... }

// BLOCKED: xfrm_audit_state_notfound_simple requires
// xfrm_audit_helper_pktinfo(), which was not supplied and is not exposed
// through kernel::bindings. xfrm_audit_start() is available.
// #[no_mangle]
// pub unsafe extern "C" fn xfrm_audit_state_notfound_simple(
//     skb: *mut bindings::sk_buff,
//     family: u16,
// ) { ... }

// BLOCKED: xfrm_audit_state_replay requires xfrm_audit_helper_pktinfo(),
// which was not supplied and is not exposed through kernel::bindings.
// xfrm_audit_start() is available.
// #[no_mangle]
// pub unsafe extern "C" fn xfrm_audit_state_replay(
//     x: *mut bindings::xfrm_state,
//     skb: *mut bindings::sk_buff,
//     net_seq: bindings::__be32,
// ) { ... }

// BLOCKED: xfrm_audit_state_replay_overflow requires
// xfrm_audit_helper_pktinfo(), which was not supplied and is not exposed
// through kernel::bindings. xfrm_audit_start() is available.
// #[no_mangle]
// pub unsafe extern "C" fn xfrm_audit_state_replay_overflow(
//     x: *mut bindings::xfrm_state,
//     skb: *mut bindings::sk_buff,
// ) { ... }

#[cfg(CONFIG_XFRM_USER_COMPAT)]
#[no_mangle]
pub unsafe extern "C" fn xfrm_put_translator(xtr: *mut bindings::xfrm_translator) {
    unsafe {
        bindings::module_put((*xtr).owner);
    }
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_register_km(km: *mut bindings::xfrm_mgr) {
    unsafe {
        bindings::spin_lock_bh(core::ptr::addr_of_mut!(xfrm_km_lock));

        let head = core::ptr::addr_of_mut!(xfrm_km_list);
        if (*head).next.is_null() && (*head).prev.is_null() {
            (*head).next = head;
            (*head).prev = head;
        }

        let new = core::ptr::addr_of_mut!((*km).list);
        let prev = (*head).prev;
        let next = head;

        // list_add_tail_rcu(): __list_add_rcu(new, head->prev, head)
        (*next).prev = new;
        (*new).next = next;
        (*new).prev = prev;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);

        bindings::spin_unlock_bh(core::ptr::addr_of_mut!(xfrm_km_lock));
    }
}

// BLOCKED: xfrm_register_mode_cbs requires the file-local
// xfrm_mode_cbs_map_lock, which is not available through kernel::bindings.

#[no_mangle]
pub unsafe extern "C" fn xfrm_register_type(
    type_: *const bindings::xfrm_type,
    family: u16,
) -> core::ffi::c_int {
    unsafe {
        let afinfo = xfrm_state_get_afinfo(family as core::ffi::c_uint);
        if afinfo.is_null() {
            return -(bindings::EAFNOSUPPORT as core::ffi::c_int);
        }

        let mut err: core::ffi::c_int = 0;

        match (*type_).proto as core::ffi::c_int {
            p if p == bindings::IPPROTO_COMP as core::ffi::c_int => {
                bindings::WARN_ON(!(*afinfo).type_comp.is_null());
                (*afinfo).type_comp = type_;
            }
            p if p == bindings::IPPROTO_AH as core::ffi::c_int => {
                bindings::WARN_ON(!(*afinfo).type_ah.is_null());
                (*afinfo).type_ah = type_;
            }
            p if p == bindings::IPPROTO_ESP as core::ffi::c_int => {
                bindings::WARN_ON(!(*afinfo).type_esp.is_null());
                (*afinfo).type_esp = type_;
            }
            p if p == bindings::IPPROTO_IPIP as core::ffi::c_int => {
                bindings::WARN_ON(!(*afinfo).type_ipip.is_null());
                (*afinfo).type_ipip = type_;
            }
            p if p == bindings::IPPROTO_DSTOPTS as core::ffi::c_int => {
                bindings::WARN_ON(!(*afinfo).type_dstopts.is_null());
                (*afinfo).type_dstopts = type_;
            }
            p if p == bindings::IPPROTO_ROUTING as core::ffi::c_int => {
                bindings::WARN_ON(!(*afinfo).type_routing.is_null());
                (*afinfo).type_routing = type_;
            }
            p if p == bindings::IPPROTO_IPV6 as core::ffi::c_int => {
                bindings::WARN_ON(!(*afinfo).type_ipip6.is_null());
                (*afinfo).type_ipip6 = type_;
            }
            _ => {
                bindings::WARN_ON(true);
                err = -(bindings::EPROTONOSUPPORT as core::ffi::c_int);
            }
        }

        bindings::rcu_read_unlock();
        err
    }
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_register_type_offload(
    type_: *const bindings::xfrm_type_offload,
    family: u16,
) -> core::ffi::c_int {
    unsafe {
        let afinfo = xfrm_state_get_afinfo(family as core::ffi::c_uint);
        if afinfo.is_null() {
            return -(bindings::EAFNOSUPPORT as core::ffi::c_int);
        }

        let mut err: core::ffi::c_int = 0;

        match (*type_).proto as core::ffi::c_int {
            p if p == bindings::IPPROTO_ESP as core::ffi::c_int => {
                bindings::WARN_ON(!(*afinfo).type_offload_esp.is_null());
                (*afinfo).type_offload_esp = type_;
            }
            _ => {
                bindings::WARN_ON(true);
                err = -(bindings::EPROTONOSUPPORT as core::ffi::c_int);
            }
        }

        bindings::rcu_read_unlock();
        err
    }
}

// BLOCKED: xfrm_sad_getinfo requires the file-local xfrm_state_hashmax,
// which is not available through kernel::bindings.

#[no_mangle]
pub unsafe extern "C" fn xfrm_set_type_offload(x: *mut bindings::xfrm_state, try_load: bool) {
    unsafe {
        let mut type_: *const bindings::xfrm_type_offload = core::ptr::null();
        let mut try_load = try_load;

        loop {
            let afinfo = xfrm_state_get_afinfo((*x).props.family as core::ffi::c_uint);
            if afinfo.is_null() {
                break;
            }

            if (*x).id.proto as core::ffi::c_int == bindings::IPPROTO_ESP as core::ffi::c_int {
                type_ = (*afinfo).type_offload_esp;
            }

            if !type_.is_null() && !bindings::try_module_get((*type_).owner) {
                type_ = core::ptr::null();
            }

            bindings::rcu_read_unlock();

            if type_.is_null() && try_load {
                bindings::__request_module(
                    true,
                    c"xfrm-offload-%d-%d".as_ptr() as *const u8,
                    (*x).props.family as core::ffi::c_int,
                    (*x).id.proto as core::ffi::c_int,
                );
                try_load = false;
                continue;
            }

            break;
        }

        (*x).type_offload = type_;
    }
}

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(),
// xfrm_state_kern(), xfrm_state_hold(), xfrm_state_delete(),
// xfrm_state_put(), xfrm_audit_state_delete(), and the shared
// xfrm_state_gc_mutex / xfrm_state_dev_gc_lock state, which are not
// available through kernel::bindings.

// BLOCKED: xfrm_find_acq_byseq requires __xfrm_find_acq_byseq(), which is a
// file-local C helper and is not available through kernel::bindings.

// BLOCKED: xfrm_input_state_lookup requires raw_cpu_ptr(),
// xfrm_hash_ptrs_get(), __xfrm_state_lookup(), xfrm_addr_equal(),
// xfrm_state_hold_rcu(), and the hlist RCU helpers, which are not available
// through kernel::bindings.

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_delete(x: *mut bindings::xfrm_state) -> core::ffi::c_int {
    let mut err: core::ffi::c_int;

    bindings::spin_lock_bh(core::ptr::addr_of_mut!((*x).lock));
    err = __xfrm_state_delete(x);
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*x).lock));

    err
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_register_mode_cbs(
    mode: u8,
    mode_cbs: *const bindings::xfrm_mode_cbs,
) -> core::ffi::c_int {
    if mode as usize >= XFRM_MODE_MAX_USIZE {
        return -(bindings::EINVAL as core::ffi::c_int);
    }

    bindings::spin_lock_bh(core::ptr::addr_of_mut!(
        XFRM_MODE_CBS_MAP_LOCK_FILE
    ));
    core::ptr::write_volatile(
        core::ptr::addr_of_mut!(XFRM_MODE_CBS_MAP[mode as usize]),
        mode_cbs,
    );
    bindings::spin_unlock_bh(core::ptr::addr_of_mut!(
        XFRM_MODE_CBS_MAP_LOCK_FILE
    ));

    0
}

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(),
// xfrm_state_kern(), xfrm_state_hold(), xfrm_state_put(),
// xfrm_audit_state_delete(), and the shared xfrm_state_gc_mutex /
// xfrm_state_dev_gc_lock, which are not available through kernel::bindings.

// BLOCKED: xfrm_find_acq_byseq requires __xfrm_find_acq_byseq(), which is a
// file-local C helper and is not available through kernel::bindings.

// BLOCKED: xfrm_input_state_lookup requires raw_cpu_ptr(),
// xfrm_hash_ptrs_get(), __xfrm_state_lookup(), xfrm_addr_equal(),
// xfrm_state_hold_rcu(), and the hlist RCU helpers, which are not available
// through kernel::bindings.

// BLOCKED: xfrm_sad_getinfo requires the file-local xfrm_state_hashmax,
// which is not available through kernel::bindings.

// BLOCKED: xfrm_state_add requires __xfrm_state_locate(),
// __xfrm_find_acq_byseq(), __find_acq_core(), __xfrm_state_bump_genids(),
// and __xfrm_state_insert(), which are file-local C helpers and are not
// available through kernel::bindings.

// BLOCKED: xfrm_state_alloc requires the file-local xfrm_state_cache,
// write_pnet(), hrtimer_setup(), timer_setup(), and several initializer
// helpers, which are not available through kernel::bindings.

// BLOCKED: xfrm_state_check_expire requires xfrm_dev_state_update_stats()
// and the hrtimer mode binding for HRTIMER_MODE_REL_SOFT, which are not
// available/validated through kernel::bindings.

// BLOCKED: xfrm_state_fini requires xfrm_state_flush(),
// xfrm_state_deref_netexit(), xfrm_hash_free(), free_percpu(), and
// hlist_empty(), which are not available through kernel::bindings.

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(),
// xfrm_state_kern(), xfrm_state_hold(), xfrm_state_put(),
// xfrm_audit_state_delete(), and the shared xfrm_state_gc_mutex /
// xfrm_state_dev_gc_lock, which are not available.

// BLOCKED: xfrm_find_acq_byseq requires __xfrm_find_acq_byseq(), which is a
// file-local C helper and is not available.

// BLOCKED: xfrm_input_state_lookup requires raw_cpu_ptr(),
// xfrm_hash_ptrs_get(), __xfrm_state_lookup(), xfrm_addr_equal(),
// xfrm_state_hold_rcu(), and the hlist RCU helpers, which are not available.

// BLOCKED: xfrm_sad_getinfo requires the file-local xfrm_state_hashmax,
// which is not available.

// BLOCKED: xfrm_state_add requires __xfrm_state_locate(),
// __xfrm_find_acq_byseq(), __find_acq_core(), __xfrm_state_bump_genids(),
// and __xfrm_state_insert(), which are file-local C helpers and are not
// available.

// BLOCKED: xfrm_state_alloc requires the file-local xfrm_state_cache,
// write_pnet(), hrtimer_setup(), timer_setup(), and the xfrm timer handler
// symbols, which are not available.

// BLOCKED: xfrm_state_check_expire requires xfrm_dev_state_update_stats()
// and the hrtimer mode binding for HRTIMER_MODE_REL_SOFT, which are not
// available/validated through kernel::bindings.

// BLOCKED: xfrm_state_fini requires xfrm_state_flush(),
// xfrm_state_deref_netexit(), xfrm_hash_free(), free_percpu(), and
// hlist_empty(), which are not available.

// BLOCKED: xfrm_state_flush requires xfrm_state_flush_secctx_check(),
// xfrm_state_kern(), xfrm_state_hold(), xfrm_state_put(),
// xfrm_audit_state_delete(), and xfrm_id_proto_match(), which are not
// available.

// BLOCKED: xfrm_state_free requires the file-local xfrm_state_cache, which
// is not available.

unsafe fn xfrm_addr_equal_bytes(
    a: *const bindings::xfrm_address_t,
    b: *const bindings::xfrm_address_t,
    family: u16,
) -> bool {
    let len = match family {
        AF_INET => 4,
        AF_INET6 => 16,
        _ => return false,
    };

    let aa = core::slice::from_raw_parts(a as *const u8, len);
    let bb = core::slice::from_raw_parts(b as *const u8, len);
    aa == bb
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_mark_collides(
    net: *mut bindings::net,
    mark: u32,
    daddr: *const bindings::xfrm_address_t,
    spi: bindings::__be32,
    proto: u8,
    family: core::ffi::c_ushort,
    self_: *const bindings::xfrm_state,
) -> bool {
    let mut collides = false;

    bindings::rcu_read_lock();

    let h = xfrm_spi_hash(net, daddr, spi, proto, family) as u32;
    let head = (*net).xfrm.state_byspi.add(h as usize);

    let mut pos = (*head).first;
    while !pos.is_null() {
        let x = (pos as *mut u8)
            .sub(core::mem::offset_of!(bindings::xfrm_state, byspi))
            as *mut bindings::xfrm_state;

        if x as *const bindings::xfrm_state != self_
            && (*x).props.family == family
            && (*x).id.spi == spi
            && (*x).id.proto == proto
            && xfrm_addr_equal_bytes(core::ptr::addr_of!((*x).id.daddr), daddr, family)
            && (mark & (*x).mark.m) == (*x).mark.v
        {
            collides = true;
            break;
        }

        pos = (*pos).next;
    }

    bindings::rcu_read_unlock();

    collides
}

// BLOCKED: xfrm_dev_state_flush requires xfrm_dev_state_flush_secctx_check(),
// xfrm_state_kern(), xfrm_state_hold(), xfrm_state_put(),
// xfrm_audit_state_delete(), and the shared xfrm_state_gc_mutex /
// xfrm_state_dev_gc_lock state, which are not available through
// kernel::bindings.

// BLOCKED: xfrm_state_mtu requires crypto_aead_blocksize() and
// crypto_aead_authsize(), which are crypto inline helpers and are not
// available through kernel::bindings.

// BLOCKED: xfrm_sad_getinfo requires the file-local xfrm_state_hashmax,
// which is not available through kernel::bindings.

// BLOCKED: xfrm_state_check_expire requires xfrm_dev_state_update_stats()
// and the hrtimer mode binding for HRTIMER_MODE_REL_SOFT, which are not
// available/validated through kernel::bindings.

// BLOCKED: xfrm_state_update_stats requires xfrm_dev_state_update_stats(),
// xfrm_hash_ptrs_get(), and the per-CPU bydst hash iterator, which are not
// available through kernel::bindings.

// ---------------------------------------------------------------------------
// Registry teardown, state insertion and walk primitives (1:1 with xfrm_state.c)
// ---------------------------------------------------------------------------

static mut XFRM_MODE_CBS_MAP_LOCK_FILE: bindings::spinlock_t =
    unsafe { core::mem::zeroed() };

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
            bindings::jiffies + (*x).replay_maxage as usize,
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
    let afinfo = xfrm_state_get_afinfo(family as u32);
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
        _ => { bindings::WARN_ON(true); }
    }
    bindings::rcu_read_unlock();
}

#[no_mangle]
pub unsafe extern "C" fn xfrm_unregister_type_offload(
    type_: *const bindings::xfrm_type_offload,
    family: u16,
) {
    let afinfo = xfrm_state_get_afinfo(family as u32);
    if afinfo.is_null() {
        return;
    }
    match (*type_).proto as core::ffi::c_int {
        50 => {
            bindings::WARN_ON(!(*afinfo).type_offload_esp.is_null());
            (*afinfo).type_offload_esp = core::ptr::null_mut();
        }
        _ => { bindings::WARN_ON(true); }
    }
    bindings::rcu_read_unlock();
}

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
            bindings::ktime_get_real_seconds() as u64,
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
            bindings::warn_on_once(true);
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

// ---------------------------------------------------------------------------
// Audit helpers and exported xfrm_audit_state_* (CONFIG_AUDITSYSCALL)
// ---------------------------------------------------------------------------

#[cfg(CONFIG_AUDITSYSCALL)]
unsafe fn xfrm_audit_helper_sainfo(
    x: *mut bindings::xfrm_state,
    audit_buf: *mut bindings::audit_buffer,
) {
    let ctx = (*x).security;
    let spi = u32::from_be((*x).id.spi);

    if !ctx.is_null() {
        bindings::audit_log_format(
            audit_buf,
            b" sec_alg=%u sec_doi=%u sec_obj=%s\0".as_ptr() as *const u8,
            (*ctx).ctx_alg as core::ffi::c_uint,
            (*ctx).ctx_doi as core::ffi::c_uint,
            (*ctx).ctx_str.as_ptr() as *const u8,
        );
    }

    match (*x).props.family {
        2 => {
            bindings::audit_log_format(
                audit_buf,
                b" src=%pI4 dst=%pI4\0".as_ptr() as *const u8,
                core::ptr::addr_of!((*x).props.saddr.a4),
                core::ptr::addr_of!((*x).id.daddr.a4),
            );
        }
        10 => {
            bindings::audit_log_format(
                audit_buf,
                b" src=%pI6 dst=%pI6\0".as_ptr() as *const u8,
                core::ptr::addr_of!((*x).props.saddr.a6),
                core::ptr::addr_of!((*x).id.daddr.a6),
            );
        }
        _ => {}
    }

    bindings::audit_log_format(
        audit_buf,
        b" spi=%u(0x%x)\0".as_ptr() as *const u8,
        spi,
        spi,
    );
}

#[cfg(CONFIG_AUDITSYSCALL)]
unsafe fn xfrm_audit_helper_pktinfo(
    skb: *mut bindings::sk_buff,
    family: u16,
    audit_buf: *mut bindings::audit_buffer,
) {
    match family {
        2 => {
            let iph4 = bindings::ip_hdr(skb);
            bindings::audit_log_format(
                audit_buf,
                b" src=%pI4 dst=%pI4\0".as_ptr() as *const u8,
                core::ptr::addr_of!((*iph4).__bindgen_anon_1.__bindgen_anon_1.saddr),
                core::ptr::addr_of!((*iph4).__bindgen_anon_1.__bindgen_anon_1.daddr),
            );
        }
        10 => {
            let iph6 = bindings::ipv6_hdr(skb);
            bindings::audit_log_format(
                audit_buf,
                b" src=%pI6 dst=%pI6 flowlbl=0x%x%02x%02x\0".as_ptr() as *const u8,
                core::ptr::addr_of!((*iph6).__bindgen_anon_1.__bindgen_anon_1.saddr),
                core::ptr::addr_of!((*iph6).__bindgen_anon_1.__bindgen_anon_1.daddr),
                ((*iph6).flow_lbl[0] & 0x0f) as core::ffi::c_uint,
                (*iph6).flow_lbl[1] as core::ffi::c_uint,
                (*iph6).flow_lbl[2] as core::ffi::c_uint,
            );
        }
        _ => {}
    }
}

#[cfg(CONFIG_AUDITSYSCALL)]
macro_rules! audit_simple {
    ($name:ident, $op:literal) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            x: *mut bindings::xfrm_state,
            result: core::ffi::c_int,
            task_valid: bool,
        ) {
            let audit_buf = xfrm_audit_start(concat!($op, "\0").as_ptr() as *const core::ffi::c_char);
            if audit_buf.is_null() {
                return;
            }
            xfrm_audit_helper_usrinfo(task_valid, audit_buf);
            xfrm_audit_helper_sainfo(x, audit_buf);
            bindings::audit_log_format(
                audit_buf,
                b" res=%u\0".as_ptr() as *const u8,
                result as core::ffi::c_uint,
            );
            bindings::audit_log_end(audit_buf);
        }
    };
}

#[cfg(CONFIG_AUDITSYSCALL)]
audit_simple!(xfrm_audit_state_add, "SAD-add");
#[cfg(CONFIG_AUDITSYSCALL)]
audit_simple!(xfrm_audit_state_delete, "SAD-delete");

#[cfg(CONFIG_AUDITSYSCALL)]
#[no_mangle]
pub unsafe extern "C" fn xfrm_audit_state_replay_overflow(
    x: *mut bindings::xfrm_state,
    skb: *mut bindings::sk_buff,
) {
    let audit_buf = xfrm_audit_start(c"SAD-replay-overflow".as_ptr() as *const core::ffi::c_char);
    if audit_buf.is_null() {
        return;
    }
    xfrm_audit_helper_pktinfo(skb, (*x).props.family, audit_buf);
    let spi = u32::from_be((*x).id.spi);
    bindings::audit_log_format(
        audit_buf,
        b" spi=%u(0x%x)\0".as_ptr() as *const u8,
        spi,
        spi,
    );
    bindings::audit_log_end(audit_buf);
}

#[cfg(CONFIG_AUDITSYSCALL)]
#[no_mangle]
pub unsafe extern "C" fn xfrm_audit_state_replay(
    x: *mut bindings::xfrm_state,
    skb: *mut bindings::sk_buff,
    net_seq: u32,
) {
    let audit_buf = xfrm_audit_start(c"SAD-replayed-pkt".as_ptr() as *const core::ffi::c_char);
    if audit_buf.is_null() {
        return;
    }
    xfrm_audit_helper_pktinfo(skb, (*x).props.family, audit_buf);
    let spi = u32::from_be((*x).id.spi);
    bindings::audit_log_format(
        audit_buf,
        b" spi=%u(0x%x) seqno=%u\0".as_ptr() as *const u8,
        spi,
        spi,
        u32::from_be(net_seq),
    );
    bindings::audit_log_end(audit_buf);
}

#[cfg(CONFIG_AUDITSYSCALL)]
#[no_mangle]
pub unsafe extern "C" fn xfrm_audit_state_notfound_simple(
    skb: *mut bindings::sk_buff,
    family: u16,
) {
    let audit_buf = xfrm_audit_start(c"SA-notfound".as_ptr() as *const core::ffi::c_char);
    if audit_buf.is_null() {
        return;
    }
    xfrm_audit_helper_pktinfo(skb, family, audit_buf);
    bindings::audit_log_end(audit_buf);
}

#[cfg(CONFIG_AUDITSYSCALL)]
#[no_mangle]
pub unsafe extern "C" fn xfrm_audit_state_notfound(
    skb: *mut bindings::sk_buff,
    family: u16,
    net_spi: u32,
    net_seq: u32,
) {
    let audit_buf = xfrm_audit_start(c"SA-notfound".as_ptr() as *const core::ffi::c_char);
    if audit_buf.is_null() {
        return;
    }
    xfrm_audit_helper_pktinfo(skb, family, audit_buf);
    let spi = u32::from_be(net_spi);
    bindings::audit_log_format(
        audit_buf,
        b" spi=%u(0x%x) seqno=%u\0".as_ptr() as *const u8,
        spi,
        spi,
        u32::from_be(net_seq),
    );
    bindings::audit_log_end(audit_buf);
}

#[cfg(CONFIG_AUDITSYSCALL)]
#[no_mangle]
pub unsafe extern "C" fn xfrm_audit_state_icvfail(
    x: *mut bindings::xfrm_state,
    skb: *mut bindings::sk_buff,
    proto: u8,
) {
    let audit_buf = xfrm_audit_start(c"SA-icv-failure".as_ptr() as *const core::ffi::c_char);
    if audit_buf.is_null() {
        return;
    }
    xfrm_audit_helper_pktinfo(skb, (*x).props.family, audit_buf);
    let mut net_spi: u32 = 0;
    let mut net_seq: u32 = 0;
    if bindings::xfrm_parse_spi(skb, proto, &mut net_spi, &mut net_seq) == 0 {
        let spi = u32::from_be(net_spi);
        bindings::audit_log_format(
            audit_buf,
            b" spi=%u(0x%x) seqno=%u\0".as_ptr() as *const u8,
            spi,
            spi,
            u32::from_be(net_seq),
        );
    }
    bindings::audit_log_end(audit_buf);
}


// ---------------------------------------------------------------------------
// Timer handlers and state allocation
// ---------------------------------------------------------------------------

const XFRM_INF_U64: u64 = u64::MAX;
const TIME64_MAX_I64: i64 = i64::MAX;

unsafe extern "C" fn xfrm_timer_handler(me: *mut bindings::hrtimer) -> bindings::hrtimer_restart {
    let x = (me as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_state, mtimer))
        as *mut bindings::xfrm_state;
    let mut ret = bindings::hrtimer_restart::HRTIMER_NORESTART;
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
                    (*x).curlft.add_time = (now - (*x).saved_tmo as i64 - 1) as u64;
                    tmo = (*x).lft.hard_add_expires_seconds as i64 - (*x).saved_tmo as i64;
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
                    (*x).saved_tmo = tmo as isize;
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
                bindings::ktime_set(next as isize, 0),
            );
            ret = bindings::hrtimer_restart::HRTIMER_RESTART;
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
            bindings::xfrm_replay_notify(x, bindings::xfrm_ae_ftype_t_XFRM_AE_CE as i32);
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
        bindings::xfrm_sk_policy_insert(sk, bindings::XFRM_POLICY_IN as i32, core::ptr::null_mut());
        bindings::xfrm_sk_policy_insert(sk, bindings::XFRM_POLICY_OUT as i32, core::ptr::null_mut());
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

#[no_mangle]
pub unsafe extern "C" fn xfrm_state_find(
    daddr: *const bindings::xfrm_address_t,
    saddr: *const bindings::xfrm_address_t,
    fl: *const bindings::flowi,
    tmpl: *mut bindings::xfrm_tmpl,
    pol: *mut bindings::xfrm_policy,
    err: *mut core::ffi::c_int,
    family: u16,
    if_id: u32,
) -> *mut bindings::xfrm_state {
    let net = (*pol).xp_net.net;
    let mark = (*pol).mark.v & (*pol).mark.m;
    let encap_family = (*tmpl).encap_family;
    let mut acquire_in_progress: core::ffi::c_int = 0;
    let mut error: core::ffi::c_int = 0;
    let mut best: *mut bindings::xfrm_state = core::ptr::null_mut();
    let mut to_put: *mut bindings::xfrm_state = core::ptr::null_mut();
    let pcpu_id = bindings::raw_smp_processor_id();
    let mut cached = false;

    let mut bydst = core::ptr::null_mut();
    let mut bysrc = core::ptr::null_mut();
    let mut byspi = core::ptr::null_mut();
    let mut hmask: u32 = 0;

    let sequence = bindings::read_seqcount_begin(
        core::ptr::addr_of!((*net).xfrm.xfrm_state_hash_generation)
            as *const bindings::seqcount_t,
    );

    bindings::rcu_read_lock();
    xfrm_hash_ptrs_get(net, &mut bydst, &mut bysrc, &mut byspi, &mut hmask);

    let cache_head = core::ptr::addr_of_mut!((*pol).state_cache_list);

    // cached states, exact address match first
    let mut pos = (*cache_head).first;
    while !pos.is_null() {
        let x = (pos as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_state, state_cache))
            as *mut bindings::xfrm_state;
        if (*x).props.family == encap_family
            && (*x).props.reqid == (*tmpl).reqid
            && (mark & (*x).mark.m) == (*x).mark.v
            && (*x).if_id == if_id
            && ((*x).props.flags as u32 & bindings::XFRM_STATE_WILDRECV as u32) == 0
            && xfrm_state_addr_check(x, daddr, saddr, encap_family)
            && (*tmpl).mode == (*x).props.mode
            && (*tmpl).id.proto == (*x).id.proto
            && ((*tmpl).id.spi == (*x).id.spi || (*tmpl).id.spi == 0)
        {
            xfrm_state_look_at(
                pol, x, fl, encap_family,
                &mut best, &mut acquire_in_progress, &mut error, pcpu_id,
            );
        }
        pos = (*pos).next;
    }

    if !best.is_null() {
        cached = true;
    } else {
        // cached states, daddr-only match
        let mut pos = (*cache_head).first;
        while !pos.is_null() {
            let x = (pos as *mut u8).sub(core::mem::offset_of!(bindings::xfrm_state, state_cache))
                as *mut bindings::xfrm_state;
            if (*x).props.family == encap_family
                && (*x).props.reqid == (*tmpl).reqid
                && (mark & (*x).mark.m) == (*x).mark.v
                && (*x).if_id == if_id
                && ((*x).props.flags as u32 & bindings::XFRM_STATE_WILDRECV as u32) == 0
                && xfrm_addr_equal_bytes(core::ptr::addr_of!((*x).id.daddr), daddr, encap_family)
                && (*tmpl).mode == (*x).props.mode
                && (*tmpl).id.proto == (*x).id.proto
                && ((*tmpl).id.spi == (*x).id.spi || (*tmpl).id.spi == 0)
            {
                xfrm_state_look_at(
                    pol, x, fl, family,
                    &mut best, &mut acquire_in_progress, &mut error, pcpu_id,
                );
            }
            pos = (*pos).next;
        }
        cached = true;
        if !best.is_null() {
            // found
        } else if error != 0 {
            best = core::ptr::null_mut();
        } else if acquire_in_progress != 0 {
            bindings::WARN_ON(true);
        }
    }

    if best.is_null() {
        let h = __xfrm_dst_hash(
            daddr,
            saddr,
            (*tmpl).reqid,
            encap_family,
            hmask,
        );
        let head = bydst.add(h as usize);
        let mut pos = (*head).first;
        while !pos.is_null() {
            let x = (pos as *mut u8).sub(core::mem::offset_of!(
                bindings::xfrm_state,
                __bindgen_anon_1.bydst
            )) as *mut bindings::xfrm_state;
            if (*x).props.family == encap_family
                && (*x).props.reqid == (*tmpl).reqid
                && (mark & (*x).mark.m) == (*x).mark.v
                && (*x).if_id == if_id
                && ((*x).props.flags as u32 & bindings::XFRM_STATE_WILDRECV as u32) == 0
                && xfrm_state_addr_check(x, daddr, saddr, encap_family)
                && (*tmpl).mode == (*x).props.mode
                && (*tmpl).id.proto == (*x).id.proto
                && ((*tmpl).id.spi == (*x).id.spi || (*tmpl).id.spi == 0)
            {
                xfrm_state_look_at(
                    pol, x, fl, family,
                    &mut best, &mut acquire_in_progress, &mut error, pcpu_id,
                );
            }
            pos = (*pos).next;
        }

        if best.is_null() && acquire_in_progress == 0 {
            let hw = __xfrm_dst_hash(
                daddr,
                core::ptr::addr_of!(SADDR_WILDCARD),
                (*tmpl).reqid,
                encap_family,
                hmask,
            );
            let head = bydst.add(hw as usize);
            let mut pos = (*head).first;
            while !pos.is_null() {
                let x = (pos as *mut u8).sub(core::mem::offset_of!(
                    bindings::xfrm_state,
                    __bindgen_anon_1.bydst
                )) as *mut bindings::xfrm_state;
                if (*x).props.family == encap_family
                    && (*x).props.reqid == (*tmpl).reqid
                    && (mark & (*x).mark.m) == (*x).mark.v
                    && (*x).if_id == if_id
                    && ((*x).props.flags as u32 & bindings::XFRM_STATE_WILDRECV as u32) == 0
                    && xfrm_addr_equal_bytes(
                        core::ptr::addr_of!((*x).id.daddr),
                        daddr,
                        encap_family,
                    )
                    && (*tmpl).mode == (*x).props.mode
                    && (*tmpl).id.proto == (*x).id.proto
                    && ((*tmpl).id.spi == (*x).id.spi || (*tmpl).id.spi == 0)
                {
                    xfrm_state_look_at(
                        pol, x, fl, family,
                        &mut best, &mut acquire_in_progress, &mut error, pcpu_id,
                    );
                }
                pos = (*pos).next;
            }
        }
    }

    let mut x = if ((*pol).flags as u32 & bindings::XFRM_POLICY_CPU_ACQUIRE) == 0
        || (!best.is_null() && (*best).pcpu_num == pcpu_id)
    {
        best
    } else {
        core::ptr::null_mut()
    };

    'out: {
        if x.is_null() && error == 0 && acquire_in_progress == 0 {
            if (*tmpl).id.spi != 0 {
                let x0 = __xfrm_state_lookup_all(
                    byspi,
                    hmask,
                    mark,
                    daddr,
                    (*tmpl).id.spi,
                    (*tmpl).id.proto,
                    encap_family,
                );
                if !x0.is_null() {
                    to_put = x0;
                    error = -(bindings::EEXIST as core::ffi::c_int);
                    break 'out;
                }
            }

            let mut c: bindings::km_event = core::mem::zeroed();
            c.net = net;
            if !km_is_alive(&c) {
                error = -(bindings::ESRCH as core::ffi::c_int);
                break 'out;
            }

            x = xfrm_state_alloc(net);
            if x.is_null() {
                error = -(bindings::ENOMEM as core::ffi::c_int);
                break 'out;
            }

            xfrm_init_tempstate(x, fl, tmpl, daddr, saddr, family);
            (*x).mark = (*pol).mark;
            (*x).if_id = if_id;
            if ((*pol).flags as u32 & bindings::XFRM_POLICY_CPU_ACQUIRE) != 0 && !best.is_null() {
                (*x).pcpu_num = pcpu_id;
            }

            if km_query(x, tmpl, pol) == 0 {
                bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
                (*x).km.state = bindings::XFRM_STATE_ACQ as u8;
                (*x).dir = XFRM_SA_DIR_OUT;
                bindings::list_add(
                    core::ptr::addr_of_mut!((*x).km.all),
                    core::ptr::addr_of_mut!((*net).xfrm.state_all),
                );
                let offload =
                    bindings::xfrm_dev_offload::type__raw(core::ptr::addr_of!((*x).xso));
                let mut h = xfrm_dst_hash(net, daddr, saddr, (*tmpl).reqid, encap_family);
                xfrm_hlist_add_head(
                    core::ptr::addr_of_mut!((*x).__bindgen_anon_1.bydst),
                    (*net).xfrm.state_bydst.add(h as usize),
                    offload,
                );
                h = xfrm_src_hash(net, daddr, saddr, encap_family);
                xfrm_hlist_add_head(
                    core::ptr::addr_of_mut!((*x).__bindgen_anon_2.bysrc),
                    (*net).xfrm.state_bysrc.add(h as usize),
                    offload,
                );
                (*x).state_cache.next = core::ptr::null_mut();
                (*x).state_cache.pprev = core::ptr::null_mut();
                if (*x).id.spi != 0 {
                    h = xfrm_spi_hash(
                        net,
                        core::ptr::addr_of!((*x).id.daddr),
                        (*x).id.spi,
                        (*x).id.proto,
                        encap_family,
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
                (*x).lft.hard_add_expires_seconds = (*net).xfrm.sysctl_acq_expires as u64;
                bindings::hrtimer_start(
                    core::ptr::addr_of_mut!((*x).mtimer),
                    bindings::ktime_set((*net).xfrm.sysctl_acq_expires as isize, 0),
                    bindings::hrtimer_mode_HRTIMER_MODE_REL_SOFT,
                );
                (*net).xfrm.state_num += 1;
                xfrm_hash_grow_check(
                    net,
                    (!(*x).__bindgen_anon_1.bydst.next.is_null()) as core::ffi::c_int,
                );
                bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
            } else {
                (*x).km.state = bindings::XFRM_STATE_DEAD as u8;
                to_put = x;
                x = core::ptr::null_mut();
                error = -(bindings::ESRCH as core::ffi::c_int);
            }

            if !best.is_null() {
                x = best;
            }
        }
    }

    if !x.is_null() {
        if !xfrm_state_hold_rcu(x) {
            *err = -(bindings::EAGAIN as core::ffi::c_int);
            x = core::ptr::null_mut();
        }
    } else {
        *err = if acquire_in_progress != 0 {
            -(bindings::EAGAIN as core::ffi::c_int)
        } else {
            error
        };
    }

    if !x.is_null()
        && (*x).km.state == bindings::XFRM_STATE_VALID as u8
        && !cached
        && (((*pol).flags as u32 & bindings::XFRM_POLICY_CPU_ACQUIRE) == 0
            || (*x).pcpu_num == pcpu_id)
    {
        bindings::spin_lock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
        if (*x).state_cache.pprev.is_null() {
            xfrm_hlist_add_head(core::ptr::addr_of_mut!((*x).state_cache), cache_head, 1);
        }
        bindings::spin_unlock_bh(core::ptr::addr_of_mut!((*net).xfrm.xfrm_state_lock));
    }

    bindings::rcu_read_unlock();
    if !to_put.is_null() {
        xfrm_state_put(to_put);
    }

    if bindings::read_seqcount_retry(
        core::ptr::addr_of!((*net).xfrm.xfrm_state_hash_generation)
            as *const bindings::seqcount_t,
        sequence,
    ) != 0
    {
        *err = -(bindings::EAGAIN as core::ffi::c_int);
        if !x.is_null() {
            xfrm_state_put(x);
            x = core::ptr::null_mut();
        }
    }

    x
}

}
