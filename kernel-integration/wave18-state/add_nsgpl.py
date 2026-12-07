from pathlib import Path
p=Path('/home/ubuntu/kernel2/rust/kernel/export.rs'); t=p.read_text()
if 'export_c_symbol_ns_gpl' not in t:
    t += '''
/// Emit namespaced GPL-only kernel export metadata for a Rust `#[no_mangle]` symbol.
///
/// This is the Rust equivalent of `EXPORT_SYMBOL_NS_GPL(sym, ns)` for in-kernel Rust objects.
#[macro_export]
macro_rules! export_c_symbol_ns_gpl {
    ($sym:ident, $ns:literal) => {
        #[cfg(target_pointer_width = "64")]
        ::core::arch::global_asm!(
            ".section \\".export_symbol\\", \\"a\\"",
            concat!("__export_symbol_", stringify!($sym), ":"),
            ".asciz \\"GPL\\"",
            concat!(".ascii \\"", $ns, "\\0\\""),
            ".balign 8",
            concat!(".quad ", stringify!($sym)),
            ".previous",
        );

        #[cfg(not(target_pointer_width = "64"))]
        ::core::arch::global_asm!(
            ".section \\".export_symbol\\", \\"a\\"",
            concat!("__export_symbol_", stringify!($sym), ":"),
            ".asciz \\"GPL\\"",
            concat!(".ascii \\"", $ns, "\\0\\""),
            ".balign 4",
            concat!(".long ", stringify!($sym)),
            ".previous",
        );
    };
}
'''
    p.write_text(t); print('added')
else: print('exists')
