// SPDX-License-Identifier: GPL-2.0+
//! kernel/rcu/rcu_segcblist.c — exact Rust transcription.
//!
//! RCU segmented callback lists, function definitions.
//! Copyright IBM Corporation, 2017. Authors: Paul E. McKenney
//! (upstream attribution preserved).
//!
//! Config-verified compositions for this build:
//! - CONFIG_RCU_NOCB_CPU unset: ->len and ->seglen[] are plain
//!   WRITE_ONCE/READ_ONCE accesses, and rcu_segcblist_add_len() is the
//!   smp_mb/write/smp_mb composition. smp_mb is the x86 locked compose
//!   `lock addl $0,-4(%rsp)`.
//! - CONFIG_BUG unset: WARN_ON_ONCE() conditions survive purely as
//!   condition-value volatile loads with no output (object-verified:
//!   rcu_segcblist_disable performs the head/len reads then proceeds).
//! - SEGCBLIST_ENABLED = BIT(0). RCU_GET_STATE_NOT_TRACKED = 2
//!   (object-verified immediate in srcu_segcblist_accelerate).
//! - Object-verified layout: head@0 tails[4]@8 gp_seq[4]@0x28 len@0x68
//!   seglen[4]@0x70 flags@0x90 (u8); gp_seq strides 0x10.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings::{callback_head, rcu_cblist, rcu_gp_seq, rcu_segcblist};
use kernel::ffi::{c_int, c_long, c_ulong};

const RCU_DONE_TAIL: c_int = 0;
const RCU_WAIT_TAIL: c_int = 1;
const RCU_NEXT_READY_TAIL: c_int = 2;
const RCU_NEXT_TAIL: c_int = 3;
const RCU_CBLIST_NSEGS: c_int = 4;

const SEGCBLIST_ENABLED: u8 = 1;
const RCU_GET_STATE_NOT_TRACKED: c_ulong = 2;

unsafe extern "C" {
    fn lockdep_assert_cpus_held();
    fn poll_state_synchronize_rcu_full(gsp: *mut rcu_gp_seq) -> bool;
}

/// ULONG_CMP_LT(a, b) — (ULONG_MAX / 2 < (a) - (b)) with wrapping math.
#[inline(always)]
fn ulong_cmp_lt(a: c_ulong, b: c_ulong) -> bool {
    (c_ulong::MAX / 2) < a.wrapping_sub(b)
}

/// smp_mb() — x86-64 locked compose.
#[inline(always)]
unsafe fn smp_mb() {
    unsafe {
        core::arch::asm!(
            "lock addl $0, -4(%rsp)",
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
}

// Volatile field helpers reproducing WRITE_ONCE/READ_ONCE.  The layout
// offsets come from the bindings struct, accessed through raw pointers so
// each access is exactly one volatile load or store.

#[inline(always)]
unsafe fn rd_head(r: *mut rcu_segcblist) -> *mut callback_head {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*r).head)) }
}

#[inline(always)]
unsafe fn wr_head(r: *mut rcu_segcblist, v: *mut callback_head) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*r).head), v) }
}

#[inline(always)]
unsafe fn rd_tail(r: *mut rcu_segcblist, seg: c_int) -> *mut *mut callback_head {
    unsafe {
        core::ptr::read_volatile(
            core::ptr::addr_of_mut!((*r).tails).cast::<*mut *mut callback_head>().add(seg as usize),
        )
    }
}

#[inline(always)]
unsafe fn wr_tail(r: *mut rcu_segcblist, seg: c_int, v: *mut *mut callback_head) {
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*r).tails).cast::<*mut *mut callback_head>().add(seg as usize),
            v,
        )
    }
}

#[inline(always)]
unsafe fn rd_seglen(r: *mut rcu_segcblist, seg: c_int) -> c_long {
    unsafe {
        core::ptr::read_volatile(
            core::ptr::addr_of_mut!((*r).seglen).cast::<c_long>().add(seg as usize),
        )
    }
}

#[inline(always)]
unsafe fn wr_seglen(r: *mut rcu_segcblist, seg: c_int, v: c_long) {
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*r).seglen).cast::<c_long>().add(seg as usize),
            v,
        )
    }
}

#[inline(always)]
unsafe fn rd_len(r: *mut rcu_segcblist) -> c_long {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*r).len)) }
}

