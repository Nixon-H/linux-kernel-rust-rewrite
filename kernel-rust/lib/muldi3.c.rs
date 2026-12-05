// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/muldi3.c`.

use kernel::prelude::*;

/// Exact upstream wrapping `__muldi3` semantics.
#[export]
pub extern "C" fn __muldi3(u:i64,v:i64)->i64{u.wrapping_mul(v)}
kernel::export_c_symbol!(__muldi3);

#[kunit_tests(muldi3_rust)]
mod tests {
 use super::*;
 #[test]
 fn exact_edge_and_wrapping_semantics() {
  for (u,v) in [(0i64,0i64),(1,1),(-1,-1),(0x123456789abcdef,0x1122334455667788),(i64::MAX,3),(i64::MIN,3),(0xffffffff00000000u64 as i64,0xffffffffu64 as i64)] {
   assert_eq!(__muldi3(u,v),u.wrapping_mul(v));
  }
 }
}
