// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/ashrdi3.c`.

use kernel::prelude::*;

#[inline(always)]
fn compose64(high:u32,low:u32)->i64{(((high as u64)<<32)|(low as u64))as i64}
/// Exact upstream `__ashrdi3` semantics for compiler-runtime callers.
#[export]
pub extern "C" fn __ashrdi3(u:i64,b:isize)->i64{
 if b==0{return u}
 let lo=u as u32;let hi=(u>>32)as u32 as i32;let bm=32isize.wrapping_sub(b);
 if bm<=0{compose64((hi>>31)as u32,hi.wrapping_shr((-bm)as u32)as u32)}else{
  let carries=(hi as u32).wrapping_shl(bm as u32);compose64(hi.wrapping_shr(b as u32)as u32,lo.wrapping_shr(b as u32)|carries)
 }
}
kernel::export_c_symbol!(__ashrdi3);

#[kunit_tests(ashrdi3_rust)]
mod tests {
 use super::*;
 #[test]
 fn exact_edge_and_wrapping_semantics() {
  for u in [0i64,1,-1,i64::MIN,0x123456789abcdef0] {
   for b in 0isize..64 { assert_eq!(__ashrdi3(u,b),u.wrapping_shr(b as u32)); }
  }
 }
}