#[inline(always)]
unsafe fn wr_len(r: *mut rcu_segcblist, v: c_long) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*r).len), v) }
}

#[inline(always)]
unsafe fn rd_gpseq(r: *mut rcu_segcblist, seg: c_int) -> rcu_gp_seq {
    unsafe {
        core::ptr::read_volatile(
            core::ptr::addr_of!((*r).gp_seq).cast::<rcu_gp_seq>().add(seg as usize),
        )
    }
}

#[inline(always)]
unsafe fn wr_gpseq(r: *mut rcu_segcblist, seg: c_int, v: rcu_gp_seq) {
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*r).gp_seq).cast::<rcu_gp_seq>().add(seg as usize),
            v,
        )
    }
}

#[inline(always)]
unsafe fn rd_flags(r: *mut rcu_segcblist) -> u8 {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*r).flags)) }
}

#[inline(always)]
unsafe fn wr_flags(r: *mut rcu_segcblist, v: u8) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*r).flags), v) }
}

// ---------------------------------------------------------------------------
// Header-inline compositions from rcu_segcblist.h
// ---------------------------------------------------------------------------

/// rcu_segcblist_empty().
#[inline(always)]
unsafe fn segcblist_empty(rsclp: *mut rcu_segcblist) -> bool {
    unsafe { rd_head(rsclp).is_null() }
}

/// rcu_segcblist_n_cbs() — plain READ_ONCE with NOCB off.
#[inline(always)]
unsafe fn segcblist_n_cbs(rsclp: *mut rcu_segcblist) -> c_long {
    unsafe { rd_len(rsclp) }
}

/// rcu_segcblist_set_flags().
#[inline(always)]
unsafe fn segcblist_set_flags(rsclp: *mut rcu_segcblist, flags: u8) {
    unsafe {
        let v = rd_flags(rsclp) | flags;
        wr_flags(rsclp, v);
    }
}

/// rcu_segcblist_clear_flags().
#[inline(always)]
unsafe fn segcblist_clear_flags(rsclp: *mut rcu_segcblist, flags: u8) {
    unsafe {
        let v = rd_flags(rsclp) & !flags;
        wr_flags(rsclp, v);
    }
}

/// rcu_segcblist_test_flags().
#[inline(always)]
unsafe fn segcblist_test_flags(rsclp: *mut rcu_segcblist, flags: u8) -> bool {
    unsafe { rd_flags(rsclp) & flags != 0 }
}

/// rcu_segcblist_is_enabled().
#[inline(always)]
unsafe fn segcblist_is_enabled(rsclp: *mut rcu_segcblist) -> bool {
    unsafe { segcblist_test_flags(rsclp, SEGCBLIST_ENABLED) }
}

/// rcu_segcblist_restempty() — double volatile chase.
#[inline(always)]
unsafe fn segcblist_restempty(rsclp: *mut rcu_segcblist, seg: c_int) -> bool {
    unsafe {
        let tailp = rd_tail(rsclp, seg);
        core::ptr::read_volatile(tailp).is_null()
    }
}

/// rcu_segcblist_segempty().
#[inline(always)]
unsafe fn segcblist_segempty(rsclp: *mut rcu_segcblist, seg: c_int) -> bool {
    unsafe {
        if seg == RCU_DONE_TAIL {
            core::ptr::addr_of_mut!((*rsclp).head) == rd_tail(rsclp, RCU_DONE_TAIL)
        } else {
            rd_tail(rsclp, seg.wrapping_sub(1)) == rd_tail(rsclp, seg)
        }
    }
}

// ---------------------------------------------------------------------------
// Simple callback lists
// ---------------------------------------------------------------------------

/// Initialize simple callback list.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_cblist_init(rclp: *mut rcu_cblist) {
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).head), core::ptr::null_mut());
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*rclp).tail),
            core::ptr::addr_of_mut!((*rclp).head),
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).len), 0);
    }
}

/// Enqueue an rcu_head structure onto the specified callback list.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_cblist_enqueue(rclp: *mut rcu_cblist, rhp: *mut callback_head) {
    unsafe {
        let tail = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).tail));
        core::ptr::write_volatile(tail, rhp);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*rclp).tail),
            core::ptr::addr_of_mut!((*rhp).next),
        );
        let len = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).len));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).len), len.wrapping_add(1));
    }
}

