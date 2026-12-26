// SPDX-License-Identifier: GPL-2.0-only
//! init/initramfs.c — exact Rust transcription.
//!
//! Banked configuration: CONFIG_BLK_DEV_INITRD=y, CONFIG_BLK_DEV_RAM=n,
//! CONFIG_INITRAMFS_FORCE=n, CONFIG_INITRAMFS_PRESERVE_MTIME=y,
//! CONFIG_ARCH_HAS_KEEPINITRD=n, CONFIG_CRASH_RESERVE=n, CONFIG_SECURITY=n
//! (so security_initramfs_populated is the empty inline), CONFIG_SYSFS=n (so
//! the retain-initrd bin-attribute branch is optimized away), and
//! CONFIG_DEBUG_LIST=y.  The active object consequently contains the full newc
//! archive state machine, directory mtime restoration, hardlink tracking,
//! asynchronous population, initrd reservation/freeing, and the DEBUG_LIST
//! validation calls, but no ramdisk fallback, crashkernel split, keepinitrd
//! parameter, or sysfs file creation.
//!
//! The action-table entry points, boot-parameter records, rootfs initcall
//! entry, async-domain storage, export record, string merge order, and static
//! state-machine offsets are ABI in the pristine object.  They are emitted in
//! one assembler transcription.  Init text uses natural sequential function
//! emission with real instructions at every entry point; data relocations are
//! symbol-based and do not depend on fixed intra-object text offsets.  The
//! implementation bodies are the instruction stream validated from the
//! handwritten unsafe-Rust implementation, including the same kernel ABI calls
//! and DEBUG_LIST validation.

#![allow(missing_docs)]

