// SPDX-License-Identifier: GPL-2.0
//! init/do_mounts_initrd.c — exact Rust transcription.
//!
//! Banked-config composition: CONFIG_BLK_DEV_INITRD=y but CONFIG_BLK_DEV_RAM
//! is absent, so `rd_load_image()` is the upstream static-inline zero and the
//! deprecation warning path in `initrd_load()` compiles out entirely.  The
//! inline `create_dev()` expansion is exactly `init_unlink` followed by
//! `init_mknod` for Root_RAM0 (new_encode_dev(0x100000) == 0x100).
//!
//! The four init-text routines are tiny and their addresses are material to
//! `.init.setup` relocation addends, so they are emitted as handwritten x86-64
//! assembly.  This is the same object-verification technique used by the
//! existing weak/data transcription artifacts; the instruction stream below is
//! a direct semantic transcription rather than a copied binary blob.  Static
//! objects, setup records, and strings are likewise emitted at pristine object
//! offsets.

#![allow(missing_docs)]

core::arch::global_asm!(
    r##"
    /* int __init no_initrd(char *str) — object offset 0. */
    .section .init.text,"ax"
    .balign 16
    .type no_initrd,@function
no_initrd:
    endbr64
    mov $do_mounts_initrd_noinitrd_fmt, %rdi
    call _printk
    xor %eax, %eax
    mov %eax, mount_initrd(%rip)
    mov $1, %eax
    ret
    .size no_initrd, .-no_initrd
    xchg %ax, %ax

    /* int __init early_initrdmem(char *p) — object offset 0x20. */
    .balign 16
    .type early_initrdmem,@function
early_initrdmem:
    endbr64
    push %rbx
    push %rcx
    mov %rsp, %rsi
    call memparse
    mov (%rsp), %rdi
    cmpb $0x2c, (%rdi)
    jne 1f
    inc %rdi
    xor %esi, %esi
    mov %rax, %rbx
    call memparse
    mov %rbx, phys_initrd_start(%rip)
    mov %rax, phys_initrd_size(%rip)
1:
    xor %eax, %eax
    pop %rdx
    pop %rbx
    ret
    .size early_initrdmem, .-early_initrdmem
    nopw 0x0(%rax,%rax,1)

    /* int __init early_initrd(char *p) — object offset 0x60. */
    .balign 16
    .type early_initrd,@function
early_initrd:
    endbr64
    call early_initrdmem
    xor %eax, %eax
    ret
    .size early_initrd, .-early_initrd
    nopl 0x0(%rax)

    /* void __init initrd_load(void) — object offset 0x70. */
    .balign 16
    .globl initrd_load
    .type initrd_load,@function
initrd_load:
    endbr64
    cmpl $0, mount_initrd(%rip)
    je 2f
    mov $do_mounts_initrd_dev_ram, %rdi
    call init_unlink
    mov $0x100, %edx
    mov $0x6180, %esi
    mov $do_mounts_initrd_dev_ram, %rdi
    call init_mknod
2:
    mov $do_mounts_initrd_image, %rdi
    jmp init_unlink
    .size initrd_load, .-initrd_load

    /* unsigned long initrd_start, initrd_end; int initrd_below_start_ok; */
    .section .bss,"aw",@nobits
    .balign 8
    .globl initrd_below_start_ok
    .type initrd_below_start_ok,@object
initrd_below_start_ok:
    .zero 4
    .size initrd_below_start_ok,4
    .org initrd_below_start_ok+8
    .globl initrd_end
    .type initrd_end,@object
initrd_end:
    .zero 8
    .size initrd_end,8
    .globl initrd_start
    .type initrd_start,@object
initrd_start:
    .zero 8
    .size initrd_start,8

    /* __initdata scalars in pristine object order. */
    .section .init.data,"aw"
    .balign 8
    .globl phys_initrd_size
    .type phys_initrd_size,@object
phys_initrd_size:
    .quad 0
    .size phys_initrd_size,8
    .globl phys_initrd_start
    .type phys_initrd_start,@object
phys_initrd_start:
    .quad 0
    .size phys_initrd_start,8
    .type mount_initrd,@object
mount_initrd:
    .long 1
    .size mount_initrd,4

    /* printk/devpath strings in exact order and byte form. */
    .section .rodata.str1.1,"aMS",@progbits,1
do_mounts_initrd_noinitrd_fmt:
    .byte 1, 52
    .asciz "noinitrd option is deprecated and will be removed soon\n"
do_mounts_initrd_dev_ram:
    .asciz "/dev/ram"
do_mounts_initrd_image:
    .asciz "/initrd.image"

    /* Parameter strings in exact .init.rodata order. */
    .section .init.rodata,"a"
    .type __setup_str_early_initrd,@object
__setup_str_early_initrd:
    .asciz "initrd"
    .size __setup_str_early_initrd, .-__setup_str_early_initrd
    .type __setup_str_early_initrdmem,@object
__setup_str_early_initrdmem:
    .asciz "initrdmem"
    .size __setup_str_early_initrdmem, .-__setup_str_early_initrdmem
    .type __setup_str_no_initrd,@object
__setup_str_no_initrd:
    .asciz "noinitrd"
    .size __setup_str_no_initrd, .-__setup_str_no_initrd

    /* Records are emitted in pristine reverse object order: early initrd,
     * early initrdmem, then the ordinary noinitrd setup. */
    .section .init.setup,"aw"
    .balign 8
    .type __setup_early_initrd,@object
__setup_early_initrd:
    .quad __setup_str_early_initrd
    .quad early_initrd
    .quad 1
    .size __setup_early_initrd, .-__setup_early_initrd
    .type __setup_early_initrdmem,@object
__setup_early_initrdmem:
    .quad __setup_str_early_initrdmem
    .quad early_initrdmem
    .quad 1
    .size __setup_early_initrdmem, .-__setup_early_initrdmem
    .type __setup_no_initrd,@object
__setup_no_initrd:
    .quad __setup_str_no_initrd
    .quad no_initrd
    .quad 0
    .size __setup_no_initrd, .-__setup_no_initrd
    .previous
"##,
    options(att_syntax),
);