/// Flush the second rcu_cblist structure onto the first one.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_cblist_flush_enqueue(
    drclp: *mut rcu_cblist,
    srclp: *mut rcu_cblist,
    rhp: *mut callback_head,
) {
    unsafe {
        let sh = core::ptr::read_volatile(core::ptr::addr_of!((*srclp).head));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*drclp).head), sh);
        if !sh.is_null() {
            let st = core::ptr::read_volatile(core::ptr::addr_of!((*srclp).tail));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*drclp).tail), st);
        } else {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*drclp).tail),
                core::ptr::addr_of_mut!((*drclp).head),
            );
        }
        let slen = core::ptr::read_volatile(core::ptr::addr_of!((*srclp).len));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*drclp).len), slen);
        if rhp.is_null() {
            rcu_cblist_init(srclp);
        } else {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*rhp).next), core::ptr::null_mut());
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*srclp).head), rhp);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*srclp).tail),
                core::ptr::addr_of_mut!((*rhp).next),
            );
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*srclp).len), 1);
        }
    }
}

/// Dequeue the oldest rcu_head structure from the specified callback list.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_cblist_dequeue(rclp: *mut rcu_cblist) -> *mut callback_head {
    unsafe {
        let rhp = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).head));
        if rhp.is_null() {
            return core::ptr::null_mut();
        }
        let len = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).len));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).len), len.wrapping_sub(1));
        let next = core::ptr::read_volatile(core::ptr::addr_of!((*rhp).next));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).head), next);
        if next.is_null() {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*rclp).tail),
                core::ptr::addr_of_mut!((*rclp).head),
            );
        }
        rhp
    }
}

// ---------------------------------------------------------------------------
// Segment length helpers
// ---------------------------------------------------------------------------

/// rcu_segcblist_set_len() — plain WRITE_ONCE with NOCB off.
#[inline(always)]
unsafe fn segcblist_set_len(rsclp: *mut rcu_segcblist, v: c_long) {
    unsafe { wr_len(rsclp, v) }
}

/// Get the length of a segment of the rcu_segcblist structure.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_get_seglen(rsclp: *mut rcu_segcblist, seg: c_int) -> c_long {
    unsafe { rd_seglen(rsclp, seg) }
}

/// Return number of callbacks in segmented callback list by summing seglen.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_n_segment_cbs(rsclp: *mut rcu_segcblist) -> c_long {
    unsafe {
        let mut len: c_long = 0;
        let mut i = RCU_DONE_TAIL;
        while i < RCU_CBLIST_NSEGS {
            len = len.wrapping_add(rcu_segcblist_get_seglen(rsclp, i));
            i = i.wrapping_add(1);
        }
        len
    }
}

/// rcu_segcblist_set_seglen().
#[inline(always)]
unsafe fn segcblist_set_seglen(rsclp: *mut rcu_segcblist, seg: c_int, v: c_long) {
    unsafe { wr_seglen(rsclp, seg, v) }
}

/// rcu_segcblist_add_seglen() — WRITE_ONCE of the sum of two separate
/// volatile reads of the same field.
#[inline(always)]
unsafe fn segcblist_add_seglen(rsclp: *mut rcu_segcblist, seg: c_int, v: c_long) {
    unsafe {
        let cur = rd_seglen(rsclp, seg);
        wr_seglen(rsclp, seg, cur.wrapping_add(v));
    }
}

/// Move from's segment length to to's segment (upstream static).
unsafe fn rcu_segcblist_move_seglen_impl(rsclp: *mut rcu_segcblist, from: c_int, to: c_int) {
    unsafe {
        if from == to {
            return;
        }
        let len = rcu_segcblist_get_seglen(rsclp, from);
        if len == 0 {
            return;
        }
        segcblist_add_seglen(rsclp, to, len);
        segcblist_set_seglen(rsclp, from, 0);
    }
}

/// rcu_segcblist_inc_seglen().
#[inline(always)]
unsafe fn segcblist_inc_seglen(rsclp: *mut rcu_segcblist, seg: c_int) {
    unsafe { segcblist_add_seglen(rsclp, seg, 1) }
}

/// Increase the numeric length of an rcu_segcblist structure by the
/// specified amount, fully ordered on both sides (see upstream header
/// comment for the rcu_barrier() ordering argument).
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_add_len(rsclp: *mut rcu_segcblist, v: c_long) {
    unsafe {
        smp_mb();
        let cur = rd_len(rsclp);
        wr_len(rsclp, cur.wrapping_add(v));
        smp_mb();
    }
}

