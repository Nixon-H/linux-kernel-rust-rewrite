// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/ucmpdi2.c`.

use kernel::prelude::*;

/// Exact upstream unsigned `__ucmpdi2` comparison result.
#[export]
pub extern "C" fn __ucmpdi2(x:u64,y:u64)->isize{if x<y{0}else if x>y{2}else{1}}
kernel::export_c_symbol!(__ucmpdi2);

#[kunit_tests(ucmpdi2_rust)]
mod tests {
 use super::*;
 #[test]
 fn exact_edge_and_wrapping_semantics() {
  for (a,b,r) in [(0i64,0i64,1isize),(-1,0,2),(0,-1,0),(i64::MIN,i64::MAX,2),(i64::MAX,i64::MIN,0),(1,-1,0)] { assert_eq!(__ucmpdi2(a as u64,b as u64),r); }
 }
}
