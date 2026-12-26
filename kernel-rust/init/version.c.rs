// SPDX-License-Identifier: GPL-2.0-only
//! init/version.c — exact Rust transcription.
//!
//! Object-verified composition for the banked x86-64 Linux 7.3.7 build:
//! `version.c` textually includes `version-timestamp.c`, but its namespace
//! and banner definitions remain weak.  The weak banner uses the temporary
//! UTS version `# SMP PREEMPT ` (no build number or timestamp).  All static
//! data is emitted explicitly so the section bytes and relocation positions
//! match the pristine object exactly.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use core::ffi::{c_char, c_int, c_ulong};

unsafe extern "C" {
    fn sized_strscpy(dst: *mut c_char, src: *const c_char, count: usize) -> isize;
    fn _printk(fmt: *const u8, ...);

    #[link_name = "init_uts_ns"]
    static init_uts_ns_base: u8;
    #[link_name = "version_hostname_warn_fmt"]
    static hostname_warn_fmt: u8;
}

const NEW_UTS_LEN: usize = 65;
const EINVAL: c_int = 22;

/// early_hostname — upstream static `__init` callback.
///
/// # Safety
/// Boot-parameter callback contract: `arg` is either null or a NUL-terminated
/// boot parameter string.
#[link_section = ".init.text"]
unsafe extern "C" fn early_hostname_impl(arg: *mut c_char) -> c_int {
    if arg.is_null() {
        return -EINVAL;
    }
    unsafe {
        let dst = (&raw const init_uts_ns_base as *mut c_char).add(0x41);
        let copied = sized_strscpy(dst, arg, NEW_UTS_LEN);
        if copied < 0 {
            _printk(
                &raw const hostname_warn_fmt as *const u8,
                (NEW_UTS_LEN - 1) as c_ulong,
            );
        }
    }
    0
}

core::arch::global_asm!(
    ".type early_hostname,@function",
    ".set early_hostname, {early_hostname_impl}",
    early_hostname_impl = sym early_hostname_impl,
    options(att_syntax),
);

core::arch::global_asm!(
    r##"
    /* struct uts_namespace init_uts_ns __weak — exact 0x300-byte layout. */
    .section .data,"aw"
    .balign 64
    .weak init_uts_ns
    .type init_uts_ns,@object
init_uts_ns:
    /* six 65-byte new_utsname fields at 0, 0x41, 0x82, 0xc3, 0x104, 0x145 */
    .ascii "Linux\0"
    .org init_uts_ns+0x41
    .ascii "(none)\0"
    .org init_uts_ns+0x82
    .ascii "7.3.7\0"
    .org init_uts_ns+0xc3
    .ascii "# SMP PREEMPT \0"
    .org init_uts_ns+0x104
    .ascii "x86_64\0"
    .org init_uts_ns+0x145
    .ascii "(none)\0"
    .org init_uts_ns+0x188
    .quad init_user_ns
    .org init_uts_ns+0x1c0
    .long 1                         /* ns_common refcount */
    .org init_uts_ns+0x203
    .byte 4                         /* CLONE_NEWUTS low byte */
    .org init_uts_ns+0x218
    .byte 0xfe,0xff,0xff,0xef       /* UTS namespace initial inum */
    .org init_uts_ns+0x220
    .byte 2                         /* namespace id */
    .org init_uts_ns+0x228
    .byte 1                         /* active refcount */
    .org init_uts_ns+0x248
    .quad init_uts_ns+0x248
    .quad init_uts_ns+0x248
    .org init_uts_ns+0x270
    .quad init_uts_ns+0x270
    .quad init_uts_ns+0x270
    .org init_uts_ns+0x298
    .quad init_uts_ns+0x298
    .quad init_uts_ns+0x298
    .org init_uts_ns+0x2b0
    .quad init_uts_ns+0x2b0
    .quad init_uts_ns+0x2b0
    .org init_uts_ns+0x300
    .size init_uts_ns, .-init_uts_ns

    /* Weak banner: temporary UTS_VERSION "# SMP PREEMPT ". */
    .section .rodata,"a"
    .balign 32
    .weak linux_banner
    .type linux_banner,@object
linux_banner:
    .asciz "Linux version 7.3.7 (nixon@nixon) (gcc (Debian 14.2.0-19) 14.2.0, GNU ld (GNU Binutils for Debian) 2.44) # SMP PREEMPT \n"
    .size linux_banner, .-linux_banner
    .balign 32
    .globl linux_proc_banner
    .type linux_proc_banner,@object
linux_proc_banner:
    .asciz "%s version %s (nixon@nixon) (gcc (Debian 14.2.0-19) 14.2.0, GNU ld (GNU Binutils for Debian) 2.44) %s\n"
    .size linux_proc_banner, .-linux_proc_banner

    /* pr_warn format, including the exact KERN_SOH/KERN_WARNING bytes. */
    .section .rodata.str1.1,"aMS",@progbits,1
version_hostname_warn_fmt:
    .byte 1, 52
    .asciz "hostname parameter exceeds %zd characters and will be truncated"

    /* early_param("hostname", early_hostname): string then 24-byte record. */
    .section .init.rodata,"a"
    .type __setup_str_early_hostname,@object
__setup_str_early_hostname:
    .asciz "hostname"
    .size __setup_str_early_hostname, .-__setup_str_early_hostname
    .section .init.setup,"aw"
    .balign 8
    .type __setup_early_hostname,@object
__setup_early_hostname:
    .quad __setup_str_early_hostname
    .quad early_hostname
    .quad 1
    .size __setup_early_hostname, .-__setup_early_hostname

    /* BUILD_SALT/BUILD_LTO_INFO notes in exact byte form. */
    .section .note.Linux,"a",@note
    .balign 4
    .type __UNIQUE_ID_note_342,@object
__UNIQUE_ID_note_342:
    .long 6, 4, 0x101
    .ascii "Linux\0"
    .byte 0, 0
    .long 0
    .size __UNIQUE_ID_note_342, .-__UNIQUE_ID_note_342
    .type __UNIQUE_ID_note_341,@object
__UNIQUE_ID_note_341:
    .long 6, 1, 0x100
    .ascii "Linux\0"
    .byte 0, 0
    .byte 0, 0, 0, 0
    .size __UNIQUE_ID_note_341, .-__UNIQUE_ID_note_341

    .section ".export_symbol","a"
__export_symbol_init_uts_ns:
    .asciz "GPL"
    .balign 8
    .quad init_uts_ns

    .section ".discard.addressable","aw"
    .balign 8
    .type __UNIQUE_ID_addressable_init_uts_ns_343,@object
__UNIQUE_ID_addressable_init_uts_ns_343:
    .quad init_uts_ns
    .size __UNIQUE_ID_addressable_init_uts_ns_343,8
    .previous
"##
);