/// Increase the numeric length of an rcu_segcblist structure by one.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_inc_len(rsclp: *mut rcu_segcblist) {
    unsafe { rcu_segcblist_add_len(rsclp, 1) }
}

/// Initialize an rcu_segcblist structure.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_init(rsclp: *mut rcu_segcblist) {
    unsafe {
        wr_head(rsclp, core::ptr::null_mut());
        let mut i = 0;
        while i < RCU_CBLIST_NSEGS {
            wr_tail(rsclp, i, core::ptr::addr_of_mut!((*rsclp).head));
            segcblist_set_seglen(rsclp, i, 0);
            i = i.wrapping_add(1);
        }
        segcblist_set_len(rsclp, 0);
        segcblist_set_flags(rsclp, SEGCBLIST_ENABLED);
    }
}

/// Disable the specified rcu_segcblist structure.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_disable(rsclp: *mut rcu_segcblist) {
    unsafe {
        // WARN_ON_ONCE conditions — pure volatile loads, no output.
        let _w1 = !segcblist_empty(rsclp);
        let _w2 = segcblist_n_cbs(rsclp);
        segcblist_clear_flags(rsclp, SEGCBLIST_ENABLED);
    }
}

/// Does the specified rcu_segcblist structure contain callbacks that are
/// ready to be invoked?
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_ready_cbs(rsclp: *mut rcu_segcblist) -> bool {
    unsafe {
        segcblist_is_enabled(rsclp)
            && core::ptr::addr_of_mut!((*rsclp).head) != rd_tail(rsclp, RCU_DONE_TAIL)
    }
}

/// Does the specified rcu_segcblist structure contain callbacks that are
/// still pending?
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_pend_cbs(rsclp: *mut rcu_segcblist) -> bool {
    unsafe { segcblist_is_enabled(rsclp) && !segcblist_restempty(rsclp, RCU_DONE_TAIL) }
}

/// Return a pointer to the first callback in the specified rcu_segcblist
/// structure.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_first_cb(rsclp: *mut rcu_segcblist) -> *mut callback_head {
    unsafe {
        if segcblist_is_enabled(rsclp) {
            return core::ptr::read_volatile(core::ptr::addr_of!((*rsclp).head));
        }
        core::ptr::null_mut()
    }
}

/// Return a pointer to the first pending callback in the specified
/// rcu_segcblist structure.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_first_pend_cb(
    rsclp: *mut rcu_segcblist,
) -> *mut callback_head {
    unsafe {
        if segcblist_is_enabled(rsclp) {
            return core::ptr::read_volatile(rd_tail(rsclp, RCU_DONE_TAIL));
        }
        core::ptr::null_mut()
    }
}

/// Return false if there are no CBs awaiting grace periods, otherwise return
/// true and store the nearest waited-upon grace period state into *gsp.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_nextgp(rsclp: *mut rcu_segcblist, gsp: *mut rcu_gp_seq) -> bool {
    unsafe {
        if !rcu_segcblist_pend_cbs(rsclp) {
            return false;
        }
        let gs = rd_gpseq(rsclp, RCU_WAIT_TAIL);
        core::ptr::write_volatile(gsp, gs);
        true
    }
}

/// Enqueue the specified callback onto the specified rcu_segcblist
/// structure, updating accounting as needed.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_enqueue(rsclp: *mut rcu_segcblist, rhp: *mut callback_head) {
    unsafe {
        rcu_segcblist_inc_len(rsclp);
        segcblist_inc_seglen(rsclp, RCU_NEXT_TAIL);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rhp).next), core::ptr::null_mut());
        let slot = rd_tail(rsclp, RCU_NEXT_TAIL);
        core::ptr::write_volatile(slot, rhp);
        wr_tail(rsclp, RCU_NEXT_TAIL, core::ptr::addr_of_mut!((*rhp).next));
    }
}

