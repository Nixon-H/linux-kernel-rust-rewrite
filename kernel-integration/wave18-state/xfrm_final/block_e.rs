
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
                core::ptr::addr_of!((*iph4).saddr),
                core::ptr::addr_of!((*iph4).daddr),
            );
        }
        10 => {
            let iph6 = bindings::ipv6_hdr(skb);
            bindings::audit_log_format(
                audit_buf,
                b" src=%pI6 dst=%pI6 flowlbl=0x%x%02x%02x\0".as_ptr() as *const u8,
                core::ptr::addr_of!((*iph6).saddr),
                core::ptr::addr_of!((*iph6).daddr),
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
