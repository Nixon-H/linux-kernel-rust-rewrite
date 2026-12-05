// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/ashldi3.c`.

use kernel::prelude::*;

#[inline(always)]
fn compose64(high:u32,low:u32)->i64{(((high as u64)<<32)|(low as u64))as i64}
/// Exact upstream `__ashldi3` semantics for compiler-runtime callers.
#[export]
pub extern "C" fn __ashldi3(u:i64,b:isize)->i64{
 if b==0{return u}
 let lo=u as u32;let hi=(u>>32)as u32;let bm=32isize.wrapping_sub(b);
 if bm<=0{compose64(lo.wrapping_shl((-bm)as u32),0)}else{
  let carries=lo.wrapping_shr(bm as u32);compose64(hi.wrapping_shl(b as u32)|carries,lo.wrapping_shl(b as u32))
 }
}
kernel::export_c_symbol!(__ashldi3);

#[kunit_tests(ashldi3_rust)]
mod tests {
 use super::*;
 #[test]
 fn exact_edge_and_wrapping_semantics() {
  for u in [0i64,1,-1,0x123456789abcdef0,u64::MAX as i64] {
   for b in 0isize..64 { assert_eq!(__ashldi3(u,b), if b==0{u}else{u.wrapping_shl(b as u32)}); }
  }
  assert_eq!(__ashldi3(0xdeadbeef,0),0xdeadbeef);
 }
}