/// Entrain the specified callback onto the end of the last non-empty
/// segment.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_entrain(rsclp: *mut rcu_segcblist, rhp: *mut callback_head) -> bool {
    unsafe {
        if segcblist_n_cbs(rsclp) == 0 {
            return false;
        }
        rcu_segcblist_inc_len(rsclp);
        smp_mb();
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rhp).next), core::ptr::null_mut());
        let mut i = RCU_NEXT_TAIL;
        while i > RCU_DONE_TAIL {
            if !segcblist_segempty(rsclp, i) {
                break;
            }
            i = i.wrapping_sub(1);
        }
        segcblist_inc_seglen(rsclp, i);
        let slot = rd_tail(rsclp, i);
        core::ptr::write_volatile(slot, rhp);
        while i <= RCU_NEXT_TAIL {
            wr_tail(rsclp, i, core::ptr::addr_of_mut!((*rhp).next));
            i = i.wrapping_add(1);
        }
        true
    }
}

/// Extract only those callbacks ready to be invoked from the specified
/// rcu_segcblist structure.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_extract_done_cbs(rsclp: *mut rcu_segcblist, rclp: *mut rcu_cblist) {
    unsafe {
        if !rcu_segcblist_ready_cbs(rsclp) {
            return; // Nothing to do.
        }
        let seglen = rcu_segcblist_get_seglen(rsclp, RCU_DONE_TAIL);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).len), seglen);
        let rh = core::ptr::read_volatile(core::ptr::addr_of!((*rsclp).head));
        let rtail = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).tail));
        core::ptr::write_volatile(rtail, rh);
        let first_pend = core::ptr::read_volatile(rd_tail(rsclp, RCU_DONE_TAIL));
        wr_head(rsclp, first_pend);
        core::ptr::write_volatile(rd_tail(rsclp, RCU_DONE_TAIL), core::ptr::null_mut());
        let dt = rd_tail(rsclp, RCU_DONE_TAIL);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).tail), dt);
        let mut i = RCU_CBLIST_NSEGS - 1;
        while i >= RCU_DONE_TAIL {
            if rd_tail(rsclp, i) == rd_tail(rsclp, RCU_DONE_TAIL) {
                wr_tail(rsclp, i, core::ptr::addr_of_mut!((*rsclp).head));
            }
            i = i.wrapping_sub(1);
        }
        segcblist_set_seglen(rsclp, RCU_DONE_TAIL, 0);
    }
}

/// Extract only those callbacks still pending from the specified
/// rcu_segcblist structure.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_extract_pend_cbs(rsclp: *mut rcu_segcblist, rclp: *mut rcu_cblist) {
    unsafe {
        if !rcu_segcblist_pend_cbs(rsclp) {
            return; // Nothing to do.
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).len), 0);
        let first_pend = core::ptr::read_volatile(rd_tail(rsclp, RCU_DONE_TAIL));
        let rtail = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).tail));
        core::ptr::write_volatile(rtail, first_pend);
        let nt = rd_tail(rsclp, RCU_NEXT_TAIL);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).tail), nt);
        core::ptr::write_volatile(rd_tail(rsclp, RCU_DONE_TAIL), core::ptr::null_mut());
        let mut i = RCU_DONE_TAIL + 1;
        while i < RCU_CBLIST_NSEGS {
            let gl = rcu_segcblist_get_seglen(rsclp, i);
            let cur = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).len));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).len), cur.wrapping_add(gl));
            let dt = rd_tail(rsclp, RCU_DONE_TAIL);
            wr_tail(rsclp, i, dt);
            segcblist_set_seglen(rsclp, i, 0);
            i = i.wrapping_add(1);
        }
    }
}

/// Insert counts from the specified rcu_cblist structure into the specified
/// rcu_segcblist structure.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_insert_count(rsclp: *mut rcu_segcblist, rclp: *mut rcu_cblist) {
    unsafe {
        let l = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).len));
        rcu_segcblist_add_len(rsclp, l);
    }
}

/// Move callbacks from the specified rcu_cblist to the beginning of the
/// done-callbacks segment of the specified rcu_segcblist.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_insert_done_cbs(rsclp: *mut rcu_segcblist, rclp: *mut rcu_cblist) {
    unsafe {
        let rhead = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).head));
        if rhead.is_null() {
            return; // No callbacks to move.
        }
        let rl = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).len));
        segcblist_add_seglen(rsclp, RCU_DONE_TAIL, rl);
        let sh = core::ptr::read_volatile(core::ptr::addr_of!((*rsclp).head));
        let rtail = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).tail));
        core::ptr::write_volatile(rtail, sh);
        wr_head(rsclp, rhead);
        let mut i = RCU_DONE_TAIL;
        while i < RCU_CBLIST_NSEGS {
            if core::ptr::addr_of_mut!((*rsclp).head) == rd_tail(rsclp, i) {
                let rt2 = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).tail));
                wr_tail(rsclp, i, rt2);
            } else {
                break;
            }
            i = i.wrapping_add(1);
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rclp).head), core::ptr::null_mut());
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*rclp).tail),
            core::ptr::addr_of_mut!((*rclp).head),
        );
    }
}

