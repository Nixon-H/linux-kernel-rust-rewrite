# Realigning trampolines for variadic interpositions.
#
# Kernel objects are built with -mpreferred-stack-boundary=3 (8-byte stack
# alignment) and without SSE, so they neither keep the 16-byte userspace ABI
# stack alignment nor set al for variadic calls.  A glibc or GCC-compiled
# variadic callee crashes on the resulting movaps prologue.  These
# trampolines realign the stack to 16 bytes, zero al so the callee prologue
# skips its xmm saves, and forward all argument registers untouched.
#
# All variadic format strings used by the units under test pass every
# argument in registers (at most four variadic arguments), so no stack
# argument copying is required.
	.text
	.globl	snprintf
	.type	snprintf, @function
snprintf:
	push	%rbp
	mov	%rsp, %rbp
	and	$-16, %rsp
	xor	%eax, %eax
	call	snprintf_impl
	mov	%rbp, %rsp
	pop	%rbp
	ret
	.size	snprintf, .-snprintf

	.globl	_printk
	.type	_printk, @function
_printk:
	push	%rbp
	mov	%rsp, %rbp
	and	$-16, %rsp
	xor	%eax, %eax
	call	_printk_impl
	mov	%rbp, %rsp
	pop	%rbp
	ret
	.size	_printk, .-_printk
	.section	.note.GNU-stack,"",@progbits
