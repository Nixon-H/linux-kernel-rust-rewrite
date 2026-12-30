// SPDX-License-Identifier: GPL-2.0+
//! XArray entry encoding — exact bit discipline from include/linux/xarray.h.
//!
//! Component of the genuine source-level xarray port. No kernel dependencies
//! beyond core; every function is a pure bit operation matching the upstream
//! C static-inline exactly.

/// Bits consumed per tree level.
pub(crate) const XA_CHUNK_SHIFT: u32 = 6;
/// Slots per node.
pub(crate) const XA_CHUNK_SIZE: u32 = 64;
/// Mask for a slot offset within a node.
pub(crate) const XA_CHUNK_MASK: usize = (XA_CHUNK_SIZE as usize) - 1;
/// Number of mark bits per node.
pub(crate) const XA_MAX_MARKS: u32 = 3;
/// Bits in one ulong of mark storage.
pub(crate) const BITS_PER_LONG: u32 = 64;

pub(crate) const XA_MARK_0: u32 = 0;
#[allow(dead_code)]
pub(crate) const XA_MARK_1: u32 = 1;
pub(crate) const XA_MARK_2: u32 = 2;
#[allow(dead_code)]
pub(crate) const XA_PRESENT: u32 = 8;
pub(crate) const XA_MARK_MAX: u32 = XA_MARK_2;
pub(crate) const XA_FREE_MARK: u32 = XA_MARK_0;

/// xa_lock_type values stored in the low bits of xa_flags.
pub(crate) const XA_LOCK_IRQ: u32 = 1;
pub(crate) const XA_LOCK_BH: u32 = 2;

/// xa_flags bits beyond the gfp zone mask (exact upstream values).
pub(crate) const XA_FLAGS_TRACK_FREE: u32 = 4;
pub(crate) const XA_FLAGS_ZERO_BUSY: u32 = 8;
pub(crate) const XA_FLAGS_ALLOC_WRAPPED: u32 = 16;
pub(crate) const XA_FLAGS_ACCOUNT: u32 = 32;

/// XA_FLAGS_MARK(mark): (1U << __GFP_BITS_SHIFT) << mark, where
/// __GFP_BITS_SHIFT == ___GFP_LAST_BIT, an anonymous-enum constant whose
/// value is configuration-dependent (conditional GFP bits). The Rust core
/// reads `bindings::___GFP_LAST_BIT` so the value is always the exact one
/// for the build configuration — do NOT hardcode it here.
#[inline(always)]
pub(crate) fn xa_flags_mark(mark: u32) -> u32 {
    1u32.wrapping_shl(kernel::bindings::___GFP_LAST_BIT).wrapping_shl(mark)
}

// ---------------------------------------------------------------------------
// Entry encoding. Entries are machine words stored in slots:
//   low bits 00 — normal aligned pointer
//   low bits 10 (==2) — internal entry (value/sibling/retry/zero/error/node)
// ---------------------------------------------------------------------------

/// xa_mk_value: (v << 1) | 1 — value entries have bit 0 set, NOT the
/// internal-entry bit pattern. Upstream also WARN_ONs negative v (no-op
/// in production builds).
#[inline(always)]
#[allow(dead_code)]
pub(crate) const fn xa_mk_value(v: usize) -> usize {
    (v << 1) | 1
}

/// xa_to_value: (unsigned long)entry >> 1
#[inline(always)]
#[allow(dead_code)]
pub(crate) const fn xa_to_value(entry: usize) -> usize {
    entry >> 1
}

/// xa_mk_internal: same bit pattern as a value entry; distinguished by use.
#[inline(always)]
pub(crate) const fn xa_mk_internal(v: usize) -> usize {
    (v << 2) | 2
}

/// xa_to_internal: (unsigned long)entry >> 2
#[inline(always)]
pub(crate) const fn xa_to_internal(entry: usize) -> usize {
    entry >> 2
}

/// xa_is_internal: low two bits == 2
#[inline(always)]
pub(crate) const fn xa_is_internal(entry: usize) -> bool {
    entry & 3 == 2
}

/// xa_is_value: (unsigned long)entry & 1 — value entries are disjoint from
/// internal entries (bit 0 vs bits 10). Exact upstream test.
#[inline(always)]
pub(crate) const fn xa_is_value(entry: usize) -> bool {
    entry & 1 != 0
}

/// XA_RETRY_ENTRY = xa_mk_internal(256)
pub(crate) const XA_RETRY_ENTRY: usize = xa_mk_internal(256);
/// XA_ZERO_ENTRY = xa_mk_internal(257)
pub(crate) const XA_ZERO_ENTRY: usize = xa_mk_internal(257);

#[inline(always)]
pub(crate) const fn xa_is_zero(entry: usize) -> bool {
    entry == XA_ZERO_ENTRY
}

#[inline(always)]
pub(crate) const fn xa_is_retry(entry: usize) -> bool {
    entry == XA_RETRY_ENTRY
}

