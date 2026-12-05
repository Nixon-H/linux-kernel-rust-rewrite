// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/cmpdi2.c`.

use kernel::prelude::*;

/// Exact upstream signed `__cmpdi2` comparison result.
#[export]
pub extern "C" fn __cmpdi2(a:i64,b:i64)->isize{if a<b{0}else if a>b{2}else{1}}
kernel::export_c_symbol!(__cmpdi2);

#[kunit_tests(cmpdi2_rust)]
mod tests {
 use super::*;
 #[test]
 fn exact_edge_and_wrapping_semantics() {
  for (a,b,r) in [(0i64,0i64,1isize),(-1,0,0),(0,-1,2),(i64::MIN,i64::MAX,0),(i64::MAX,i64::MIN,2),(1,-1,2),(-1,1,0)] { assert_eq!(__cmpdi2(a,b),r); }
 }
}
