from pathlib import Path
p=Path('/home/ubuntu/kernel2/drivers/rtc/lib_rust.rs'); t=p.read_text()
t=t.replace('    fn div_s64_rem(dividend: i64, divisor: i32, remainder: *mut i32) -> i64;\n','')
t += '''
// Port of the x86_64 inline from asm-generic/div64.h / linux/math64.h.
fn div_s64_rem(dividend: i64, divisor: i32, remainder: *mut i32) -> i64 {
    let d = divisor as i64;
    let q = dividend / d;
    let r = dividend % d;
    unsafe { *remainder = r as i32 };
    q
}
'''
p.write_text(t); print('patched')