/// xa_mk_sibling(offset) = xa_mk_internal(offset)
#[inline(always)]
pub(crate) const fn xa_mk_sibling(offset: u32) -> usize {
    xa_mk_internal(offset as usize)
}

#[inline(always)]
pub(crate) const fn xa_to_sibling(entry: usize) -> u32 {
    xa_to_internal(entry) as u32
}

/// xa_is_sibling: internal && entry < xa_mk_sibling(XA_CHUNK_SIZE - 1),
/// i.e. sibling slots encode 0..62 (strictly below 63). The bit-level test;
/// upstream additionally gates on IS_ENABLED(CONFIG_XARRAY_MULTI) — in a
/// non-MULTI build the test is constant-false. Callers must use the
/// configuration-correct wrapper (see xarray_xas.rs) so that behavior matches
/// the exact build configuration.
#[inline(always)]
pub(crate) const fn xa_is_sibling_bits(entry: usize) -> bool {
    xa_is_internal(entry) && entry < xa_mk_sibling(XA_CHUNK_SIZE - 1)
}

/// xa_mk_node: (unsigned long)node | 2
#[inline(always)]
pub(crate) const fn xa_mk_node(node: usize) -> usize {
    node | 2
}

/// xa_to_node: (unsigned long)entry - 2
#[inline(always)]
pub(crate) const fn xa_to_node(entry: usize) -> usize {
    entry.wrapping_sub(2)
}

/// xa_is_node: internal && entry > 4096
#[inline(always)]
pub(crate) const fn xa_is_node(entry: usize) -> bool {
    xa_is_internal(entry) && entry > 4096
}

/// xa_is_advanced: internal && entry <= XA_RETRY_ENTRY
#[inline(always)]
pub(crate) const fn xa_is_advanced(entry: usize) -> bool {
    xa_is_internal(entry) && entry <= XA_RETRY_ENTRY
}

/// xa_is_err: internal && entry >= xa_mk_internal(-MAX_ERRNO as unsigned).
/// MAX_ERRNO is 4095; -MAX_ERRNO as long sign-extends; the encoded form is
/// the twos-complement pattern. Upstream comparison is on the unsigned
/// pointer value.
#[inline(always)]
pub(crate) const fn xa_is_err(entry: usize) -> bool {
    // xa_mk_internal(-MAX_ERRNO) with MAX_ERRNO = 4095:
    // ((-4095L) << 2) | 2 as unsigned = 0xffffffffffffa002 on 64-bit.
    xa_is_internal(entry) && entry >= xa_mk_internal(-4095i64 as usize)
}

/// xa_err: sign-extended (long)entry >> 2 when xa_is_err, else 0.
#[inline(always)]
pub(crate) const fn xa_err(entry: usize) -> i64 {
    if xa_is_err(entry) {
        (entry as i64) >> 2
    } else {
        0
    }
}

/// xa_zero_to_null: NULL for zero entries, passthrough otherwise.
#[inline(always)]
pub(crate) const fn xa_zero_to_null(entry: usize) -> usize {
    if xa_is_zero(entry) {
        0
    } else {
        entry
    }
}

// ---------------------------------------------------------------------------
// xa_state.xa_node control-word encoding (struct xa_node pointers as usize).
// ---------------------------------------------------------------------------

/// XAS_BOUNDS = (xa_node *)1UL
pub(crate) const XAS_BOUNDS: usize = 1;
/// XAS_RESTART = (xa_node *)3UL
pub(crate) const XAS_RESTART: usize = 3;
/// XA_ERROR(errno) = ((unsigned long)errno << 2) | 2 — errno negative.
#[inline(always)]
pub(crate) const fn xa_error(err: i64) -> usize {
    (((err as usize) << 2) | 2) as usize
}

pub(crate) const XA_ERROR_ENOMEM: usize = xa_error(-12);
#[allow(dead_code)]
pub(crate) const XA_ERROR_EINVAL: usize = xa_error(-22);

/// xas_invalid: (unsigned long)xa_node & 3
#[inline(always)]
#[allow(dead_code)]
pub(crate) const fn xas_invalid_node(xa_node: usize) -> bool {
    xa_node & 3 != 0
}

/// xas_frozen: (unsigned long)node & 2
#[inline(always)]
pub(crate) const fn xas_frozen_node(xa_node: usize) -> bool {
    xa_node & 2 != 0
}

/// xas_not_node: ((unsigned long)node & 3) || !node
#[inline(always)]
pub(crate) const fn xas_not_node(xa_node: usize) -> bool {
    (xa_node & 3 != 0) || xa_node == 0
}

/// xas_top: node <= XAS_RESTART
#[inline(always)]
pub(crate) const fn xas_top_node(xa_node: usize) -> bool {
    xa_node <= XAS_RESTART
}

/// XA_RCU_FREE poison for node->array = (struct xarray *)1
pub(crate) const XA_RCU_FREE: usize = 1;