/// Move callbacks from the specified rcu_cblist to the end of the
/// new-callbacks segment of the specified rcu_segcblist.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_insert_pend_cbs(rsclp: *mut rcu_segcblist, rclp: *mut rcu_cblist) {
    unsafe {
        let rhead = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).head));
        if rhead.is_null() {
            return; // Nothing to do.
        }
        let rl = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).len));
        segcblist_add_seglen(rsclp, RCU_NEXT_TAIL, rl);
        let slot = rd_tail(rsclp, RCU_NEXT_TAIL);
        core::ptr::write_volatile(slot, rhead);
        let rt = core::ptr::read_volatile(core::ptr::addr_of!((*rclp).tail));
        wr_tail(rsclp, RCU_NEXT_TAIL, rt);
    }
}

/// Clean up and compact the segmented callback list after advancement
/// (upstream static).
unsafe fn rcu_segcblist_advance_compact_impl(rsclp: *mut rcu_segcblist, i: c_int) {
    unsafe {
        // Clean up tail pointers that might have been misordered above.
        let mut j = RCU_WAIT_TAIL;
        while j < i {
            let dt = rd_tail(rsclp, RCU_DONE_TAIL);
            wr_tail(rsclp, j, dt);
            j = j.wrapping_add(1);
        }

        // Compact gaps left behind by the moved segments.
        let mut j = RCU_WAIT_TAIL;
        let mut i = i;
        while i < RCU_NEXT_TAIL {
            if rd_tail(rsclp, j) == rd_tail(rsclp, RCU_NEXT_TAIL) {
                break; // No more callbacks.
            }
            let ti = rd_tail(rsclp, i);
            wr_tail(rsclp, j, ti);
            rcu_segcblist_move_seglen_impl(rsclp, i, j);
            let gi = rd_gpseq(rsclp, i);
            wr_gpseq(rsclp, j, gi);
            i = i.wrapping_add(1);
            j = j.wrapping_add(1);
        }
    }
}

/// Advance the callbacks in the specified rcu_segcblist structure based on
/// the current grace-period state.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_advance(rsclp: *mut rcu_segcblist) {
    unsafe {
        let _w = !segcblist_is_enabled(rsclp); // WARN_ON_ONCE condition.
        if segcblist_restempty(rsclp, RCU_DONE_TAIL) {
            return;
        }
        let mut i = RCU_WAIT_TAIL;
        while i < RCU_NEXT_TAIL {
            let gsp = core::ptr::addr_of_mut!((*rsclp).gp_seq)
                .cast::<rcu_gp_seq>()
                .add(i as usize);
            if !poll_state_synchronize_rcu_full(gsp) {
                break;
            }
            let ti = rd_tail(rsclp, i);
            wr_tail(rsclp, RCU_DONE_TAIL, ti);
            rcu_segcblist_move_seglen_impl(rsclp, i, RCU_DONE_TAIL);
            i = i.wrapping_add(1);
        }
        if i == RCU_WAIT_TAIL {
            return;
        }
        rcu_segcblist_advance_compact_impl(rsclp, i);
    }
}