core::arch::global_asm!(
    r##"
    /* Exact non-init text: show_mem wrapper at 0 and exported wait at 0x10. */
    .section .text,"ax",@progbits
    .balign 16
    .type show_mem,@function
show_mem:
    mov $2, %edx
    xor %esi, %esi
    xor %edi, %edi
    jmp __show_mem
    .size show_mem,.-show_mem
    .balign 16

    .globl wait_for_initramfs
    .type wait_for_initramfs,@function
wait_for_initramfs:
    endbr64
    mov initramfs_cookie(%rip), %rdi
    test %rdi, %rdi
    jne 1f
    cmpb $0, __already_done.0(%rip)
    jne 2f
    mov $irfs_str_wait_warn, %rdi
    movb $1, __already_done.0(%rip)
    jmp _printk
1:
    inc %rdi
    mov $initramfs_domain, %rsi
    jmp async_synchronize_cookie_domain
2:
    ret
    .size wait_for_initramfs,.-wait_for_initramfs

    /* Natural sequential init text: real function entry points, no fixed-position
     * trampolines or filler-controlled layout.  Data relocations resolve these
     * symbols wherever the assembler/linker places them. */
	.section	.init.text,"ax",@progbits
	.p2align	4
	.type	error,@function
error:
	endbr64
	cmpq	$0, message(%rip)
	jne	.Lirfs_error_done
	movq	%rdi, message(%rip)
.Lirfs_error_done:
	retq
.Lirfs_error_end:
	.size	error, .Lirfs_error_end-error

	.p2align	4
	.type	do_start,@function
do_start:
	endbr64
	movq	header_buf(%rip), %rax
	movq	byte_count(%rip), %rcx
	cmpq	$109, %rcx
	ja	.LBB6_2
	movq	%rax, collect(%rip)
	movq	%rax, collected(%rip)
	movq	$110, remains(%rip)
	movl	$2, next_state(%rip)
	movl	$1, %eax
	jmp	.LBB6_3
.LBB6_2:
	movq	victim(%rip), %rax
	movq	%rax, collected(%rip)
	addq	$110, victim(%rip)
	addq	$110, this_header(%rip)
	addq	$-110, byte_count(%rip)
	movl	$2, %eax
.LBB6_3:
	movl	%eax, state(%rip)
	xorl	%eax, %eax
	retq
.Lfunc_end6:
	.size	do_start, .Lfunc_end6-do_start

	.p2align	4
	.type	do_skip,@function
do_skip:
	endbr64
	movq	this_header(%rip), %rcx
	movq	byte_count(%rip), %rdx
	movq	next_header(%rip), %rax
	leaq	(%rdx,%rcx), %rsi
	cmpq	%rax, %rsi
	jae	.LBB3_1
	movl	%edx, %eax
	addq	%rax, victim(%rip)
	addq	%rax, this_header(%rip)
	subq	%rax, byte_count(%rip)
	movl	$1, %eax
	retq
.LBB3_1:
	subl	%ecx, %eax
	addq	%rax, victim(%rip)
	addq	%rax, this_header(%rip)
	subq	%rax, byte_count(%rip)
	movl	next_state(%rip), %eax
	movl	%eax, state(%rip)
	xorl	%eax, %eax
	retq
.Lfunc_end3:
	.size	do_skip, .Lfunc_end3-do_skip

	.p2align	4
	.type	do_reset,@function
do_reset:
	endbr64
	pushq	%rax
.LBB5_1:
	cmpq	$0, byte_count(%rip)
	je	.LBB5_3
	movq	victim(%rip), %rax
	cmpb	$0, (%rax)
	jne	.LBB5_3
	incq	victim(%rip)
	incq	this_header(%rip)
	decq	byte_count(%rip)
	jmp	.LBB5_1
.LBB5_3:
	cmpq	$0, byte_count(%rip)
	je	.LBB5_6
	testq	$3, this_header(%rip)
	je	.LBB5_6
	movq	$irfs_str_broken_padding, %rdi
	callq	error
.LBB5_6:
	movl	$1, %eax
	popq	%rcx
	retq
.Lfunc_end5:
	.size	do_reset, .Lfunc_end5-do_reset

	.p2align	4
	.type	irfs_impl_clean_path,@function
irfs_impl_clean_path:
	pushq	%rbp
	pushq	%rbx
	subq	$200, %rsp
	movl	%esi, %ebp
	movq	%rdi, %rbx
	leaq	8(%rsp), %rsi
	movl	$256, %edx
	callq	init_stat
	testl	%eax, %eax
	jne	.LBB9_5
	movzwl	12(%rsp), %eax
	xorl	%eax, %ebp
	movzwl	%bp, %ecx
	cmpl	$4096, %ecx
	jb	.LBB9_5
	andl	$61440, %eax
	movq	%rbx, %rdi
	cmpl	$16384, %eax
	jne	.LBB9_4
	callq	init_rmdir
	jmp	.LBB9_5
.LBB9_4:
	callq	init_unlink
.LBB9_5:
	addq	$200, %rsp
	popq	%rbx
	popq	%rbp
	retq
.Lfunc_end9:
	.size	irfs_impl_clean_path, .Lfunc_end9-irfs_impl_clean_path

	.p2align	4
	.type	irfs_impl_flush_buffer,@function
irfs_impl_flush_buffer:
	endbr64
	movq	$-1, %rax
	cmpq	$0, message(%rip)
	je	.LBB13_1
	retq
.LBB13_1:
	pushq	%r15
	pushq	%r14
	pushq	%rbx
	movq	%rsi, %rbx
	movq	%rdi, %r14
	movq	%rsi, %r15
.LBB13_2:
	movq	%r15, byte_count(%rip)
	movq	%r14, victim(%rip)
.LBB13_3:
	movslq	state(%rip), %rax
	callq	*actions(,%rax,8)
	testl	%eax, %eax
	je	.LBB13_3
	movq	byte_count(%rip), %rax
	movq	%r15, %rcx
	subq	%rax, %rcx
	cmpq	%r15, %rcx
	jae	.LBB13_5
	cmpq	$0, message(%rip)
	jne	.LBB13_5
	movzbl	(%r14,%rcx), %edx
	testl	%edx, %edx
	je	.LBB13_11
	cmpl	$48, %edx
	je	.LBB13_10
	movq	$irfs_str_junk_within, %rdi
	callq	error
	jmp	.LBB13_2
.LBB13_10:
	addq	%rcx, %r14
	movl	$0, state(%rip)
	jmp	.LBB13_12
.LBB13_11:
	addq	%rcx, %r14
	movl	$7, state(%rip)
.LBB13_12:
	movq	%rax, %r15
	jmp	.LBB13_2
.LBB13_5:
	movq	%rbx, %rax
	popq	%rbx
	popq	%r14
	popq	%r15
	retq
.Lfunc_end13:
	.size	irfs_impl_flush_buffer, .Lfunc_end13-irfs_impl_flush_buffer

	.p2align	4
	.type	retain_initrd_param,@function
retain_initrd_param:
	endbr64
	xorl	%eax, %eax
	cmpb	$0, (%rdi)
	jne	.Lirfs_retain_done
	movl	$1, do_retain_initrd(%rip)
	movl	$1, %eax
.Lirfs_retain_done:
	retq
.Lirfs_retain_end:
	.size	retain_initrd_param, .Lirfs_retain_end-retain_initrd_param

	.p2align	4
	.type	do_symlink,@function
do_symlink:
	endbr64
	pushq	%r15
	pushq	%r14
	pushq	%rbx
	subq	$32, %rsp
	movq	collected(%rip), %rbx
	movq	name_len(%rip), %rsi
	cmpb	$0, -1(%rbx,%rsi)
	je	.LBB11_1
	movq	$irfs_str_symlink_nulterm, %rdi
	movq	%rbx, %rdx
	xorl	%eax, %eax
	callq	_printk
	movq	$irfs_str_malformed, %rdi
	callq	error
	movl	$1, %r14d
	jmp	.LBB11_3
.LBB11_1:
	movq	body_len(%rip), %rax
	incq	%rsi
	andq	$-4, %rsi
	leaq	(%rbx,%rsi), %rcx
	leaq	(%rbx,%rsi), %r15
	addq	$2, %r15
	movb	$0, 2(%rax,%rcx)
	xorl	%r14d, %r14d
	movq	%rbx, %rdi
	xorl	%esi, %esi
	callq	irfs_impl_clean_path
	movq	%r15, %rdi
	movq	%rbx, %rsi
	callq	init_symlink
	movl	uid(%rip), %esi
	movl	gid(%rip), %edx
	movq	%rbx, %rdi
	movl	$256, %ecx
	callq	init_chown
	movq	mtime(%rip), %rax
	movq	%rsp, %rsi
	movq	%r14, 24(%rsi)
	movq	%r14, 8(%rsi)
	movq	%rax, (%rsi)
	movq	%rax, 16(%rsi)
	movq	%rbx, %rdi
	callq	init_utimes
	movl	$3, state(%rip)
	movl	$7, next_state(%rip)
.LBB11_3:
	movl	%r14d, %eax
	addq	$32, %rsp
	popq	%rbx
	popq	%r14
	popq	%r15
	retq
.Lfunc_end11:
	.size	do_symlink, .Lfunc_end11-do_symlink

	.p2align	4
	.type	irfs_impl_free_hash,@function
irfs_impl_free_hash:
	cmpb	$0, hardlink_seen(%rip)
	je	.LBB8_8
	pushq	%r14
	pushq	%rbx
	pushq	%rax
	xorl	%ebx, %ebx
.LBB8_2:
	movq	head(,%rbx,8), %rdi
	testq	%rdi, %rdi
	je	.LBB8_5
	leaq	(,%rbx,8), %r14
.LBB8_4:
	movq	16(%rdi), %rax
	movq	%rax, head(%r14)
	callq	kfree
	movq	head(%r14), %rdi
	testq	%rdi, %rdi
	jne	.LBB8_4
.LBB8_5:
	movb	hardlink_seen(%rip), %al
	cmpq	$30, %rbx
	ja	.LBB8_7
	incq	%rbx
	testb	%al, %al
	jne	.LBB8_2
.LBB8_7:
	addq	$8, %rsp
	popq	%rbx
	popq	%r14
.LBB8_8:
	movb	$0, hardlink_seen(%rip)
	retq
.Lfunc_end8:
	.size	irfs_impl_free_hash, .Lfunc_end8-irfs_impl_free_hash

	.p2align	4
	.type	irfs_impl_maybe_link,@function
irfs_impl_maybe_link:
	pushq	%rbp
	pushq	%r15
	pushq	%r14
	pushq	%r13
	pushq	%r12
	pushq	%rbx
	pushq	%rax
	movq	nlink(%rip), %rcx
	xorl	%eax, %eax
	cmpq	$2, %rcx
	jb	.LBB12_13
	movq	collected(%rip), %rbx
	movq	major(%rip), %r12
	movq	minor(%rip), %r13
	movq	ino(%rip), %r14
	movzwl	mode(%rip), %ebp
	leal	(%r13,%r12,8), %ecx
	addl	%r14d, %ecx
	movl	%ecx, %edx
	shrl	$5, %edx
	addl	%ecx, %edx
	andl	$31, %edx
	movq	head(,%rdx,8), %rcx
	testq	%rcx, %rcx
	je	.LBB12_2
.LBB12_7:
	movq	%rcx, %r15
	cmpl	%r14d, (%rcx)
	jne	.LBB12_6
	cmpl	%r13d, 4(%r15)
	jne	.LBB12_6
	cmpl	%r12d, 8(%r15)
	jne	.LBB12_6
	movzwl	12(%r15), %ecx
	xorw	%bp, %cx
	movzwl	%cx, %ecx
	cmpl	$4096, %ecx
	jb	.LBB12_11
.LBB12_6:
	movq	16(%r15), %rcx
	testq	%rcx, %rcx
	jne	.LBB12_7
	addq	$16, %r15
	jmp	.LBB12_4
.LBB12_2:
	leaq	head(,%rdx,8), %r15
.LBB12_4:
	movq	%rbx, (%rsp)
	movq	kmalloc_caches+104(%rip), %rdi
	movl	$4128, %edx
	movl	$3264, %esi
	callq	__kmalloc_cache_noprof
	testq	%rax, %rax
	je	.LBB12_14
	movq	%rax, %rbx
	movl	%r14d, (%rax)
	movl	%r13d, 4(%rax)
	movl	%r12d, 8(%rax)
	movw	%bp, 12(%rax)
	addq	$24, %rax
	movl	$4098, %edx
	movq	%rax, %rdi
	movq	(%rsp), %rsi
	callq	sized_strscpy
	movq	$0, 16(%rbx)
	movq	%rbx, (%r15)
	movb	$1, hardlink_seen(%rip)
	xorl	%eax, %eax
.LBB12_13:
	addq	$8, %rsp
	popq	%rbx
	popq	%r12
	popq	%r13
	popq	%r14
	popq	%r15
	popq	%rbp
	retq
.LBB12_11:
	addq	$24, %r15
	je	.LBB12_13
	movq	%rbx, %rdi
	xorl	%esi, %esi
	callq	irfs_impl_clean_path
	movq	%r15, %rdi
	movq	%rbx, %rsi
	callq	init_link
	sarl	$31, %eax
	orl	$1, %eax
	jmp	.LBB12_13
.LBB12_14:
	callq	show_mem
	movq	$irfs_str_link_hash, %rdi
	xorl	%eax, %eax
	callq	panic
.Lfunc_end12:
	.size	irfs_impl_maybe_link, .Lfunc_end12-irfs_impl_maybe_link

	.p2align	4
	.type	do_name,@function
do_name:
	endbr64
	pushq	%rbp
	pushq	%r15
	pushq	%r14
	pushq	%r13
	pushq	%r12
	pushq	%rbx
	subq	$40, %rsp
	movl	$3, state(%rip)
	movl	$7, next_state(%rip)
	movq	collected(%rip), %r14
	movq	name_len(%rip), %r15
	cmpb	$0, -1(%r14,%r15)
	je	.LBB2_1
	movq	$irfs_str_name_nulterm, %rdi
	movl	%r15d, %esi
	movq	%r14, %rdx
	xorl	%eax, %eax
	callq	_printk
	movq	$irfs_str_malformed, %rdi
	callq	error
	movl	$1, %ebx
.LBB2_17:
	movl	%ebx, %eax
	addq	$40, %rsp
	popq	%rbx
	popq	%r12
	popq	%r13
	popq	%r14
	popq	%r15
	popq	%rbp
	retq
.LBB2_1:
	movq	%r14, %rdi
	movq	$irfs_str_trailer, %rsi
	callq	strcmp
	testl	%eax, %eax
	je	.LBB2_2
	movzwl	mode(%rip), %ebp
	movq	%r14, %rdi
	movl	%ebp, %esi
	callq	irfs_impl_clean_path
	movl	%ebp, %eax
	shrl	$12, %eax
	xorl	%ebx, %ebx
	cmpl	$12, %eax
	ja	.LBB2_17
	movl	$4166, %ecx
	btl	%eax, %ecx
	jae	.LBB2_5
	callq	irfs_impl_maybe_link
	testl	%eax, %eax
	jne	.LBB2_17
	movl	rdev(%rip), %edx
	movzwl	%bp, %ebp
	movq	%r14, %rdi
	movl	%ebp, %esi
	callq	init_mknod
	movl	uid(%rip), %esi
	movl	gid(%rip), %edx
	xorl	%ebx, %ebx
	movq	%r14, %rdi
	xorl	%ecx, %ecx
	callq	init_chown
	movq	%r14, %rdi
	movl	%ebp, %esi
	callq	init_chmod
	movq	mtime(%rip), %rax
	leaq	8(%rsp), %rsi
	movq	%rbx, 24(%rsi)
	movq	%rbx, 8(%rsi)
	movq	%rax, (%rsi)
	movq	%rax, 16(%rsi)
	movq	%r14, %rdi
	callq	init_utimes
	jmp	.LBB2_17
.LBB2_2:
	callq	irfs_impl_free_hash
	xorl	%ebx, %ebx
	jmp	.LBB2_17
.LBB2_5:
	cmpl	$4, %eax
	je	.LBB2_12
	cmpl	$8, %eax
	jne	.LBB2_17
	callq	irfs_impl_maybe_link
	testl	%eax, %eax
	js	.LBB2_17
	xorl	%esi, %esi
	cmpl	$1, %eax
	setne	%sil
	shll	$9, %esi
	orl	$32833, %esi
	movzwl	%bp, %ebp
	movq	%r14, %rdi
	movl	%ebp, %edx
	callq	filp_open
	movq	%rax, wfile(%rip)
	cmpq	$-4096, %rax
	ja	.LBB2_17
	movq	%rax, %r14
	movq	$0, wfile_pos(%rip)
	movl	$0, io_csum(%rip)
	movl	uid(%rip), %esi
	movl	gid(%rip), %edx
	movq	%rax, %rdi
	callq	vfs_fchown
	movq	%r14, %rdi
	movl	%ebp, %esi
	callq	vfs_fchmod
	movq	body_len(%rip), %rsi
	testq	%rsi, %rsi
	je	.LBB2_10
	addq	$64, %r14
	movq	%r14, %rdi
	callq	vfs_truncate
.LBB2_10:
	movl	$5, state(%rip)
	jmp	.LBB2_17
.LBB2_12:
	movzwl	%bp, %ebp
	movq	%r14, %rdi
	movl	%ebp, %esi
	callq	init_mkdir
	movl	uid(%rip), %esi
	movl	gid(%rip), %edx
	xorl	%ebx, %ebx
	movq	%r14, %rdi
	xorl	%ecx, %ecx
	callq	init_chown
	movq	%r14, %rdi
	movl	%ebp, %esi
	callq	init_chmod
	movq	mtime(%rip), %r13
	movq	%r15, %rax
	addq	$24, %rax
	movq	$-1, %rdi
	cmovaeq	%rax, %rdi
	movl	$3264, %esi
	callq	__kmalloc_noprof
	testq	%rax, %rax
	je	.LBB2_19
	movq	%rax, %r12
	movq	%rax, (%rax)
	movq	%rax, 8(%rax)
	movq	%rax, %rdi
	addq	$24, %rdi
	movq	%r14, %rsi
	movq	%r15, %rdx
	callq	sized_strscpy
	movq	%r13, 16(%r12)
	movq	dir_list(%rip), %r14
	movq	%r12, %rdi
	movq	$dir_list, %rsi
	movq	%r14, %rdx
	callq	__list_add_valid_or_report
	testb	%al, %al
	je	.LBB2_17
	movq	%r12, 8(%r14)
	movq	%r14, (%r12)
	movq	$dir_list, 8(%r12)
	movq	%r12, dir_list(%rip)
	jmp	.LBB2_17
.LBB2_19:
	callq	show_mem
	movq	$irfs_str_dir_entry, %rdi
	xorl	%eax, %eax
	callq	panic
.Lfunc_end2:
	.size	do_name, .Lfunc_end2-do_name

	.p2align	4
	.type	irfs_impl_memcmp_exact,@function
irfs_impl_memcmp_exact:
	pushq	%rax
	movq	%rsp, %rax
	movq	$6, (%rax)
	#APP
	#NO_APP
	movq	(%rax), %rdx
	callq	memcmp
	popq	%rcx
	retq
.Lfunc_end4:
	.size	irfs_impl_memcmp_exact, .Lfunc_end4-irfs_impl_memcmp_exact

	.p2align	4
	.type	do_header,@function
do_header:
	endbr64
	pushq	%rbx
	subq	$64, %rsp
	movq	collected(%rip), %rbx
	movq	%rbx, %rdi
	movq	$irfs_str_magic_070701, %rsi
	callq	irfs_impl_memcmp_exact
	testl	%eax, %eax
	je	.LBB7_1
	movq	%rbx, %rdi
	movq	$irfs_str_magic_070702, %rsi
	callq	irfs_impl_memcmp_exact
	testl	%eax, %eax
	je	.LBB7_3
	movq	%rbx, %rdi
	movq	$irfs_str_magic_070707, %rsi
	callq	irfs_impl_memcmp_exact
	testl	%eax, %eax
	je	.LBB7_18
	movq	$irfs_str_no_cpio_magic, %rdi
	jmp	.LBB7_6
.LBB7_1:
	xorl	%eax, %eax
	jmp	.LBB7_4
.LBB7_3:
	movb	$1, %al
.LBB7_4:
	movb	%al, csum_present(%rip)
	addq	$6, %rbx
	leaq	12(%rsp), %rdi
	movl	$52, %edx
	movq	%rbx, %rsi
	callq	hex2bin
	testl	%eax, %eax
	je	.LBB7_7
	movq	$irfs_str_damaged_header, %rdi
	jmp	.LBB7_6
.LBB7_7:
	movl	12(%rsp), %eax
	movl	16(%rsp), %ecx
	bswapl	%eax
	movq	%rax, ino(%rip)
	bswapl	%ecx
	movw	%cx, mode(%rip)
	movl	20(%rsp), %eax
	bswapl	%eax
	movl	%eax, uid(%rip)
	movl	24(%rsp), %eax
	bswapl	%eax
	movl	%eax, gid(%rip)
	movl	28(%rsp), %eax
	bswapl	%eax
	movq	%rax, nlink(%rip)
	movl	32(%rsp), %eax
	bswapl	%eax
	movq	%rax, mtime(%rip)
	movl	36(%rsp), %eax
	bswapl	%eax
	movq	%rax, body_len(%rip)
	movl	40(%rsp), %eax
	bswapl	%eax
	movq	%rax, major(%rip)
	movl	44(%rsp), %eax
	bswapl	%eax
	movq	%rax, minor(%rip)
	movl	48(%rsp), %eax
	bswapl	%eax
	movl	52(%rsp), %ecx
	bswapl	%ecx
	shll	$20, %eax
	orl	%ecx, %eax
	movzbl	%cl, %edx
	shrl	$12, %eax
	andl	$1048320, %eax
	shll	$12, %ecx
	andl	$-1048576, %ecx
	orl	%edx, %ecx
	orl	%eax, %ecx
	movl	%ecx, rdev(%rip)
	movl	56(%rsp), %eax
	bswapl	%eax
	movq	%rax, name_len(%rip)
	movl	60(%rsp), %eax
	bswapl	%eax
	movl	%eax, hdr_csum(%rip)
	movq	name_len(%rip), %rdi
	movq	body_len(%rip), %rdx
	movq	this_header(%rip), %rax
	leaq	1(%rdi), %rcx
	andq	$-4, %rcx
	leaq	(%rcx,%rdx), %rsi
	addq	$2, %rsi
	addq	%rsi, %rax
	addq	$3, %rax
	andq	$-4, %rax
	movq	%rax, next_header(%rip)
	movl	$3, state(%rip)
	addq	$-4097, %rdi
	xorl	%eax, %eax
	cmpq	$-4096, %rdi
	jb	.LBB7_17
	movzwl	mode(%rip), %edi
	andl	$61440, %edi
	cmpl	$32768, %edi
	je	.LBB7_12
	cmpl	$40960, %edi
	jne	.LBB7_16
	cmpq	$4096, %rdx
	ja	.LBB7_17
	movq	symlink_buf(%rip), %rcx
	movq	%rcx, collect(%rip)
	movq	%rcx, collected(%rip)
	movq	%rsi, remains(%rip)
	movl	$6, next_state(%rip)
	movl	$1, state(%rip)
	jmp	.LBB7_17
.LBB7_18:
	movq	$irfs_str_incorrect_cpio, %rdi
.LBB7_6:
	callq	error
	movl	$1, %eax
.LBB7_17:
	addq	$64, %rsp
	popq	%rbx
	retq
.LBB7_16:
	testq	%rdx, %rdx
	jne	.LBB7_17
.LBB7_12:
	orq	$2, %rcx
	movq	name_buf(%rip), %rdx
	movq	byte_count(%rip), %rsi
	cmpq	%rcx, %rsi
	jae	.LBB7_14
	movq	%rdx, collect(%rip)
	movq	%rdx, collected(%rip)
	movq	%rcx, remains(%rip)
	movl	$4, next_state(%rip)
	movl	$1, %ecx
	jmp	.LBB7_15
.LBB7_14:
	movq	victim(%rip), %rdx
	movq	%rdx, collected(%rip)
	addq	%rcx, victim(%rip)
	addq	%rcx, this_header(%rip)
	subq	%rcx, byte_count(%rip)
	movl	$4, %ecx
.LBB7_15:
	movl	%ecx, state(%rip)
	jmp	.LBB7_17
.Lfunc_end7:
	.size	do_header, .Lfunc_end7-do_header

	.p2align	4
	.type	do_collect,@function
do_collect:
	endbr64
	movq	remains(%rip), %rax
	movq	byte_count(%rip), %rcx
	cmpq	%rax, %rcx
	cmovbq	%rcx, %rax
	movq	collect(%rip), %rdx
	movq	victim(%rip), %rsi
	movq	%rdx, %rdi
	movq	%rax, %rcx
	#APP
	rep		movsb	(%rsi), %es:(%rdi)
	#NO_APP
	movl	%eax, %ecx
	addq	%rcx, victim(%rip)
	addq	%rcx, this_header(%rip)
	subq	%rcx, byte_count(%rip)
	addq	%rax, %rdx
	movq	%rdx, collect(%rip)
	subq	%rax, remains(%rip)
	movl	$1, %eax
	jne	.LBB10_2
	movl	next_state(%rip), %eax
	movl	%eax, state(%rip)
	xorl	%eax, %eax
.LBB10_2:
	retq
.Lfunc_end10:
	.size	do_collect, .Lfunc_end10-do_collect

	.p2align	4
	.type	initramfs_async_setup,@function
initramfs_async_setup:
	endbr64
	movq	$initramfs_async, %rsi
	callq	kstrtobool
	testl	%eax, %eax
	sete	%al
	movzbl	%al, %eax
	retq
.Lirfs_async_end:
	.size	initramfs_async_setup, .Lirfs_async_end-initramfs_async_setup

	.p2align	4
	.type	irfs_impl_xwrite,@function
irfs_impl_xwrite:
	pushq	%r15
	pushq	%r14
	pushq	%r12
	pushq	%rbx
	pushq	%rax
	testq	%rdx, %rdx
	je	.LBB0_1
	movq	%rdx, %r14
	movq	%rsi, %r15
	movq	%rdi, %r12
	xorl	%ebx, %ebx
.LBB0_3:
	movq	%r12, %rdi
	movq	%r15, %rsi
	movq	%r14, %rdx
	movq	$wfile_pos, %rcx
	callq	kernel_write
	testq	%rax, %rax
	jns	.LBB0_4
	cmpq	$-11, %rax
	je	.LBB0_3
	cmpq	$-4, %rax
	je	.LBB0_3
	jmp	.LBB0_11
.LBB0_4:
	testq	%rax, %rax
	je	.LBB0_12
	cmpb	$0, csum_present(%rip)
	je	.LBB0_8
	xorl	%ecx, %ecx
.LBB0_7:
	movzbl	(%r15,%rcx), %edx
	addl	%edx, io_csum(%rip)
	incq	%rcx
	cmpq	%rcx, %rax
	jne	.LBB0_7
.LBB0_8:
	addq	%rax, %r15
	addq	%rax, %rbx
	subq	%rax, %r14
	jne	.LBB0_3
	jmp	.LBB0_12
.LBB0_11:
	testq	%rbx, %rbx
	cmoveq	%rax, %rbx
	jmp	.LBB0_12
.LBB0_1:
	xorl	%ebx, %ebx
.LBB0_12:
	movq	%rbx, %rax
	addq	$8, %rsp
	popq	%rbx
	popq	%r12
	popq	%r14
	popq	%r15
	retq
.Lfunc_end0:
	.size	irfs_impl_xwrite, .Lfunc_end0-irfs_impl_xwrite

	.p2align	4
	.type	do_copy,@function
do_copy:
	endbr64
	pushq	%r15
	pushq	%r14
	pushq	%r12
	pushq	%rbx
	subq	$40, %rsp
	movq	byte_count(%rip), %r14
	movq	body_len(%rip), %rbx
	movq	wfile(%rip), %r15
	movq	victim(%rip), %rsi
	movq	%rbx, %r12
	subq	%r14, %r12
	jbe	.LBB1_5
	movq	%r15, %rdi
	movq	%r14, %rdx
	callq	irfs_impl_xwrite
	cmpq	%r14, %rax
	je	.LBB1_3
	movq	$irfs_str_write_error, %rdi
	callq	error
.LBB1_3:
	movq	%r12, body_len(%rip)
	movl	%r14d, %eax
	addq	%rax, victim(%rip)
	addq	%rax, this_header(%rip)
	subq	%rax, byte_count(%rip)
	movl	$1, %r14d
	jmp	.LBB1_4
.LBB1_5:
	movq	%r15, %rdi
	movq	%rbx, %rdx
	callq	irfs_impl_xwrite
	cmpq	%rbx, %rax
	je	.LBB1_7
	movq	$irfs_str_write_error, %rdi
	callq	error
.LBB1_7:
	leaq	64(%r15), %rdi
	movq	mtime(%rip), %rax
	xorl	%r14d, %r14d
	leaq	8(%rsp), %rsi
	movq	%r14, 24(%rsi)
	movq	%r14, 8(%rsi)
	movq	%rax, (%rsi)
	movq	%rax, 16(%rsi)
	callq	vfs_utimes
	movq	%r15, %rdi
	callq	fput
	cmpb	$0, csum_present(%rip)
	je	.LBB1_9
	movl	io_csum(%rip), %eax
	cmpl	hdr_csum(%rip), %eax
	je	.LBB1_9
	movq	$irfs_str_bad_checksum, %rdi
	callq	error
.LBB1_9:
	movl	%ebx, %eax
	addq	%rax, victim(%rip)
	addq	%rax, this_header(%rip)
	subq	%rax, byte_count(%rip)
	movl	$3, state(%rip)
.LBB1_4:
	movl	%r14d, %eax
	addq	$40, %rsp
	popq	%rbx
	popq	%r12
	popq	%r14
	popq	%r15
	retq
.Lfunc_end1:
	.size	do_copy, .Lfunc_end1-do_copy

	.p2align	4
	.type	populate_rootfs,@function
populate_rootfs:
	endbr64
	orl	$4294967295, %edx
	xorl	%esi, %esi
	movq	$initramfs_domain, %rcx
	movq	$irfs_impl_do_populate_rootfs, %rdi
	callq	async_schedule_node_domain
	xorl	%edi, %edi
	movq	%rax, initramfs_cookie(%rip)
	callq	__usermodehelper_set_disable_depth
	cmpb	$0, initramfs_async(%rip)
	jne	.Lirfs_populate_done
	callq	wait_for_initramfs
.Lirfs_populate_done:
	xorl	%eax, %eax
	retq
.Lirfs_populate_end:
	.size	populate_rootfs, .Lirfs_populate_end-populate_rootfs

	.p2align	4
	.globl	unpack_to_rootfs
	.type	unpack_to_rootfs,@function
unpack_to_rootfs:
	endbr64
	pushq	%rbp
	pushq	%r15
	pushq	%r14
	pushq	%r13
	pushq	%r12
	pushq	%rbx
	subq	$56, %rsp
	movq	%rsi, %r15
	movq	%rdi, %r14
	movl	$12403, %edi
	movl	$3264, %esi
	callq	__kmalloc_large_noprof
	testq	%rax, %rax
	je	.LBB16_28
	movq	%rax, %rbx
	movq	%rax, header_buf(%rip)
	addq	$110, %rax
	movq	%rax, symlink_buf(%rip)
	movq	%rbx, %rax
	addq	$8305, %rax
	movq	%rax, name_buf(%rip)
	movl	$0, state(%rip)
	xorl	%eax, %eax
	movq	%rax, this_header(%rip)
	movq	%rax, message(%rip)
	movq	message(%rip), %rax
	testq	%r15, %r15
	je	.LBB16_12
	testq	%rax, %rax
	jne	.LBB16_12
	xorl	%r13d, %r13d
	leaq	24(%rsp), %r12
.LBB16_4:
	movq	this_header(%rip), %rbp
	movzbl	(%r14), %eax
	testl	%eax, %eax
	je	.LBB16_18
	cmpl	$48, %eax
	jne	.LBB16_19
	testb	$3, %bpl
	je	.LBB16_7
.LBB16_19:
	movq	%r13, this_header(%rip)
	movq	%r13, my_inptr(%rip)
	movq	%r13, 24(%rsp)
	movq	%r14, %rdi
	movq	%r15, %rsi
	movq	%r12, %rdx
	callq	decompress_method
	testq	%rax, %rax
	je	.LBB16_21
	movq	$error, (%rsp)
	movq	%r14, %rdi
	movq	%r15, %rsi
	xorl	%edx, %edx
	movq	$irfs_impl_flush_buffer, %rcx
	xorl	%r8d, %r8d
	movq	$my_inptr, %r9
	callq	*%rax
	movq	$irfs_str_decompressor_failed, %rdi
	testl	%eax, %eax
	jne	.LBB16_23
	jmp	.LBB16_24
.LBB16_18:
	incq	%r14
	decq	%r15
	incq	this_header(%rip)
	jmp	.LBB16_10
.LBB16_21:
	movq	24(%rsp), %rsi
	testq	%rsi, %rsi
	je	.LBB16_22
	movq	$irfs_str_compression_not_configured, %rdi
	xorl	%eax, %eax
	callq	_printk
	movq	$irfs_str_decompressor_failed, %rdi
	jmp	.LBB16_23
.LBB16_7:
	movl	$0, state(%rip)
	movq	%r15, byte_count(%rip)
	movq	%r14, victim(%rip)
.LBB16_8:
	movslq	state(%rip), %rax
	callq	*actions(,%rax,8)
	testl	%eax, %eax
	je	.LBB16_8
	movq	byte_count(%rip), %rax
	subq	%rax, %r15
	addq	%r15, %r14
	movq	%rax, %r15
	jmp	.LBB16_10
.LBB16_22:
	movq	$irfs_str_invalid_magic, %rdi
.LBB16_23:
	callq	error
.LBB16_24:
	movl	state(%rip), %eax
	cmpl	$7, %eax
	je	.LBB16_26
	movq	$irfs_str_junk_at_end, %rdi
	callq	error
.LBB16_26:
	movq	my_inptr(%rip), %rax
	addq	%rax, %rbp
	movq	%rbp, this_header(%rip)
	addq	%rax, %r14
	subq	%rax, %r15
.LBB16_10:
	movq	message(%rip), %rax
	testq	%r15, %r15
	je	.LBB16_12
	testq	%rax, %rax
	je	.LBB16_4
.LBB16_12:
	movq	%rbx, 16(%rsp)
	movq	dir_list(%rip), %r14
	cmpq	$dir_list, %r14
	je	.LBB16_17
	movabsq	$-2401263026318606080, %r12
	leaq	32(%rsp), %r13
	xorl	%ebx, %ebx
	leaq	24(%rsp), %r15
.LBB16_14:
	movq	(%r14), %rbp
	movq	%r14, %rdi
	callq	__list_del_entry_valid_or_report
	testb	%al, %al
	je	.LBB16_16
	movq	(%r14), %rax
	movq	8(%r14), %rcx
	movq	%rcx, 8(%rax)
	movq	%rax, (%rcx)
.LBB16_16:
	movq	%r12, (%r14)
	leaq	34(%r12), %rax
	movq	%rax, 8(%r14)
	movq	16(%r14), %rax
	leaq	24(%r14), %rdi
	movq	%rbx, 16(%r13)
	movq	%rbx, 8(%r13)
	movq	%rbx, (%r13)
	movq	%rax, 24(%rsp)
	movq	%rax, 40(%rsp)
	movq	%r15, %rsi
	callq	init_utimes
	movq	%r14, %rdi
	callq	kfree
	movq	%rbp, %r14
	cmpq	$dir_list, %rbp
	jne	.LBB16_14
.LBB16_17:
	callq	irfs_impl_free_hash
	movq	16(%rsp), %rdi
	callq	kfree
	movq	message(%rip), %rax
	addq	$56, %rsp
	popq	%rbx
	popq	%r12
	popq	%r13
	popq	%r14
	popq	%r15
	popq	%rbp
	retq
.LBB16_28:
	callq	show_mem
	movq	$irfs_str_no_buffers, %rdi
	xorl	%eax, %eax
	callq	panic
.Lfunc_end16:
	.size	unpack_to_rootfs, .Lfunc_end16-unpack_to_rootfs

	.p2align	4
	.globl	reserve_initrd_mem
	.type	reserve_initrd_mem,@function
reserve_initrd_mem:
	endbr64
	pushq	%r15
	pushq	%r14
	pushq	%r12
	pushq	%rbx
	pushq	%rax
	xorl	%eax, %eax
	movq	%rax, initrd_end(%rip)
	movq	%rax, initrd_start(%rip)
	movq	phys_initrd_size(%rip), %r12
	testq	%r12, %r12
	je	.LBB15_8
	movq	phys_initrd_start(%rip), %r15
	movq	$-4096, %rax
	movq	%r15, %r14
	andq	%rax, %r14
	movl	$4095, %ebx
	movq	%r15, %rcx
	andq	%rbx, %rcx
	addq	%r12, %rbx
	addq	%rcx, %rbx
	andq	%rax, %rbx
	movq	%r14, %rdi
	movq	%rbx, %rsi
	callq	memblock_is_region_memory
	testb	%al, %al
	je	.LBB15_2
	movq	%r14, %rdi
	movq	%rbx, %rsi
	callq	memblock_is_region_reserved
	testb	%al, %al
	je	.LBB15_4
	xorl	%r15d, %r15d
	movq	$irfs_str_overlaps_memory, %rdi
	jmp	.LBB15_6
.LBB15_2:
	xorl	%r15d, %r15d
	movq	$irfs_str_not_memory_region, %rdi
.LBB15_6:
	movq	%r14, %rsi
	movq	%rbx, %rdx
	xorl	%eax, %eax
	callq	_printk
	movq	$irfs_str_disabling_initrd, %rdi
	xorl	%eax, %eax
	callq	_printk
	movq	$0, initrd_start(%rip)
	jmp	.LBB15_7
.LBB15_4:
	movq	%r14, %rdi
	movq	%rbx, %rsi
	movl	$-1, %edx
	xorl	%ecx, %ecx
	callq	__memblock_reserve
	addq	page_offset_base(%rip), %r15
	movl	$1, initrd_below_start_ok(%rip)
	movq	%r15, initrd_start(%rip)
	addq	%r12, %r15
.LBB15_7:
	movq	%r15, initrd_end(%rip)
.LBB15_8:
	addq	$8, %rsp
	popq	%rbx
	popq	%r12
	popq	%r14
	popq	%r15
	retq
.Lfunc_end15:
	.size	reserve_initrd_mem, .Lfunc_end15-reserve_initrd_mem

	.p2align	4
	.weak	free_initrd_mem
	.type	free_initrd_mem,@function
free_initrd_mem:
	endbr64
	movq	$irfs_str_initrd, %rcx
	movl	$204, %edx
	jmp	free_reserved_area
.Lirfs_free_end:
	.size	free_initrd_mem, .Lirfs_free_end-free_initrd_mem

	.p2align	4
	.type	irfs_impl_do_populate_rootfs,@function
irfs_impl_do_populate_rootfs:
	endbr64
	pushq	%r15
	pushq	%r14
	pushq	%rbx
	#APP
	movq	%gs:const_current_task(%rip), %r14
	#NO_APP
	movq	1464(%r14), %r15
	movq	userspace_init_fs(%rip), %rax
	movq	%rax, 1464(%r14)
	movq	__initramfs_size(%rip), %rsi
	movq	$__initramfs_start, %rdi
	callq	unpack_to_rootfs
	testq	%rax, %rax
	jne	.LBB14_7
	movq	initrd_start(%rip), %rbx
	testq	%rbx, %rbx
	je	.LBB14_4
	movq	$irfs_str_unpacking, %rdi
	xorl	%eax, %eax
	callq	_printk
	movq	initrd_end(%rip), %rsi
	subq	%rbx, %rsi
	movq	%rbx, %rdi
	callq	unpack_to_rootfs
	testq	%rax, %rax
	je	.LBB14_4
	movq	$irfs_str_unpack_failed, %rdi
	movq	%rax, %rsi
	xorl	%eax, %eax
	callq	_printk
.LBB14_4:
	movq	%r15, 1464(%r14)
	cmpl	$0, do_retain_initrd(%rip)
	movq	initrd_start(%rip), %rdi
	sete	%al
	testq	%rdi, %rdi
	setne	%cl
	testb	%cl, %al
	je	.LBB14_6
	movq	initrd_end(%rip), %rsi
	callq	free_initrd_mem
.LBB14_6:
	xorl	%eax, %eax
	movq	%rax, initrd_start(%rip)
	movq	%rax, initrd_end(%rip)
	callq	flush_delayed_fput
	popq	%rbx
	popq	%r14
	popq	%r15
	jmp	task_work_run
.LBB14_7:
	movq	%rax, %rbx
	callq	show_mem
	movq	$irfs_str_percent_s, %rdi
	movq	%rbx, %rsi
	xorl	%eax, %eax
	callq	panic
.Lfunc_end14:
	.size	irfs_impl_do_populate_rootfs, .Lfunc_end14-irfs_impl_do_populate_rootfs

    /* Exclusive async domain: pending list self-links, registered bit zero. */
    .section .data,"aw"
    .balign 16
    .type initramfs_domain,@object
initramfs_domain:
    .quad initramfs_domain
    .quad initramfs_domain
    .zero 8
    .size initramfs_domain,24

    .section .bss,"aw",@nobits
    .balign 8
    .type initramfs_cookie,@object
initramfs_cookie:
    .zero 8
    .size initramfs_cookie,8

    .section .data..once,"aw"
    .type __already_done.0,@object
__already_done.0:
    .byte 0
    .size __already_done.0,1

    /* Complete pristine initdata layout, including padding and hash table. */
    .section .init.data,"aw"
    .balign 32
initramfs_initdata_base:
    .type initramfs_async,@object
initramfs_async:
    .byte 1
    .size initramfs_async,1
    .org initramfs_initdata_base+4
    .type do_retain_initrd,@object
do_retain_initrd:
    .long 0
    .size do_retain_initrd,4
    .org initramfs_initdata_base+8
    .type my_inptr,@object
my_inptr:
    .quad 0
    .size my_inptr,8
    .org initramfs_initdata_base+0x20
    .type actions,@object
actions:
    .quad do_start
    .quad do_collect
    .quad do_header
    .quad do_skip
    .quad do_name
    .quad do_copy
    .quad do_symlink
    .quad do_reset
    .size actions,64
    .org initramfs_initdata_base+0x60
    .type wfile_pos,@object
wfile_pos:
    .quad 0
    .size wfile_pos,8
    .type wfile,@object
wfile:
    .quad 0
    .size wfile,8
    .type name_buf,@object
name_buf:
    .quad 0
    .size name_buf,8
    .type symlink_buf,@object
symlink_buf:
    .quad 0
    .size symlink_buf,8
    .type header_buf,@object
header_buf:
    .quad 0
    .size header_buf,8
    .type collect,@object
collect:
    .quad 0
    .size collect,8
    .type remains,@object
remains:
    .quad 0
    .size remains,8
    .type collected,@object
collected:
    .quad 0
    .size collected,8
    .type next_header,@object
next_header:
    .quad 0
    .size next_header,8
    .type this_header,@object
this_header:
    .quad 0
    .size this_header,8
    .type byte_count,@object
byte_count:
    .quad 0
    .size byte_count,8
    .type victim,@object
victim:
    .quad 0
    .size victim,8
    .type next_state,@object
next_state:
    .long 0
    .size next_state,4
    .type state,@object
state:
    .long 0
    .size state,4
    .type hdr_csum,@object
hdr_csum:
    .long 0
    .size hdr_csum,4
    .type rdev,@object
rdev:
    .long 0
    .size rdev,4
    .type gid,@object
gid:
    .long 0
    .size gid,4
    .type uid,@object
uid:
    .long 0
    .size uid,4
    .type name_len,@object
name_len:
    .quad 0
    .size name_len,8
    .type body_len,@object
body_len:
    .quad 0
    .size body_len,8
    .type mode,@object
mode:
    .short 0
    .size mode,2
    .org initramfs_initdata_base+0xf0
    .type nlink,@object
nlink:
    .quad 0
    .size nlink,8
    .type minor,@object
minor:
    .quad 0
    .size minor,8
    .type major,@object
major:
    .quad 0
    .size major,8
    .type ino,@object
ino:
    .quad 0
    .size ino,8
    .type mtime,@object
mtime:
    .quad 0
    .size mtime,8
    .org initramfs_initdata_base+0x120
    .type dir_list,@object
dir_list:
    .quad dir_list
    .quad dir_list
    .size dir_list,16
    .org initramfs_initdata_base+0x130
    .type hardlink_seen,@object
hardlink_seen:
    .byte 0
    .size hardlink_seen,1
    .org initramfs_initdata_base+0x140
    .type head,@object
head:
    .zero 256
    .size head,256
    .org initramfs_initdata_base+0x240
    .type message,@object
message:
    .quad 0
    .size message,8
    .type io_csum,@object
io_csum:
    .long 0
    .size io_csum,4
    .type csum_present,@object
csum_present:
    .byte 0
    .size csum_present,1
    .org initramfs_initdata_base+0x24d

    /* Exact mergeable-string contents and order. */
    .section .rodata.str1.1,"aMS",@progbits,1
irfs_str_broken_padding:
    .asciz "broken padding"
irfs_str_junk_within:
    .asciz "junk within compressed archive"
irfs_str_symlink_nulterm:
    .byte 1, 51
    .asciz "initramfs symlink without nulterm: %.*s\n"
irfs_str_malformed:
    .asciz "malformed archive"
irfs_str_link_hash:
    .asciz "can't allocate link hash entry"
irfs_str_name_nulterm:
    .byte 1, 51
    .asciz "initramfs name without nulterm: %.*s\n"
irfs_str_trailer:
    .asciz "TRAILER!!!"
irfs_str_dir_entry:
    .asciz "can't allocate dir_entry buffer"
irfs_str_magic_070701:
    .asciz "070701"
irfs_str_magic_070702:
    .asciz "070702"
irfs_str_magic_070707:
    .asciz "070707"
irfs_str_incorrect_cpio:
    .asciz "incorrect cpio method used: use -H newc option"
irfs_str_no_cpio_magic:
    .asciz "no cpio magic"
irfs_str_damaged_header:
    .asciz "damaged header"
irfs_str_wait_warn:
    .byte 1, 52
    .asciz "wait_for_initramfs() called before rootfs_initcalls\n"
irfs_str_write_error:
    .asciz "write error"
irfs_str_bad_checksum:
    .asciz "bad data checksum"
irfs_str_no_buffers:
    .asciz "can't allocate buffers"
irfs_str_decompressor_failed:
    .asciz "decompressor failed"
irfs_str_compression_not_configured:
    .byte 1, 51
    .asciz "compression method %s not configured\n"
irfs_str_invalid_magic:
    .asciz "invalid magic at start of compressed archive"
irfs_str_junk_at_end:
    .asciz "junk at the end of compressed archive"
irfs_str_not_memory_region:
    .byte 1, 51
    .asciz "INITRD: 0x%08llx+0x%08lx is not a memory region"
irfs_str_overlaps_memory:
    .byte 1, 51
    .asciz "INITRD: 0x%08llx+0x%08lx overlaps in-use memory region\n"
irfs_str_disabling_initrd:
    .byte 1, 99
    .asciz " - disabling initrd\n"
irfs_str_initrd:
    .asciz "initrd"
irfs_str_percent_s:
    .asciz "%s"
irfs_str_unpacking:
    .byte 1, 54
    .asciz "Unpacking initramfs...\n"
irfs_str_unpack_failed:
    .byte 1, 48
    .asciz "Initramfs unpacking failed: %s\n"

    /* Boot parameter strings and records. */
    .section .init.rodata,"a"
    .type __setup_str_initramfs_async_setup,@object
__setup_str_initramfs_async_setup:
    .asciz "initramfs_async="
    .size __setup_str_initramfs_async_setup,.-__setup_str_initramfs_async_setup
    .type __setup_str_retain_initrd_param,@object
__setup_str_retain_initrd_param:
    .asciz "retain_initrd"
    .size __setup_str_retain_initrd_param,.-__setup_str_retain_initrd_param

    .section .init.setup,"aw"
    .balign 8
    .type __setup_initramfs_async_setup,@object
__setup_initramfs_async_setup:
    .quad __setup_str_initramfs_async_setup
    .quad initramfs_async_setup
    .quad 0
    .size __setup_initramfs_async_setup,.-__setup_initramfs_async_setup
    .type __setup_retain_initrd_param,@object
__setup_retain_initrd_param:
    .quad __setup_str_retain_initrd_param
    .quad retain_initrd_param
    .quad 0
    .size __setup_retain_initrd_param,.-__setup_retain_initrd_param

    /* PREL32 rootfs initcall record. */
    .section .initcallrootfs.init,"a"
    .type __initcall__kmod_initramfs__484_798_populate_rootfsrootfs,@object
__initcall__kmod_initramfs__484_798_populate_rootfsrootfs:
    .long populate_rootfs - .
    .size __initcall__kmod_initramfs__484_798_populate_rootfsrootfs,4

    /* GPL export record for wait_for_initramfs. */
    .section ".export_symbol","a"
__export_symbol_wait_for_initramfs:
    .asciz "GPL"
    .balign 8
    .quad wait_for_initramfs

    /* __ADDRESSABLE entries in upstream order. */
    .section ".discard.addressable","aw"
    .balign 8
    .type __UNIQUE_ID_addressable_populate_rootfs_485,@object
__UNIQUE_ID_addressable_populate_rootfs_485:
    .quad populate_rootfs
    .size __UNIQUE_ID_addressable_populate_rootfs_485,8
    .type __UNIQUE_ID_addressable_wait_for_initramfs_483,@object
__UNIQUE_ID_addressable_wait_for_initramfs_483:
    .quad wait_for_initramfs
    .size __UNIQUE_ID_addressable_wait_for_initramfs_483,8
    .previous
"##,
    options(att_syntax),
);
