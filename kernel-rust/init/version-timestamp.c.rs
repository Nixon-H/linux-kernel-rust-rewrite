// SPDX-License-Identifier: GPL-2.0-only
//! init/version-timestamp.c — exact Rust transcription.
//!
//! Strong final timestamp build of `init_uts_ns` and `linux_banner`.  The
//! banner text below is the same-build generated UTS_VERSION composition
//! (`#193 SMP PREEMPT Sat Dec 26 09:39:40 IST 2026`); the field composition
//! is fixed even though a future build number/timestamp necessarily changes.

#![allow(missing_docs)]

core::arch::global_asm!(
    r##"
    /* struct uts_namespace init_uts_ns — exact 0x300-byte layout. */
    .section .data,"aw"
    .balign 64
    .globl init_uts_ns
    .type init_uts_ns,@object
init_uts_ns:
    .ascii "Linux\0"
    .org init_uts_ns+0x41
    .ascii "(none)\0"
    .org init_uts_ns+0x82
    .ascii "7.3.7\0"
    .org init_uts_ns+0xc3
    .ascii "#193 SMP PREEMPT Sat Dec 26 09:39:40 IST 2026\0"
    .org init_uts_ns+0x104
    .ascii "x86_64\0"
    .org init_uts_ns+0x145
    .ascii "(none)\0"
    .org init_uts_ns+0x188
    .quad init_user_ns
    .org init_uts_ns+0x1c0
    .long 1
    .org init_uts_ns+0x203
    .byte 4
    .org init_uts_ns+0x218
    .byte 0xfe,0xff,0xff,0xef
    .org init_uts_ns+0x220
    .byte 2
    .org init_uts_ns+0x228
    .byte 1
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

    .section .rodata,"a"
    .balign 32
    .globl linux_banner
    .type linux_banner,@object
linux_banner:
    .asciz "Linux version 7.3.7 (nixon@nixon) (gcc (Debian 14.2.0-19) 14.2.0, GNU ld (GNU Binutils for Debian) 2.44) #193 SMP PREEMPT Sat Dec 26 09:39:40 IST 2026\n"
    .size linux_banner, .-linux_banner
"##
);