/// "Accelerate" callbacks based on more-accurate grace-period information.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_accelerate(rsclp: *mut rcu_segcblist, gsp: *mut rcu_gp_seq) -> bool {
    unsafe {
        let _w = !segcblist_is_enabled(rsclp); // WARN_ON_ONCE condition.
        if segcblist_restempty(rsclp, RCU_DONE_TAIL) {
            return false;
        }

        let gsn = core::ptr::read_volatile(core::ptr::addr_of!((*gsp).norm));
        let mut i = RCU_NEXT_READY_TAIL;
        while i > RCU_DONE_TAIL {
            if !segcblist_segempty(rsclp, i) && ulong_cmp_lt(rd_gpseq(rsclp, i).norm, gsn) {
                break;
            }
            i = i.wrapping_sub(1);
        }

        i = i.wrapping_add(1);
        if segcblist_restempty(rsclp, i.wrapping_sub(1)) || i >= RCU_NEXT_TAIL {
            return false;
        }

        // Accounting: everything below i is about to get merged into i.
        let mut j = i.wrapping_add(1);
        while j <= RCU_NEXT_TAIL {
            rcu_segcblist_move_seglen_impl(rsclp, j, i);
            j = j.wrapping_add(1);
        }

        // Merge all later callbacks into the segment located above.
        let gs = core::ptr::read_volatile(gsp);
        while i < RCU_NEXT_TAIL {
            let nt = rd_tail(rsclp, RCU_NEXT_TAIL);
            wr_tail(rsclp, i, nt);
            wr_gpseq(rsclp, i, gs);
            i = i.wrapping_add(1);
        }
        true
    }
}

/// Merge the source rcu_segcblist structure into the destination
/// rcu_segcblist structure, then initialize the source.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn rcu_segcblist_merge(dst_rsclp: *mut rcu_segcblist, src_rsclp: *mut rcu_segcblist) {
    unsafe {
        let mut donecbs = rcu_cblist {
            head: core::ptr::null_mut(),
            tail: core::ptr::null_mut(),
            len: 0,
        };
        let mut pendcbs = rcu_cblist {
            head: core::ptr::null_mut(),
            tail: core::ptr::null_mut(),
            len: 0,
        };

        lockdep_assert_cpus_held();

        let dp = core::ptr::addr_of_mut!(donecbs);
        let pp = core::ptr::addr_of_mut!(pendcbs);
        rcu_cblist_init(dp);
        rcu_cblist_init(pp);

        rcu_segcblist_extract_done_cbs(src_rsclp, dp);
        rcu_segcblist_extract_pend_cbs(src_rsclp, pp);

        // No smp_mb() needed before zeroing the length: CPU hotplug lock
        // excludes rcu_barrier.
        segcblist_set_len(src_rsclp, 0);

        rcu_segcblist_insert_count(dst_rsclp, dp);
        rcu_segcblist_insert_count(dst_rsclp, pp);
        rcu_segcblist_insert_done_cbs(dst_rsclp, dp);
        rcu_segcblist_insert_pend_cbs(dst_rsclp, pp);

        rcu_segcblist_init(src_rsclp);
    }
}

/// Advance SRCU callbacks based on a normal grace-period sequence number.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn srcu_segcblist_advance(rsclp: *mut rcu_segcblist, seq: c_ulong) {
    unsafe {
        let _w = !segcblist_is_enabled(rsclp); // WARN_ON_ONCE condition.
        if segcblist_restempty(rsclp, RCU_DONE_TAIL) {
            return;
        }
        let mut i = RCU_WAIT_TAIL;
        while i < RCU_NEXT_TAIL {
            if ulong_cmp_lt(seq, rd_gpseq(rsclp, i).norm) {
                break;
            }
            let ti = rd_tail(rsclp, i);
            wr_tail(rsclp, RCU_DONE_TAIL, ti);
            rcu_segcblist_move_seglen_impl(rsclp, i, RCU_DONE_TAIL);
            i = i.wrapping_add(1);
        }
        if i == RCU_WAIT_TAIL {
            return;
        }
        rcu_segcblist_advance_compact_impl(rsclp, i);
    }
}

/// SRCU wrapper for rcu_segcblist_accelerate().
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn srcu_segcblist_accelerate(rsclp: *mut rcu_segcblist, seq: c_ulong) -> bool {
    unsafe {
        let mut gs = rcu_gp_seq {
            norm: seq,
            exp: RCU_GET_STATE_NOT_TRACKED,
        };
        rcu_segcblist_accelerate(rsclp, core::ptr::addr_of_mut!(gs))
    }
}

// File-local ELF aliases carrying the exact upstream static names.
core::arch::global_asm!(
    ".type rcu_segcblist_move_seglen,@function",
    ".set rcu_segcblist_move_seglen, {move_seglen}",
    ".type rcu_segcblist_advance_compact,@function",
    ".set rcu_segcblist_advance_compact, {advance_compact}",
    move_seglen = sym rcu_segcblist_move_seglen_impl,
    advance_compact = sym rcu_segcblist_advance_compact_impl,
    options(att_syntax),
);
