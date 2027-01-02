savedcmd_kernel/rcu/tree.o := gcc -Wp,-MMD,kernel/rcu/.tree.o.d -nostdinc -I/home/nixon/kernel-build-env/tree/arch/x86/include -I./arch/x86/include/generated -I/home/nixon/kernel-build-env/tree/include -I./include -I/home/nixon/kernel-build-env/tree/arch/x86/include/uapi -I./arch/x86/include/generated/uapi -I/home/nixon/kernel-build-env/tree/include/uapi -I./include/generated/uapi -include /home/nixon/kernel-build-env/tree/include/linux/compiler-version.h -include /home/nixon/kernel-build-env/tree/include/linux/kconfig.h -include /home/nixon/kernel-build-env/tree/include/linux/compiler_types.h -D__KERNEL__ -fmacro-prefix-map=/home/nixon/kernel-build-env/tree/= -fshort-wchar -funsigned-char -fno-common -fno-PIE -fno-strict-aliasing -std=gnu11 -fms-extensions -mno-sse -mno-mmx -mno-sse2 -mno-3dnow -mno-avx -mno-sse4a -fcf-protection=branch -fno-jump-tables -m64 -falign-jumps=1 -falign-loops=1 -mno-80387 -mno-fp-ret-in-387 -mpreferred-stack-boundary=3 -mskip-rax-setup -march=x86-64 -mtune=generic -mno-red-zone -mcmodel=kernel -Wno-sign-compare -fno-asynchronous-unwind-tables -fno-delete-null-pointer-checks -Os -fno-allow-store-data-races -fno-stack-protector -fomit-frame-pointer -fno-stack-clash-protection -fmin-function-alignment=16 -fstrict-flex-arrays=3 -fno-strict-overflow -fno-stack-check -fconserve-stack -fno-builtin-wcslen -Wall -Wextra -Wundef -Werror=implicit-function-declaration -Werror=implicit-int -Werror=return-type -Werror=strict-prototypes -Wno-format-security -Wno-trigraphs -Wno-frame-address -Wno-address-of-packed-member -Wmissing-declarations -Wmissing-prototypes -Wframe-larger-than=1280 -Wno-main -Wno-type-limits -Wno-dangling-pointer -Wvla-larger-than=1 -Wno-pointer-sign -Wcast-function-type -Wno-array-bounds -Wno-stringop-overflow -Wno-alloc-size-larger-than -Wimplicit-fallthrough=5 -Werror=date-time -Werror=incompatible-pointer-types -Werror=designated-init -Wenum-conversion -Wunused -Wno-unused-but-set-variable -Wno-unused-const-variable -Wno-packed-not-aligned -Wno-format-overflow -Wno-format-truncation -Wno-stringop-truncation -Wno-override-init -Wno-missing-field-initializers -Wno-shift-negative-value -Wno-maybe-uninitialized -Wno-sign-compare -Wno-unused-parameter -I/home/nixon/kernel-build-env/tree/kernel/rcu -Ikernel/rcu    -DKBUILD_MODFILE='"kernel/rcu/tree"' -DKBUILD_BASENAME='"tree"' -DKBUILD_MODNAME='"tree"' -D__KBUILD_MODNAME=tree -c -o kernel/rcu/tree.o /home/nixon/kernel-build-env/tree/kernel/rcu/tree.c  

source_kernel/rcu/tree.o := /home/nixon/kernel-build-env/tree/kernel/rcu/tree.c

deps_kernel/rcu/tree.o := \
    $(wildcard include/config/RCU_NOCB_CPU) \
    $(wildcard include/config/PREEMPT_RT) \
    $(wildcard include/config/RCU_NOCB_CPU_CB_BOOST) \
    $(wildcard include/config/RCU_BOOST) \
    $(wildcard include/config/RCU_STRICT_GRACE_PERIOD) \
    $(wildcard include/config/NO_HZ_FULL) \
    $(wildcard include/config/GENERIC_ENTRY) \
    $(wildcard include/config/VIRT_XFER_TO_GUEST_WORK) \
    $(wildcard include/config/PROVE_RCU) \
    $(wildcard include/config/PREEMPT) \
    $(wildcard include/config/IRQ_WORK) \
    $(wildcard include/config/RCU_TORTURE_TEST) \
    $(wildcard include/config/PREEMPT_RCU) \
    $(wildcard include/config/RCU_DOUBLE_CHECK_CB_TIME) \
    $(wildcard include/config/DEBUG_OBJECTS_RCU_HEAD) \
    $(wildcard include/config/PREEMPT_COUNT) \
    $(wildcard include/config/RCU_LAZY) \
    $(wildcard include/config/RCU_LAZY_DEFAULT_OFF) \
    $(wildcard include/config/SMP) \
    $(wildcard include/config/PREEMPTION) \
    $(wildcard include/config/HOTPLUG_CPU) \
    $(wildcard include/config/RCU_EXP_KTHREAD) \
  /home/nixon/kernel-build-env/tree/include/linux/compiler-version.h \
    $(wildcard include/config/CC_VERSION_TEXT) \
  /home/nixon/kernel-build-env/tree/include/linux/kconfig.h \
    $(wildcard include/config/CPU_BIG_ENDIAN) \
    $(wildcard include/config/BOOGER) \
    $(wildcard include/config/FOO) \
  /home/nixon/kernel-build-env/tree/include/linux/compiler_types.h \
    $(wildcard include/config/DEBUG_INFO_BTF) \
    $(wildcard include/config/PAHOLE_HAS_BTF_TAG) \
    $(wildcard include/config/FUNCTION_ALIGNMENT) \
    $(wildcard include/config/CC_HAS_SANE_FUNCTION_ALIGNMENT) \
    $(wildcard include/config/X86_64) \
    $(wildcard include/config/ARM64) \
    $(wildcard include/config/LD_DEAD_CODE_DATA_ELIMINATION) \
    $(wildcard include/config/LTO_CLANG) \
    $(wildcard include/config/HAVE_ARCH_COMPILER_H) \
    $(wildcard include/config/KCSAN) \
    $(wildcard include/config/CC_HAS_ASSUME) \
    $(wildcard include/config/CC_HAS_COUNTED_BY) \
    $(wildcard include/config/FORTIFY_SOURCE) \
    $(wildcard include/config/UBSAN_BOUNDS) \
    $(wildcard include/config/CC_HAS_COUNTED_BY_PTR) \
    $(wildcard include/config/CC_HAS_MULTIDIMENSIONAL_NONSTRING) \
    $(wildcard include/config/CFI) \
    $(wildcard include/config/ARCH_USES_CFI_GENERIC_LLVM_PASS) \
    $(wildcard include/config/CC_HAS_BROKEN_COUNTED_BY_REF) \
    $(wildcard include/config/CC_HAS_ASM_INLINE) \
  /home/nixon/kernel-build-env/tree/include/linux/compiler-context-analysis.h \
  /home/nixon/kernel-build-env/tree/include/linux/compiler_attributes.h \
  /home/nixon/kernel-build-env/tree/include/linux/compiler-gcc.h \
    $(wildcard include/config/ARCH_USE_BUILTIN_BSWAP) \
    $(wildcard include/config/SHADOW_CALL_STACK) \
    $(wildcard include/config/KCOV) \
    $(wildcard include/config/CC_HAS_TYPEOF_UNQUAL) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/percpu_types.h \
    $(wildcard include/config/CC_HAS_NAMED_AS) \
    $(wildcard include/config/USE_X86_SEG_SUPPORT) \
  /home/nixon/kernel-build-env/tree/include/asm-generic/percpu_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/types.h \
    $(wildcard include/config/HAVE_UID16) \
    $(wildcard include/config/UID16) \
    $(wildcard include/config/ARCH_DMA_ADDR_T_64BIT) \
    $(wildcard include/config/PHYS_ADDR_T_64BIT) \
    $(wildcard include/config/64BIT) \
    $(wildcard include/config/ARCH_32BIT_USTAT_F_TINODE) \
    $(wildcard include/config/KVFREE_RCU_BATCHED) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/types.h \
  arch/x86/include/generated/uapi/asm/types.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/types.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/int-ll64.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/int-ll64.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/bitsperlong.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/bitsperlong.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/bitsperlong.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/posix_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/stddef.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/stddef.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/posix_types.h \
    $(wildcard include/config/X86_32) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/posix_types_64.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/posix_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/kernel.h \
    $(wildcard include/config/PREEMPT_VOLUNTARY_BUILD) \
    $(wildcard include/config/PREEMPT_DYNAMIC) \
    $(wildcard include/config/HAVE_PREEMPT_DYNAMIC_CALL) \
    $(wildcard include/config/HAVE_PREEMPT_DYNAMIC_KEY) \
    $(wildcard include/config/PREEMPT_) \
    $(wildcard include/config/DEBUG_ATOMIC_SLEEP) \
    $(wildcard include/config/MMU) \
    $(wildcard include/config/PROVE_LOCKING) \
    $(wildcard include/config/DYNAMIC_FTRACE) \
  /home/nixon/kernel-build-env/tree/include/linux/stdarg.h \
  /home/nixon/kernel-build-env/tree/include/linux/align.h \
  /home/nixon/kernel-build-env/tree/include/vdso/align.h \
  /home/nixon/kernel-build-env/tree/include/vdso/const.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/const.h \
  /home/nixon/kernel-build-env/tree/include/linux/array_size.h \
  /home/nixon/kernel-build-env/tree/include/linux/compiler.h \
    $(wildcard include/config/TRACE_BRANCH_PROFILING) \
    $(wildcard include/config/PROFILE_ALL_BRANCHES) \
    $(wildcard include/config/OBJTOOL) \
  arch/x86/include/generated/asm/rwonce.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/rwonce.h \
  /home/nixon/kernel-build-env/tree/include/linux/kasan-checks.h \
    $(wildcard include/config/KASAN_GENERIC) \
    $(wildcard include/config/KASAN_SW_TAGS) \
  /home/nixon/kernel-build-env/tree/include/linux/kcsan-checks.h \
    $(wildcard include/config/KCSAN_WEAK_MEMORY) \
    $(wildcard include/config/KCSAN_IGNORE_ATOMICS) \
  /home/nixon/kernel-build-env/tree/include/linux/limits.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/limits.h \
  /home/nixon/kernel-build-env/tree/include/vdso/limits.h \
  /home/nixon/kernel-build-env/tree/include/linux/linkage.h \
    $(wildcard include/config/ARCH_USE_SYM_ANNOTATIONS) \
  /home/nixon/kernel-build-env/tree/include/linux/stringify.h \
  /home/nixon/kernel-build-env/tree/include/linux/export.h \
    $(wildcard include/config/MODVERSIONS) \
    $(wildcard include/config/GENDWARFKSYMS) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/linkage.h \
    $(wildcard include/config/CALL_PADDING) \
    $(wildcard include/config/MITIGATION_RETHUNK) \
    $(wildcard include/config/MITIGATION_RETPOLINE) \
    $(wildcard include/config/MITIGATION_SLS) \
    $(wildcard include/config/FUNCTION_PADDING_BYTES) \
    $(wildcard include/config/UML) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/ibt.h \
    $(wildcard include/config/X86_KERNEL_IBT) \
  /home/nixon/kernel-build-env/tree/include/linux/container_of.h \
  /home/nixon/kernel-build-env/tree/include/linux/build_bug.h \
  /home/nixon/kernel-build-env/tree/include/linux/bitops.h \
  /home/nixon/kernel-build-env/tree/include/linux/bits.h \
  /home/nixon/kernel-build-env/tree/include/vdso/bits.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/bits.h \
  /home/nixon/kernel-build-env/tree/include/linux/overflow.h \
  /home/nixon/kernel-build-env/tree/include/linux/const.h \
  /home/nixon/kernel-build-env/tree/include/linux/typecheck.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/kernel.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/sysinfo.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/bitops/generic-non-atomic.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/barrier.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/alternative.h \
    $(wildcard include/config/CALL_THUNKS) \
    $(wildcard include/config/MITIGATION_ITS) \
  /home/nixon/kernel-build-env/tree/include/linux/objtool.h \
    $(wildcard include/config/FRAME_POINTER) \
    $(wildcard include/config/NOINSTR_VALIDATION) \
    $(wildcard include/config/MITIGATION_UNRET_ENTRY) \
    $(wildcard include/config/MITIGATION_SRSO) \
  /home/nixon/kernel-build-env/tree/include/linux/objtool_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/annotate.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/asm.h \
    $(wildcard include/config/KPROBES) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/asm-offsets.h \
  include/generated/asm-offsets.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/extable_fixup_types.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/bug.h \
    $(wildcard include/config/GENERIC_BUG) \
    $(wildcard include/config/DEBUG_BUGVERBOSE) \
    $(wildcard include/config/DEBUG_BUGVERBOSE_DETAILED) \
  /home/nixon/kernel-build-env/tree/include/linux/instrumentation.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/bug.h \
    $(wildcard include/config/BUG) \
    $(wildcard include/config/GENERIC_BUG_RELATIVE_POINTERS) \
  /home/nixon/kernel-build-env/tree/include/linux/once_lite.h \
  /home/nixon/kernel-build-env/tree/include/linux/panic.h \
    $(wildcard include/config/PANIC_TIMEOUT) \
  /home/nixon/kernel-build-env/tree/include/linux/printk.h \
    $(wildcard include/config/MESSAGE_LOGLEVEL_DEFAULT) \
    $(wildcard include/config/CONSOLE_LOGLEVEL_DEFAULT) \
    $(wildcard include/config/CONSOLE_LOGLEVEL_QUIET) \
    $(wildcard include/config/EARLY_PRINTK) \
    $(wildcard include/config/PRINTK) \
    $(wildcard include/config/PRINTK_INDEX) \
    $(wildcard include/config/DYNAMIC_DEBUG) \
    $(wildcard include/config/DYNAMIC_DEBUG_CORE) \
  /home/nixon/kernel-build-env/tree/include/linux/init.h \
    $(wildcard include/config/MEMORY_HOTPLUG) \
    $(wildcard include/config/HAVE_ARCH_PREL32_RELOCATIONS) \
  /home/nixon/kernel-build-env/tree/include/linux/kern_levels.h \
  /home/nixon/kernel-build-env/tree/include/linux/ratelimit_types.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/param.h \
  arch/x86/include/generated/uapi/asm/param.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/param.h \
    $(wildcard include/config/HZ) \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/param.h \
  /home/nixon/kernel-build-env/tree/include/linux/spinlock_types_raw.h \
    $(wildcard include/config/DEBUG_SPINLOCK) \
    $(wildcard include/config/DEBUG_LOCK_ALLOC) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/spinlock_types.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/qspinlock_types.h \
    $(wildcard include/config/NR_CPUS) \
  /home/nixon/kernel-build-env/tree/include/asm-generic/qrwlock_types.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/byteorder.h \
  /home/nixon/kernel-build-env/tree/include/linux/byteorder/little_endian.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/byteorder/little_endian.h \
  /home/nixon/kernel-build-env/tree/include/linux/swab.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/swab.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/swab.h \
  /home/nixon/kernel-build-env/tree/include/linux/byteorder/generic.h \
  /home/nixon/kernel-build-env/tree/include/linux/lockdep_types.h \
    $(wildcard include/config/PROVE_RAW_LOCK_NESTING) \
    $(wildcard include/config/LOCKDEP) \
    $(wildcard include/config/LOCK_STAT) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/nops.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/barrier.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/bitops.h \
    $(wildcard include/config/X86_CMOV) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/rmwcc.h \
  /home/nixon/kernel-build-env/tree/include/linux/args.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/bitops/sched.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/arch_hweight.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cpufeatures.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/bitops/const_hweight.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/bitops/instrumented-atomic.h \
  /home/nixon/kernel-build-env/tree/include/linux/instrumented.h \
    $(wildcard include/config/DEBUG_ATOMIC) \
    $(wildcard include/config/DEBUG_ATOMIC_LARGEST_ALIGN) \
  /home/nixon/kernel-build-env/tree/include/linux/bug.h \
    $(wildcard include/config/BUG_ON_DATA_CORRUPTION) \
  /home/nixon/kernel-build-env/tree/include/linux/kmsan-checks.h \
    $(wildcard include/config/KMSAN) \
  /home/nixon/kernel-build-env/tree/include/asm-generic/bitops/instrumented-non-atomic.h \
    $(wildcard include/config/KCSAN_ASSUME_PLAIN_WRITES_ATOMIC) \
  /home/nixon/kernel-build-env/tree/include/asm-generic/bitops/instrumented-lock.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/bitops/le.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/bitops/ext2-atomic-setbit.h \
  /home/nixon/kernel-build-env/tree/include/linux/kstrtox.h \
  /home/nixon/kernel-build-env/tree/include/linux/log2.h \
    $(wildcard include/config/ARCH_HAS_ILOG2_U32) \
    $(wildcard include/config/ARCH_HAS_ILOG2_U64) \
  /home/nixon/kernel-build-env/tree/include/linux/math.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/div64.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/div64.h \
    $(wildcard include/config/CC_OPTIMIZE_FOR_PERFORMANCE) \
  /home/nixon/kernel-build-env/tree/include/linux/minmax.h \
  /home/nixon/kernel-build-env/tree/include/linux/sprintf.h \
  /home/nixon/kernel-build-env/tree/include/linux/static_call_types.h \
    $(wildcard include/config/HAVE_STATIC_CALL) \
    $(wildcard include/config/HAVE_STATIC_CALL_INLINE) \
  /home/nixon/kernel-build-env/tree/include/linux/trace_printk.h \
    $(wildcard include/config/TRACING) \
  /home/nixon/kernel-build-env/tree/include/linux/instruction_pointer.h \
  /home/nixon/kernel-build-env/tree/include/linux/util_macros.h \
    $(wildcard include/config/FOO_SUSPEND) \
  /home/nixon/kernel-build-env/tree/include/linux/wordpart.h \
  /home/nixon/kernel-build-env/tree/include/linux/spinlock.h \
  /home/nixon/kernel-build-env/tree/include/linux/preempt.h \
    $(wildcard include/config/HAS_SEPARATE_PREEMPT_RESCHED_BITS) \
    $(wildcard include/config/DEBUG_PREEMPT) \
    $(wildcard include/config/TRACE_PREEMPT_TOGGLE) \
    $(wildcard include/config/PREEMPT_NOTIFIERS) \
    $(wildcard include/config/PREEMPT_NONE) \
    $(wildcard include/config/PREEMPT_VOLUNTARY) \
    $(wildcard include/config/PREEMPT_LAZY) \
  /home/nixon/kernel-build-env/tree/include/linux/cleanup.h \
  /home/nixon/kernel-build-env/tree/include/linux/err.h \
  arch/x86/include/generated/uapi/asm/errno.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/errno.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/errno-base.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/preempt.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/percpu.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/percpu.h \
    $(wildcard include/config/HAVE_SETUP_PER_CPU_AREA) \
  /home/nixon/kernel-build-env/tree/include/linux/threads.h \
    $(wildcard include/config/BASE_SMALL) \
  /home/nixon/kernel-build-env/tree/include/linux/percpu-defs.h \
    $(wildcard include/config/ARCH_MODULE_NEEDS_WEAK_PER_CPU) \
    $(wildcard include/config/AMD_MEM_ENCRYPT) \
  /home/nixon/kernel-build-env/tree/include/linux/irqflags.h \
    $(wildcard include/config/TRACE_IRQFLAGS) \
    $(wildcard include/config/IRQSOFF_TRACER) \
    $(wildcard include/config/PREEMPT_TRACER) \
    $(wildcard include/config/DEBUG_IRQFLAGS) \
    $(wildcard include/config/TRACE_IRQFLAGS_SUPPORT) \
  /home/nixon/kernel-build-env/tree/include/linux/irqflags_types.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/irqflags.h \
    $(wildcard include/config/PARAVIRT) \
    $(wildcard include/config/PARAVIRT_XXL) \
    $(wildcard include/config/DEBUG_ENTRY) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/processor-flags.h \
    $(wildcard include/config/VM86) \
    $(wildcard include/config/MITIGATION_PAGE_TABLE_ISOLATION) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/processor-flags.h \
  /home/nixon/kernel-build-env/tree/include/linux/mem_encrypt.h \
    $(wildcard include/config/ARCH_HAS_MEM_ENCRYPT) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/mem_encrypt.h \
    $(wildcard include/config/X86_MEM_ENCRYPT) \
  /home/nixon/kernel-build-env/tree/include/linux/cc_platform.h \
    $(wildcard include/config/ARCH_HAS_CC_PLATFORM) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/nospec-branch.h \
    $(wildcard include/config/CALL_THUNKS_DEBUG) \
    $(wildcard include/config/MITIGATION_CALL_DEPTH_TRACKING) \
    $(wildcard include/config/MITIGATION_IBPB_ENTRY) \
    $(wildcard include/config/BPF_JIT) \
  /home/nixon/kernel-build-env/tree/include/linux/static_key.h \
  /home/nixon/kernel-build-env/tree/include/linux/jump_label.h \
    $(wildcard include/config/JUMP_LABEL) \
    $(wildcard include/config/HAVE_ARCH_JUMP_LABEL_RELATIVE) \
  /home/nixon/kernel-build-env/tree/include/linux/atomic.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/atomic.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cmpxchg.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cmpxchg_64.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/atomic64_64.h \
  /home/nixon/kernel-build-env/tree/include/linux/atomic/atomic-arch-fallback.h \
    $(wildcard include/config/GENERIC_ATOMIC64) \
  /home/nixon/kernel-build-env/tree/include/linux/atomic/atomic-long.h \
  /home/nixon/kernel-build-env/tree/include/linux/atomic/atomic-instrumented.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/msr-index.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/unwind_hints.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/orc_types.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/ptrace-abi.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/segment.h \
    $(wildcard include/config/XEN_PV) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cache.h \
    $(wildcard include/config/X86_L1_CACHE_SHIFT) \
    $(wildcard include/config/X86_INTERNODE_CACHE_SHIFT) \
    $(wildcard include/config/X86_VSMP) \
  /home/nixon/kernel-build-env/tree/include/linux/interrupt_rc.h \
  /home/nixon/kernel-build-env/tree/include/linux/processor.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/processor.h \
    $(wildcard include/config/X86_VMX_FEATURE_NAMES) \
    $(wildcard include/config/X86_IOPL_IOPERM) \
    $(wildcard include/config/X86_USER_SHADOW_STACK) \
    $(wildcard include/config/X86_DEBUG_FPU) \
    $(wildcard include/config/CPU_SUP_AMD) \
    $(wildcard include/config/XEN) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/math_emu.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/ptrace.h \
    $(wildcard include/config/IA32_EMULATION) \
    $(wildcard include/config/X86_DEBUGCTLMSR) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/page_types.h \
    $(wildcard include/config/PHYSICAL_START) \
    $(wildcard include/config/PHYSICAL_ALIGN) \
    $(wildcard include/config/DYNAMIC_PHYSICAL_MASK) \
  /home/nixon/kernel-build-env/tree/include/vdso/page.h \
    $(wildcard include/config/PAGE_SHIFT) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/page_64_types.h \
    $(wildcard include/config/KASAN) \
    $(wildcard include/config/RANDOMIZE_BASE) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/kaslr.h \
    $(wildcard include/config/RANDOMIZE_MEMORY) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/ptrace.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/proto.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/ldt.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/sigcontext.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/current.h \
  /home/nixon/kernel-build-env/tree/include/linux/cache.h \
    $(wildcard include/config/ARCH_HAS_CACHE_LINE_SIZE) \
  /home/nixon/kernel-build-env/tree/include/vdso/cache.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cpuid/types.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cpuid/leaf_types.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/page.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/page_64.h \
    $(wildcard include/config/DEBUG_VIRTUAL) \
    $(wildcard include/config/X86_VSYSCALL_EMULATION) \
  /home/nixon/kernel-build-env/tree/include/linux/mmdebug.h \
    $(wildcard include/config/DEBUG_VM) \
    $(wildcard include/config/DEBUG_VM_IRQSOFF) \
    $(wildcard include/config/DEBUG_VM_PGFLAGS) \
  /home/nixon/kernel-build-env/tree/include/linux/range.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/memory_model.h \
    $(wildcard include/config/FLATMEM) \
    $(wildcard include/config/SPARSEMEM_VMEMMAP) \
    $(wildcard include/config/SPARSEMEM) \
  /home/nixon/kernel-build-env/tree/include/linux/pfn.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/getorder.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/pgtable_types.h \
    $(wildcard include/config/X86_INTEL_MEMORY_PROTECTION_KEYS) \
    $(wildcard include/config/X86_PAE) \
    $(wildcard include/config/MEM_SOFT_DIRTY) \
    $(wildcard include/config/HAVE_ARCH_USERFAULTFD_WP) \
    $(wildcard include/config/PGTABLE_LEVELS) \
    $(wildcard include/config/PROC_FS) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/pgtable_64_types.h \
    $(wildcard include/config/DEBUG_KMAP_LOCAL_FORCE_MAP) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/sparsemem.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/desc_defs.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/special_insns.h \
  /home/nixon/kernel-build-env/tree/include/linux/errno.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/errno.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/fpu/types.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/vmxfeatures.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/vdso/processor.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/shstk.h \
  /home/nixon/kernel-build-env/tree/include/linux/personality.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/personality.h \
  /home/nixon/kernel-build-env/tree/include/linux/math64.h \
    $(wildcard include/config/ARCH_SUPPORTS_INT128) \
  /home/nixon/kernel-build-env/tree/include/vdso/math64.h \
  /home/nixon/kernel-build-env/tree/include/linux/smp.h \
    $(wildcard include/config/UP_LATE_INIT) \
    $(wildcard include/config/CSD_LOCK_WAIT_DEBUG) \
  /home/nixon/kernel-build-env/tree/include/linux/list.h \
    $(wildcard include/config/LIST_HARDENED) \
    $(wildcard include/config/DEBUG_LIST) \
  /home/nixon/kernel-build-env/tree/include/linux/poison.h \
    $(wildcard include/config/ILLEGAL_POINTER_VALUE) \
  /home/nixon/kernel-build-env/tree/include/linux/cpumask.h \
    $(wildcard include/config/FORCE_NR_CPUS) \
    $(wildcard include/config/DEBUG_PER_CPU_MAPS) \
    $(wildcard include/config/CPUMASK_OFFSTACK) \
  /home/nixon/kernel-build-env/tree/include/linux/bitmap.h \
  /home/nixon/kernel-build-env/tree/include/linux/find.h \
  /home/nixon/kernel-build-env/tree/include/linux/string.h \
    $(wildcard include/config/BINARY_PRINTF) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/string.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/string.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/string_64.h \
    $(wildcard include/config/ARCH_HAS_UACCESS_FLUSHCACHE) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/shared/string.h \
  /home/nixon/kernel-build-env/tree/include/linux/bitmap-str.h \
  /home/nixon/kernel-build-env/tree/include/linux/cpumask_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/gfp_types.h \
    $(wildcard include/config/KASAN_HW_TAGS) \
  /home/nixon/kernel-build-env/tree/include/linux/numa.h \
    $(wildcard include/config/NUMA_KEEP_MEMINFO) \
    $(wildcard include/config/NUMA) \
    $(wildcard include/config/HAVE_ARCH_NODE_DEV_GROUP) \
  /home/nixon/kernel-build-env/tree/include/linux/nodemask.h \
    $(wildcard include/config/HIGHMEM) \
  /home/nixon/kernel-build-env/tree/include/linux/nodemask_types.h \
    $(wildcard include/config/NODES_SHIFT) \
  /home/nixon/kernel-build-env/tree/include/linux/random.h \
    $(wildcard include/config/VMGENID) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/random.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/ioctl.h \
  arch/x86/include/generated/uapi/asm/ioctl.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/ioctl.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/ioctl.h \
  /home/nixon/kernel-build-env/tree/include/linux/irqnr.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/irqnr.h \
  /home/nixon/kernel-build-env/tree/include/linux/smp_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/llist.h \
    $(wildcard include/config/ARCH_HAVE_NMI_SAFE_CMPXCHG) \
  /home/nixon/kernel-build-env/tree/include/linux/thread_info.h \
    $(wildcard include/config/THREAD_INFO_IN_TASK) \
    $(wildcard include/config/ARCH_HAS_PREEMPT_LAZY) \
    $(wildcard include/config/HAVE_ARCH_WITHIN_STACK_FRAMES) \
    $(wildcard include/config/SH) \
  /home/nixon/kernel-build-env/tree/include/linux/restart_block.h \
  /home/nixon/kernel-build-env/tree/include/linux/time64.h \
  /home/nixon/kernel-build-env/tree/include/vdso/time64.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/time.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/time_types.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/thread_info.h \
    $(wildcard include/config/X86_FRED) \
    $(wildcard include/config/COMPAT) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cpufeature.h \
  arch/x86/include/generated/asm/cpufeaturemasks.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/thread_info_tif.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/smp.h \
    $(wildcard include/config/DEBUG_NMI_SELFTEST) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cpumask.h \
  /home/nixon/kernel-build-env/tree/include/linux/bottom_half.h \
  /home/nixon/kernel-build-env/tree/include/linux/lockdep.h \
    $(wildcard include/config/DEBUG_LOCKING_API_SELFTESTS) \
  arch/x86/include/generated/asm/mmiowb.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/mmiowb.h \
    $(wildcard include/config/MMIOWB) \
  /home/nixon/kernel-build-env/tree/include/linux/spinlock_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/rwlock_types.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/spinlock.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/qspinlock.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/paravirt.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/paravirt-base.h \
    $(wildcard include/config/PARAVIRT_SPINLOCKS) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/paravirt_types.h \
    $(wildcard include/config/ZERO_CALL_USED_REGS) \
  /home/nixon/kernel-build-env/tree/include/asm-generic/qspinlock.h \
    $(wildcard include/config/QUEUED_SPINLOCKS_TRACE_CONTENDED_RELEASE) \
  /home/nixon/kernel-build-env/tree/include/linux/tracepoint-defs.h \
    $(wildcard include/config/TRACEPOINTS) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/qrwlock.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/qrwlock.h \
  /home/nixon/kernel-build-env/tree/include/linux/rwlock.h \
  /home/nixon/kernel-build-env/tree/include/linux/spinlock_api_smp.h \
    $(wildcard include/config/INLINE_SPIN_LOCK) \
    $(wildcard include/config/INLINE_SPIN_LOCK_BH) \
    $(wildcard include/config/INLINE_SPIN_LOCK_IRQ) \
    $(wildcard include/config/INLINE_SPIN_LOCK_IRQSAVE) \
    $(wildcard include/config/INLINE_SPIN_TRYLOCK) \
    $(wildcard include/config/INLINE_SPIN_TRYLOCK_BH) \
    $(wildcard include/config/UNINLINE_SPIN_UNLOCK) \
    $(wildcard include/config/INLINE_SPIN_UNLOCK_BH) \
    $(wildcard include/config/INLINE_SPIN_UNLOCK_IRQ) \
    $(wildcard include/config/INLINE_SPIN_UNLOCK_IRQRESTORE) \
    $(wildcard include/config/GENERIC_LOCKBREAK) \
  /home/nixon/kernel-build-env/tree/include/linux/rwlock_api_smp.h \
    $(wildcard include/config/INLINE_READ_LOCK) \
    $(wildcard include/config/INLINE_WRITE_LOCK) \
    $(wildcard include/config/INLINE_READ_LOCK_BH) \
    $(wildcard include/config/INLINE_WRITE_LOCK_BH) \
    $(wildcard include/config/INLINE_READ_LOCK_IRQ) \
    $(wildcard include/config/INLINE_WRITE_LOCK_IRQ) \
    $(wildcard include/config/INLINE_READ_LOCK_IRQSAVE) \
    $(wildcard include/config/INLINE_WRITE_LOCK_IRQSAVE) \
    $(wildcard include/config/INLINE_READ_TRYLOCK) \
    $(wildcard include/config/INLINE_WRITE_TRYLOCK) \
    $(wildcard include/config/INLINE_READ_UNLOCK) \
    $(wildcard include/config/INLINE_WRITE_UNLOCK) \
    $(wildcard include/config/INLINE_READ_UNLOCK_BH) \
    $(wildcard include/config/INLINE_WRITE_UNLOCK_BH) \
    $(wildcard include/config/INLINE_READ_UNLOCK_IRQ) \
    $(wildcard include/config/INLINE_WRITE_UNLOCK_IRQ) \
    $(wildcard include/config/INLINE_READ_UNLOCK_IRQRESTORE) \
    $(wildcard include/config/INLINE_WRITE_UNLOCK_IRQRESTORE) \
  /home/nixon/kernel-build-env/tree/include/linux/rcupdate_wait.h \
    $(wildcard include/config/TINY_RCU) \
  /home/nixon/kernel-build-env/tree/include/linux/rcupdate.h \
    $(wildcard include/config/RCU_STALL_COMMON) \
    $(wildcard include/config/TASKS_RCU_GENERIC) \
    $(wildcard include/config/TASKS_RCU) \
    $(wildcard include/config/TASKS_RUDE_RCU) \
    $(wildcard include/config/TREE_RCU) \
    $(wildcard include/config/ARCH_WEAK_RELEASE_ACQUIRE) \
  /home/nixon/kernel-build-env/tree/include/linux/sched.h \
    $(wildcard include/config/VIRT_CPU_ACCOUNTING_NATIVE) \
    $(wildcard include/config/SCHED_INFO) \
    $(wildcard include/config/SCHEDSTATS) \
    $(wildcard include/config/SCHED_CORE) \
    $(wildcard include/config/FAIR_GROUP_SCHED) \
    $(wildcard include/config/RT_GROUP_SCHED) \
    $(wildcard include/config/RT_MUTEXES) \
    $(wildcard include/config/UCLAMP_TASK) \
    $(wildcard include/config/UCLAMP_BUCKETS_COUNT) \
    $(wildcard include/config/KMAP_LOCAL) \
    $(wildcard include/config/MEM_ALLOC_PROFILING) \
    $(wildcard include/config/SCHED_CLASS_EXT) \
    $(wildcard include/config/CGROUP_SCHED) \
    $(wildcard include/config/CFS_BANDWIDTH) \
    $(wildcard include/config/BLK_DEV_IO_TRACE) \
    $(wildcard include/config/TASKS_TRACE_RCU) \
    $(wildcard include/config/TRIVIAL_PREEMPT_RCU) \
    $(wildcard include/config/MEMCG_V1) \
    $(wildcard include/config/LRU_GEN) \
    $(wildcard include/config/COMPAT_BRK) \
    $(wildcard include/config/CGROUPS) \
    $(wildcard include/config/BLK_CGROUP) \
    $(wildcard include/config/PSI) \
    $(wildcard include/config/PAGE_OWNER) \
    $(wildcard include/config/EVENTFD) \
    $(wildcard include/config/ARCH_HAS_CPU_PASID) \
    $(wildcard include/config/X86_BUS_LOCK_DETECT) \
    $(wildcard include/config/TASK_DELAY_ACCT) \
    $(wildcard include/config/STACKPROTECTOR) \
    $(wildcard include/config/ARCH_HAS_SCALED_CPUTIME) \
    $(wildcard include/config/VIRT_CPU_ACCOUNTING_GEN) \
    $(wildcard include/config/POSIX_CPUTIMERS) \
    $(wildcard include/config/POSIX_CPU_TIMERS_TASK_WORK) \
    $(wildcard include/config/KEYS) \
    $(wildcard include/config/SYSVIPC) \
    $(wildcard include/config/DETECT_HUNG_TASK) \
    $(wildcard include/config/IO_URING) \
    $(wildcard include/config/AUDIT) \
    $(wildcard include/config/AUDITSYSCALL) \
    $(wildcard include/config/DETECT_HUNG_TASK_BLOCKER) \
    $(wildcard include/config/UBSAN) \
    $(wildcard include/config/UBSAN_TRAP) \
    $(wildcard include/config/COMPACTION) \
    $(wildcard include/config/TASK_XACCT) \
    $(wildcard include/config/CPUSETS) \
    $(wildcard include/config/X86_CPU_RESCTRL) \
    $(wildcard include/config/PERF_EVENTS) \
    $(wildcard include/config/NUMA_BALANCING) \
    $(wildcard include/config/SCHED_CACHE) \
    $(wildcard include/config/ARCH_HAS_LAZY_MMU_MODE) \
    $(wildcard include/config/FAULT_INJECTION) \
    $(wildcard include/config/LATENCYTOP) \
    $(wildcard include/config/KUNIT) \
    $(wildcard include/config/FUNCTION_GRAPH_TRACER) \
    $(wildcard include/config/MEMCG) \
    $(wildcard include/config/UPROBES) \
    $(wildcard include/config/BCACHE) \
    $(wildcard include/config/VMAP_STACK) \
    $(wildcard include/config/LIVEPATCH) \
    $(wildcard include/config/SECURITY) \
    $(wildcard include/config/BPF_SYSCALL) \
    $(wildcard include/config/KSTACK_ERASE) \
    $(wildcard include/config/KSTACK_ERASE_METRICS) \
    $(wildcard include/config/X86_MCE) \
    $(wildcard include/config/KRETPROBES) \
    $(wildcard include/config/RETHOOK) \
    $(wildcard include/config/ARCH_HAS_PARANOID_L1D_FLUSH) \
    $(wildcard include/config/RV) \
    $(wildcard include/config/RV_PER_TASK_MONITORS) \
    $(wildcard include/config/USER_EVENTS) \
    $(wildcard include/config/UNWIND_USER) \
    $(wildcard include/config/SCHED_PROXY_EXEC) \
    $(wildcard include/config/MEM_ALLOC_PROFILING_DEBUG) \
    $(wildcard include/config/SCHED_MM_CID) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/sched.h \
  /home/nixon/kernel-build-env/tree/include/linux/futex_types.h \
    $(wildcard include/config/FUTEX) \
    $(wildcard include/config/FUTEX_PRIVATE_HASH) \
    $(wildcard include/config/FUTEX_ROBUST_UNLOCK) \
  /home/nixon/kernel-build-env/tree/include/linux/pid_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/sem_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/shm.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/shmparam.h \
  /home/nixon/kernel-build-env/tree/include/linux/kmsan_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/mutex_types.h \
    $(wildcard include/config/MUTEX_SPIN_ON_OWNER) \
    $(wildcard include/config/DEBUG_MUTEXES) \
  /home/nixon/kernel-build-env/tree/include/linux/osq_lock.h \
  /home/nixon/kernel-build-env/tree/include/linux/plist_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/hrtimer_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/timerqueue_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/rbtree_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/timer_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/seccomp_types.h \
    $(wildcard include/config/SECCOMP) \
  /home/nixon/kernel-build-env/tree/include/linux/refcount_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/resource.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/resource.h \
  arch/x86/include/generated/uapi/asm/resource.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/resource.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/resource.h \
  /home/nixon/kernel-build-env/tree/include/linux/latencytop.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/prio.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/types.h \
  /home/nixon/kernel-build-env/tree/include/linux/signal_types.h \
    $(wildcard include/config/OLD_SIGACTION) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/signal.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/signal.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/signal.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/signal-defs.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/siginfo.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/siginfo.h \
  /home/nixon/kernel-build-env/tree/include/linux/syscall_user_dispatch_types.h \
    $(wildcard include/config/SYSCALL_USER_DISPATCH) \
  /home/nixon/kernel-build-env/tree/include/linux/mm_types_task.h \
    $(wildcard include/config/ARCH_WANT_BATCHED_UNMAP_TLB_FLUSH) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/tlbbatch.h \
  /home/nixon/kernel-build-env/tree/include/linux/netdevice_xmit.h \
    $(wildcard include/config/NET_ACT_MIRRED) \
    $(wildcard include/config/NET_EGRESS) \
    $(wildcard include/config/NETFILTER) \
  /home/nixon/kernel-build-env/tree/include/linux/task_io_accounting.h \
    $(wildcard include/config/TASK_IO_ACCOUNTING) \
  /home/nixon/kernel-build-env/tree/include/linux/posix-timers_types.h \
    $(wildcard include/config/POSIX_TIMERS) \
  /home/nixon/kernel-build-env/tree/include/linux/rseq_types.h \
    $(wildcard include/config/RSEQ) \
    $(wildcard include/config/RSEQ_SLICE_EXTENSION) \
  /home/nixon/kernel-build-env/tree/include/linux/irq_work_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/workqueue_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/seqlock_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/kcsan.h \
  /home/nixon/kernel-build-env/tree/include/linux/rv.h \
    $(wildcard include/config/RV_LTL_MONITOR) \
    $(wildcard include/config/RV_HA_MONITOR) \
    $(wildcard include/config/RV_REACTORS) \
  /home/nixon/kernel-build-env/tree/include/linux/uidgid_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/unwind_deferred_types.h \
  arch/x86/include/generated/asm/kmap_size.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/kmap_size.h \
    $(wildcard include/config/DEBUG_KMAP_LOCAL) \
  include/generated/rq-offsets.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/ext.h \
    $(wildcard include/config/EXT_SUB_SCHED) \
    $(wildcard include/config/EXT_GROUP_SCHED) \
  /home/nixon/kernel-build-env/tree/include/linux/context_tracking_irq.h \
    $(wildcard include/config/CONTEXT_TRACKING_IDLE) \
  /home/nixon/kernel-build-env/tree/include/linux/rcutree.h \
  /home/nixon/kernel-build-env/tree/include/linux/completion.h \
  /home/nixon/kernel-build-env/tree/include/linux/swait.h \
  /home/nixon/kernel-build-env/tree/include/linux/wait.h \
  /home/nixon/kernel-build-env/tree/include/linux/interrupt.h \
    $(wildcard include/config/IRQ_FORCED_THREADING) \
    $(wildcard include/config/GENERIC_IRQ_PROBE) \
  /home/nixon/kernel-build-env/tree/include/linux/irqreturn.h \
  /home/nixon/kernel-build-env/tree/include/linux/hardirq.h \
  /home/nixon/kernel-build-env/tree/include/linux/context_tracking_state.h \
    $(wildcard include/config/CONTEXT_TRACKING_USER) \
    $(wildcard include/config/CONTEXT_TRACKING) \
    $(wildcard include/config/RCU_DYNTICKS_TORTURE) \
  /home/nixon/kernel-build-env/tree/include/linux/percpu.h \
    $(wildcard include/config/MODULES) \
    $(wildcard include/config/KMALLOC_PARTITION_CACHES) \
    $(wildcard include/config/PAGE_SIZE_4KB) \
    $(wildcard include/config/NEED_PER_CPU_PAGE_FIRST_CHUNK) \
  /home/nixon/kernel-build-env/tree/include/linux/alloc_tag.h \
    $(wildcard include/config/MEM_ALLOC_PROFILING_ENABLED_BY_DEFAULT) \
  /home/nixon/kernel-build-env/tree/include/linux/codetag.h \
    $(wildcard include/config/CODE_TAGGING) \
  /home/nixon/kernel-build-env/tree/include/linux/ftrace_irq.h \
    $(wildcard include/config/HWLAT_TRACER) \
    $(wildcard include/config/OSNOISE_TRACER) \
  /home/nixon/kernel-build-env/tree/include/linux/vtime.h \
    $(wildcard include/config/VIRT_CPU_ACCOUNTING) \
    $(wildcard include/config/HAVE_VIRT_CPU_ACCOUNTING_IDLE) \
    $(wildcard include/config/IRQ_TIME_ACCOUNTING) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/hardirq.h \
    $(wildcard include/config/X86_LOCAL_APIC) \
    $(wildcard include/config/X86_THERMAL_VECTOR) \
    $(wildcard include/config/X86_MCE_THRESHOLD) \
    $(wildcard include/config/X86_MCE_AMD) \
    $(wildcard include/config/X86_HV_CALLBACK_VECTOR) \
    $(wildcard include/config/HYPERV) \
    $(wildcard include/config/KVM) \
    $(wildcard include/config/GUEST_PERF_EVENTS) \
    $(wildcard include/config/X86_POSTED_MSI) \
    $(wildcard include/config/X86_IO_APIC) \
    $(wildcard include/config/CPU_MITIGATIONS) \
    $(wildcard include/config/KVM_INTEL) \
  /home/nixon/kernel-build-env/tree/include/linux/hrtimer.h \
    $(wildcard include/config/HIGH_RES_TIMERS) \
    $(wildcard include/config/TIME_LOW_RES) \
    $(wildcard include/config/TIMERFD) \
    $(wildcard include/config/DEBUG_OBJECTS_TIMERS) \
  /home/nixon/kernel-build-env/tree/include/linux/hrtimer_rearm.h \
    $(wildcard include/config/HRTIMER_REARM_DEFERRED) \
  /home/nixon/kernel-build-env/tree/include/linux/rbtree.h \
  /home/nixon/kernel-build-env/tree/include/linux/timer.h \
    $(wildcard include/config/NO_HZ_COMMON) \
  /home/nixon/kernel-build-env/tree/include/linux/ktime.h \
  /home/nixon/kernel-build-env/tree/include/linux/jiffies.h \
  /home/nixon/kernel-build-env/tree/include/linux/time.h \
  /home/nixon/kernel-build-env/tree/include/linux/time32.h \
  /home/nixon/kernel-build-env/tree/include/linux/timex.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/timex.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/timex.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/tsc.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/msr.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/msr.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/shared/msr.h \
  /home/nixon/kernel-build-env/tree/include/vdso/time32.h \
  /home/nixon/kernel-build-env/tree/include/vdso/time.h \
  /home/nixon/kernel-build-env/tree/include/vdso/jiffies.h \
  include/generated/timeconst.h \
  /home/nixon/kernel-build-env/tree/include/vdso/ktime.h \
  /home/nixon/kernel-build-env/tree/include/linux/timekeeping.h \
    $(wildcard include/config/POSIX_AUX_CLOCKS) \
    $(wildcard include/config/GENERIC_CMOS_UPDATE) \
  /home/nixon/kernel-build-env/tree/include/linux/clocksource_ids.h \
  /home/nixon/kernel-build-env/tree/include/linux/debugobjects.h \
    $(wildcard include/config/DEBUG_OBJECTS) \
    $(wildcard include/config/DEBUG_OBJECTS_FREE) \
  /home/nixon/kernel-build-env/tree/include/linux/kref.h \
  /home/nixon/kernel-build-env/tree/include/linux/refcount.h \
  /home/nixon/kernel-build-env/tree/include/linux/workqueue.h \
    $(wildcard include/config/DEBUG_OBJECTS_WORK) \
    $(wildcard include/config/FREEZER) \
    $(wildcard include/config/SYSFS) \
    $(wildcard include/config/WQ_WATCHDOG) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/irq.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/apicdef.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/irq_vectors.h \
    $(wildcard include/config/PCI_MSI) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/sections.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/sections.h \
    $(wildcard include/config/HAVE_FUNCTION_DESCRIPTORS) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/extable.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/debug.h \
  /home/nixon/kernel-build-env/tree/include/linux/nmi.h \
    $(wildcard include/config/HARDLOCKUP_DETECTOR_ARCH) \
    $(wildcard include/config/HARDLOCKUP_DETECTOR_SPARC64) \
    $(wildcard include/config/LOCKUP_DETECTOR) \
    $(wildcard include/config/SOFTLOCKUP_DETECTOR) \
    $(wildcard include/config/HARDLOCKUP_DETECTOR) \
    $(wildcard include/config/HARDLOCKUP_DETECTOR_COUNTS_HRTIMER) \
    $(wildcard include/config/HARDLOCKUP_DETECTOR_PERF) \
    $(wildcard include/config/HARDLOCKUP_DETECTOR_BUDDY) \
    $(wildcard include/config/HARDLOCKUP_CHECK_TIMESTAMP) \
    $(wildcard include/config/HAVE_ACPI_APEI_NMI) \
    $(wildcard include/config/NMI_CHECK_CPU) \
  /home/nixon/kernel-build-env/tree/include/linux/kmemleak.h \
    $(wildcard include/config/DEBUG_KMEMLEAK) \
  /home/nixon/kernel-build-env/tree/include/linux/slab.h \
    $(wildcard include/config/FAILSLAB) \
    $(wildcard include/config/KFENCE) \
    $(wildcard include/config/SLUB_TINY) \
    $(wildcard include/config/SLAB_OBJ_EXT) \
    $(wildcard include/config/SLUB_DEBUG) \
    $(wildcard include/config/KMALLOC_PARTITION_RANDOM) \
    $(wildcard include/config/KMALLOC_PARTITION_TYPED) \
    $(wildcard include/config/ZONE_DMA) \
    $(wildcard include/config/SLAB_BUCKETS) \
  /home/nixon/kernel-build-env/tree/include/linux/gfp.h \
    $(wildcard include/config/ZONE_DMA32) \
    $(wildcard include/config/ZONE_DEVICE) \
    $(wildcard include/config/CONTIG_ALLOC) \
  /home/nixon/kernel-build-env/tree/include/linux/mmzone.h \
    $(wildcard include/config/ARCH_FORCE_MAX_ORDER) \
    $(wildcard include/config/PAGE_BLOCK_MAX_ORDER) \
    $(wildcard include/config/HAVE_GIGANTIC_FOLIOS) \
    $(wildcard include/config/HUGETLB_PAGE) \
    $(wildcard include/config/HUGETLB_PAGE_OPTIMIZE_VMEMMAP) \
    $(wildcard include/config/CMA) \
    $(wildcard include/config/MEMORY_ISOLATION) \
    $(wildcard include/config/ZSMALLOC) \
    $(wildcard include/config/UNACCEPTED_MEMORY) \
    $(wildcard include/config/IOMMU_SUPPORT) \
    $(wildcard include/config/SWAP) \
    $(wildcard include/config/TRANSPARENT_HUGEPAGE) \
    $(wildcard include/config/LRU_GEN_STATS) \
    $(wildcard include/config/LRU_GEN_WALKS_MMU) \
    $(wildcard include/config/MEMORY_FAILURE) \
    $(wildcard include/config/PAGE_EXTENSION) \
    $(wildcard include/config/DEFERRED_STRUCT_PAGE_INIT) \
    $(wildcard include/config/HAVE_MEMORYLESS_NODES) \
    $(wildcard include/config/SPARSEMEM_EXTREME) \
    $(wildcard include/config/SPARSEMEM_VMEMMAP_PREINIT) \
    $(wildcard include/config/HAVE_ARCH_PFN_VALID) \
  /home/nixon/kernel-build-env/tree/include/linux/list_nulls.h \
  /home/nixon/kernel-build-env/tree/include/linux/seqlock.h \
    $(wildcard include/config/CC_IS_GCC) \
    $(wildcard include/config/GCC_VERSION) \
    $(wildcard include/config/UBSAN_ALIGNMENT) \
  /home/nixon/kernel-build-env/tree/include/linux/mutex.h \
  /home/nixon/kernel-build-env/tree/include/linux/debug_locks.h \
  /home/nixon/kernel-build-env/tree/include/linux/pageblock-flags.h \
    $(wildcard include/config/HUGETLB_PAGE_SIZE_VARIABLE) \
  /home/nixon/kernel-build-env/tree/include/linux/page-flags-layout.h \
  include/generated/bounds.h \
  /home/nixon/kernel-build-env/tree/include/linux/mm_types.h \
    $(wildcard include/config/HAVE_ALIGNED_STRUCT_PAGE) \
    $(wildcard include/config/HUGETLB_PMD_PAGE_TABLE_SHARING) \
    $(wildcard include/config/SLAB_FREELIST_HARDENED) \
    $(wildcard include/config/USERFAULTFD) \
    $(wildcard include/config/ANON_VMA_NAME) \
    $(wildcard include/config/PER_VMA_LOCK) \
    $(wildcard include/config/HAVE_ARCH_COMPAT_MMAP_BASES) \
    $(wildcard include/config/MEMBARRIER) \
    $(wildcard include/config/ARCH_HAS_ELF_CORE_EFLAGS) \
    $(wildcard include/config/AIO) \
    $(wildcard include/config/MMU_NOTIFIER) \
    $(wildcard include/config/SPLIT_PMD_PTLOCKS) \
    $(wildcard include/config/IOMMU_MM_DATA) \
    $(wildcard include/config/KSM) \
    $(wildcard include/config/MM_ID) \
    $(wildcard include/config/CORE_DUMP_DEFAULT_ELF_HEADERS) \
  /home/nixon/kernel-build-env/tree/include/linux/auxvec.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/auxvec.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/auxvec.h \
  /home/nixon/kernel-build-env/tree/include/linux/maple_tree.h \
    $(wildcard include/config/DEBUG_MAPLE_TREE) \
  /home/nixon/kernel-build-env/tree/include/linux/rwsem.h \
    $(wildcard include/config/RWSEM_SPIN_ON_OWNER) \
    $(wildcard include/config/DEBUG_RWSEMS) \
  /home/nixon/kernel-build-env/tree/include/linux/uprobes.h \
  /home/nixon/kernel-build-env/tree/include/linux/percpu_counter.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/mmu.h \
    $(wildcard include/config/MODIFY_LDT_SYSCALL) \
    $(wildcard include/config/ADDRESS_MASKING) \
    $(wildcard include/config/BROADCAST_TLB_FLUSH) \
  /home/nixon/kernel-build-env/tree/include/linux/page-flags.h \
    $(wildcard include/config/PAGE_IDLE_FLAG) \
    $(wildcard include/config/ARCH_USES_PG_ARCH_2) \
    $(wildcard include/config/ARCH_USES_PG_ARCH_3) \
    $(wildcard include/config/MIGRATION) \
  /home/nixon/kernel-build-env/tree/include/linux/local_lock.h \
  /home/nixon/kernel-build-env/tree/include/linux/local_lock_internal.h \
  /home/nixon/kernel-build-env/tree/include/linux/zswap.h \
    $(wildcard include/config/ZSWAP) \
  /home/nixon/kernel-build-env/tree/include/linux/sizes.h \
  /home/nixon/kernel-build-env/tree/include/linux/memory_hotplug.h \
    $(wildcard include/config/ARCH_HAS_ADD_PAGES) \
    $(wildcard include/config/MEMORY_HOTREMOVE) \
  /home/nixon/kernel-build-env/tree/include/linux/notifier.h \
    $(wildcard include/config/TREE_SRCU) \
  /home/nixon/kernel-build-env/tree/include/linux/srcu.h \
    $(wildcard include/config/TINY_SRCU) \
    $(wildcard include/config/NEED_SRCU_NMI_SAFE) \
  /home/nixon/kernel-build-env/tree/include/linux/rculist.h \
    $(wildcard include/config/PROVE_RCU_LIST) \
  /home/nixon/kernel-build-env/tree/include/linux/rcu_segcblist.h \
  /home/nixon/kernel-build-env/tree/include/linux/srcutree.h \
  /home/nixon/kernel-build-env/tree/include/linux/rcu_node_tree.h \
    $(wildcard include/config/RCU_FANOUT) \
    $(wildcard include/config/RCU_FANOUT_LEAF) \
  /home/nixon/kernel-build-env/tree/include/linux/topology.h \
    $(wildcard include/config/USE_PERCPU_NUMA_NODE_ID) \
    $(wildcard include/config/SCHED_SMT) \
    $(wildcard include/config/GENERIC_ARCH_TOPOLOGY) \
  /home/nixon/kernel-build-env/tree/include/linux/arch_topology.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/topology.h \
    $(wildcard include/config/SCHED_MC_PRIO) \
  /home/nixon/kernel-build-env/tree/include/asm-generic/topology.h \
  /home/nixon/kernel-build-env/tree/include/linux/cpu_smt.h \
    $(wildcard include/config/HOTPLUG_SMT) \
  /home/nixon/kernel-build-env/tree/include/linux/percpu-refcount.h \
  /home/nixon/kernel-build-env/tree/include/linux/hash.h \
    $(wildcard include/config/HAVE_ARCH_HASH) \
  /home/nixon/kernel-build-env/tree/include/linux/kasan.h \
    $(wildcard include/config/KASAN_STACK) \
    $(wildcard include/config/KASAN_VMALLOC) \
  /home/nixon/kernel-build-env/tree/include/linux/kasan-enabled.h \
    $(wildcard include/config/ARCH_DEFER_KASAN) \
  /home/nixon/kernel-build-env/tree/include/linux/kasan-tags.h \
  /home/nixon/kernel-build-env/tree/include/linux/vmalloc.h \
    $(wildcard include/config/HAVE_ARCH_HUGE_VMALLOC) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/vmalloc.h \
    $(wildcard include/config/HAVE_ARCH_HUGE_VMAP) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/pgtable_areas.h \
  /home/nixon/kernel-build-env/tree/include/linux/moduleparam.h \
    $(wildcard include/config/ALPHA) \
    $(wildcard include/config/PPC64) \
  /home/nixon/kernel-build-env/tree/include/linux/sysfs.h \
  /home/nixon/kernel-build-env/tree/include/linux/kernfs.h \
    $(wildcard include/config/KERNFS) \
  /home/nixon/kernel-build-env/tree/include/linux/idr.h \
  /home/nixon/kernel-build-env/tree/include/linux/radix-tree.h \
  /home/nixon/kernel-build-env/tree/include/linux/xarray.h \
    $(wildcard include/config/XARRAY_MULTI) \
  /home/nixon/kernel-build-env/tree/include/linux/sched/mm.h \
    $(wildcard include/config/MMU_LAZY_TLB_REFCOUNT) \
    $(wildcard include/config/ARCH_HAS_MEMBARRIER_CALLBACKS) \
    $(wildcard include/config/ARCH_HAS_SYNC_CORE_BEFORE_USERMODE) \
  /home/nixon/kernel-build-env/tree/include/linux/sync_core.h \
    $(wildcard include/config/ARCH_HAS_PREPARE_SYNC_CORE_CMD) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/sync_core.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/coredump.h \
  /home/nixon/kernel-build-env/tree/include/linux/uidgid.h \
    $(wildcard include/config/MULTIUSER) \
    $(wildcard include/config/USER_NS) \
  /home/nixon/kernel-build-env/tree/include/linux/highuid.h \
  /home/nixon/kernel-build-env/tree/include/linux/kobject_ns.h \
  /home/nixon/kernel-build-env/tree/include/linux/stat.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/stat.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/stat.h \
  /home/nixon/kernel-build-env/tree/include/linux/panic_notifier.h \
  /home/nixon/kernel-build-env/tree/include/linux/cpu.h \
    $(wildcard include/config/GENERIC_CPU_DEVICES) \
    $(wildcard include/config/PM_SLEEP_SMP) \
    $(wildcard include/config/PM_SLEEP_SMP_NONZERO_CPU) \
    $(wildcard include/config/ARCH_HAS_CPU_FINALIZE_INIT) \
  /home/nixon/kernel-build-env/tree/include/linux/node.h \
    $(wildcard include/config/HMEM_REPORTING) \
  /home/nixon/kernel-build-env/tree/include/linux/device.h \
    $(wildcard include/config/GENERIC_MSI_IRQ) \
    $(wildcard include/config/ENERGY_MODEL) \
    $(wildcard include/config/PINCTRL) \
    $(wildcard include/config/ARCH_HAS_DMA_OPS) \
    $(wildcard include/config/DMA_DECLARE_COHERENT) \
    $(wildcard include/config/DMA_CMA) \
    $(wildcard include/config/SWIOTLB) \
    $(wildcard include/config/SWIOTLB_DYNAMIC) \
    $(wildcard include/config/PM) \
    $(wildcard include/config/PM_SLEEP) \
    $(wildcard include/config/OF) \
    $(wildcard include/config/DEVTMPFS) \
  /home/nixon/kernel-build-env/tree/include/linux/dev_printk.h \
  /home/nixon/kernel-build-env/tree/include/linux/ratelimit.h \
  /home/nixon/kernel-build-env/tree/include/linux/energy_model.h \
  /home/nixon/kernel-build-env/tree/include/linux/kobject.h \
    $(wildcard include/config/UEVENT_HELPER) \
    $(wildcard include/config/DEBUG_KOBJECT_RELEASE) \
  /home/nixon/kernel-build-env/tree/include/linux/sched/cpufreq.h \
    $(wildcard include/config/CPU_FREQ) \
  /home/nixon/kernel-build-env/tree/include/linux/sched/topology.h \
    $(wildcard include/config/SCHED_CLUSTER) \
    $(wildcard include/config/SCHED_MC) \
    $(wildcard include/config/CPU_FREQ_GOV_SCHEDUTIL) \
  /home/nixon/kernel-build-env/tree/include/linux/sched/idle.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/sd_flags.h \
  /home/nixon/kernel-build-env/tree/include/linux/ioport.h \
  /home/nixon/kernel-build-env/tree/include/linux/klist.h \
  /home/nixon/kernel-build-env/tree/include/linux/pm.h \
    $(wildcard include/config/VT_CONSOLE_SLEEP) \
    $(wildcard include/config/CXL_SUSPEND) \
    $(wildcard include/config/PM_CLK) \
    $(wildcard include/config/PM_GENERIC_DOMAINS) \
  /home/nixon/kernel-build-env/tree/include/linux/device/bus.h \
    $(wildcard include/config/ACPI) \
  /home/nixon/kernel-build-env/tree/include/linux/device/class.h \
  /home/nixon/kernel-build-env/tree/include/linux/device/devres.h \
    $(wildcard include/config/HAS_IOMEM) \
  /home/nixon/kernel-build-env/tree/include/linux/device/driver.h \
  /home/nixon/kernel-build-env/tree/include/linux/module.h \
    $(wildcard include/config/MODULES_TREE_LOOKUP) \
    $(wildcard include/config/STACKTRACE_BUILD_ID) \
    $(wildcard include/config/ARCH_USES_CFI_TRAPS) \
    $(wildcard include/config/MODULE_SIG) \
    $(wildcard include/config/KALLSYMS) \
    $(wildcard include/config/BPF_EVENTS) \
    $(wildcard include/config/DEBUG_INFO_BTF_MODULES) \
    $(wildcard include/config/EVENT_TRACING) \
    $(wildcard include/config/MODULE_UNLOAD) \
    $(wildcard include/config/CONSTRUCTORS) \
    $(wildcard include/config/FUNCTION_ERROR_INJECTION) \
  /home/nixon/kernel-build-env/tree/include/linux/buildid.h \
    $(wildcard include/config/VMCORE_INFO) \
  /home/nixon/kernel-build-env/tree/include/linux/kmod.h \
  /home/nixon/kernel-build-env/tree/include/linux/umh.h \
  /home/nixon/kernel-build-env/tree/include/linux/sysctl.h \
    $(wildcard include/config/SYSCTL) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/sysctl.h \
  /home/nixon/kernel-build-env/tree/include/linux/elf.h \
    $(wildcard include/config/ARCH_HAVE_EXTRA_ELF_NOTES) \
    $(wildcard include/config/ARCH_USE_GNU_PROPERTY) \
    $(wildcard include/config/ARCH_HAVE_ELF_PROT) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/elf.h \
    $(wildcard include/config/X86_X32_ABI) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/ia32.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/user.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/user_64.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/fsgsbase.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/vdso.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/elf.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/elf-em.h \
  /home/nixon/kernel-build-env/tree/include/linux/rbtree_latch.h \
  /home/nixon/kernel-build-env/tree/include/linux/error-injection.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/error-injection.h \
  /home/nixon/kernel-build-env/tree/include/linux/dynamic_debug.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/module.h \
    $(wildcard include/config/UNWINDER_ORC) \
  /home/nixon/kernel-build-env/tree/include/asm-generic/module.h \
    $(wildcard include/config/HAVE_MOD_ARCH_SPECIFIC) \
  /home/nixon/kernel-build-env/tree/include/linux/device-id/acpi.h \
  /home/nixon/kernel-build-env/tree/include/linux/device-id/of.h \
  arch/x86/include/generated/asm/device.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/device.h \
  /home/nixon/kernel-build-env/tree/include/linux/pm_wakeup.h \
  /home/nixon/kernel-build-env/tree/include/linux/cpuhotplug.h \
    $(wildcard include/config/HOTPLUG_CORE_SYNC_DEAD) \
  /home/nixon/kernel-build-env/tree/include/linux/cpuhplock.h \
  /home/nixon/kernel-build-env/tree/include/linux/kernel_stat.h \
    $(wildcard include/config/GENERIC_IRQ_STAT_SNAPSHOT) \
  /home/nixon/kernel-build-env/tree/include/linux/kthread.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/sched/types.h \
  /home/nixon/kernel-build-env/tree/include/linux/prefetch.h \
  /home/nixon/kernel-build-env/tree/include/linux/delay.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/delay.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/delay.h \
  /home/nixon/kernel-build-env/tree/include/linux/trace_events.h \
    $(wildcard include/config/DYNAMIC_EVENTS) \
    $(wildcard include/config/HIST_TRIGGERS) \
    $(wildcard include/config/KPROBE_EVENTS) \
    $(wildcard include/config/UPROBE_EVENTS) \
  /home/nixon/kernel-build-env/tree/include/linux/ring_buffer.h \
    $(wildcard include/config/RING_BUFFER_ALLOW_SWAP) \
    $(wildcard include/config/RING_BUFFER) \
  /home/nixon/kernel-build-env/tree/include/linux/mm.h \
    $(wildcard include/config/HAVE_ARCH_MMAP_RND_BITS) \
    $(wildcard include/config/HAVE_ARCH_MMAP_RND_COMPAT_BITS) \
    $(wildcard include/config/PPC32) \
    $(wildcard include/config/RISCV_USER_CFI) \
    $(wildcard include/config/ARM64_GCS) \
    $(wildcard include/config/STACK_GROWSUP) \
    $(wildcard include/config/ARCH_HAS_PKEYS) \
    $(wildcard include/config/ARCH_PKEY_BITS) \
    $(wildcard include/config/PARISC) \
    $(wildcard include/config/SPARC64) \
    $(wildcard include/config/ARM64_MTE) \
    $(wildcard include/config/HAVE_ARCH_USERFAULTFD_MINOR) \
    $(wildcard include/config/USERFAULTFD_RWP) \
    $(wildcard include/config/MSEAL_SYSTEM_MAPPINGS) \
    $(wildcard include/config/FIND_NORMAL_PAGE) \
    $(wildcard include/config/SHMEM) \
    $(wildcard include/config/HAVE_ARCH_TRANSPARENT_HUGEPAGE_PUD) \
    $(wildcard include/config/ARCH_HAS_PTE_SPECIAL) \
    $(wildcard include/config/ARCH_SUPPORTS_PMD_PFNMAP) \
    $(wildcard include/config/ARCH_SUPPORTS_PUD_PFNMAP) \
    $(wildcard include/config/ASYNC_KERNEL_PGTABLE_FREE) \
    $(wildcard include/config/SPLIT_PTE_PTLOCKS) \
    $(wildcard include/config/HIGHPTE) \
    $(wildcard include/config/DEBUG_VM_RB) \
    $(wildcard include/config/PAGE_POISONING) \
    $(wildcard include/config/INIT_ON_ALLOC_DEFAULT_ON) \
    $(wildcard include/config/INIT_ON_FREE_DEFAULT_ON) \
    $(wildcard include/config/DEBUG_PAGEALLOC) \
    $(wildcard include/config/ARCH_WANT_OPTIMIZE_DAX_VMEMMAP) \
    $(wildcard include/config/HUGETLBFS) \
    $(wildcard include/config/MAPPING_DIRTY_HELPERS) \
    $(wildcard include/config/PAGE_POOL) \
  /home/nixon/kernel-build-env/tree/include/linux/pgalloc_tag.h \
  /home/nixon/kernel-build-env/tree/include/linux/mmap_lock.h \
  /home/nixon/kernel-build-env/tree/include/linux/bit_spinlock.h \
  /home/nixon/kernel-build-env/tree/include/linux/shrinker.h \
    $(wildcard include/config/SHRINKER_DEBUG) \
  /home/nixon/kernel-build-env/tree/include/linux/page_ext.h \
  /home/nixon/kernel-build-env/tree/include/linux/stacktrace.h \
    $(wildcard include/config/ARCH_STACKWALK) \
    $(wildcard include/config/STACKTRACE) \
    $(wildcard include/config/HAVE_RELIABLE_STACKTRACE) \
  /home/nixon/kernel-build-env/tree/include/linux/page_ref.h \
    $(wildcard include/config/DEBUG_PAGE_REF) \
  /home/nixon/kernel-build-env/tree/include/linux/pgtable.h \
    $(wildcard include/config/ARCH_HAS_NONLEAF_PMD_YOUNG) \
    $(wildcard include/config/ARCH_HAS_HW_PTE_YOUNG) \
    $(wildcard include/config/GUP_GET_PXX_LOW_HIGH) \
    $(wildcard include/config/ARCH_WANT_PMD_MKWRITE) \
    $(wildcard include/config/HAVE_ARCH_SOFT_DIRTY) \
    $(wildcard include/config/ARCH_HAS_PMD_SOFTLEAVES) \
    $(wildcard include/config/ARCH_HAS_PTE_PROTNONE) \
    $(wildcard include/config/X86_ESPFIX64) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/pgtable.h \
    $(wildcard include/config/DEBUG_WX) \
    $(wildcard include/config/PAGE_TABLE_CHECK) \
    $(wildcard include/config/X86_SGX) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/x86_init.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/pkru.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/fpu/api.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/coco.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/pgtable_uffd.h \
    $(wildcard include/config/PTE_MARKER_UFFD_WP) \
  /home/nixon/kernel-build-env/tree/include/linux/page_table_check.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/pgtable_64.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/fixmap.h \
    $(wildcard include/config/PROVIDE_OHCI1394_DMA_INIT) \
    $(wildcard include/config/PCI_MMCONFIG) \
    $(wildcard include/config/ACPI_APEI_GHES) \
    $(wildcard include/config/INTEL_TXT) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/vsyscall.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/fixmap.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/pgtable-invert.h \
  /home/nixon/kernel-build-env/tree/include/linux/memremap.h \
    $(wildcard include/config/DEVICE_PRIVATE) \
    $(wildcard include/config/PCI_P2PDMA) \
  /home/nixon/kernel-build-env/tree/include/linux/cacheinfo.h \
    $(wildcard include/config/ACPI_PPTT) \
    $(wildcard include/config/ARM) \
    $(wildcard include/config/ARCH_HAS_CPU_CACHE_ALIASING) \
  /home/nixon/kernel-build-env/tree/include/linux/rcuwait.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/signal.h \
    $(wildcard include/config/SCHED_AUTOGROUP) \
    $(wildcard include/config/BSD_PROCESS_ACCT) \
    $(wildcard include/config/TASKSTATS) \
  /home/nixon/kernel-build-env/tree/include/linux/signal.h \
    $(wildcard include/config/DYNAMIC_SIGFRAME) \
  /home/nixon/kernel-build-env/tree/include/linux/sched/jobctl.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/task.h \
    $(wildcard include/config/HAVE_EXIT_THREAD) \
    $(wildcard include/config/ARCH_WANTS_DYNAMIC_TASK_STRUCT) \
    $(wildcard include/config/HAVE_ARCH_THREAD_STRUCT_WHITELIST) \
  /home/nixon/kernel-build-env/tree/include/linux/uaccess.h \
    $(wildcard include/config/ARCH_HAS_SUBPAGE_FAULTS) \
    $(wildcard include/config/ARCH_MEMORY_ORDER_TSO) \
    $(wildcard include/config/HARDENED_USERCOPY) \
  /home/nixon/kernel-build-env/tree/include/linux/fault-inject-usercopy.h \
    $(wildcard include/config/FAULT_INJECTION_USERCOPY) \
  /home/nixon/kernel-build-env/tree/include/linux/nospec.h \
  /home/nixon/kernel-build-env/tree/include/linux/ucopysize.h \
    $(wildcard include/config/HARDENED_USERCOPY_DEFAULT_ON) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/uaccess.h \
    $(wildcard include/config/CC_HAS_ASM_GOTO_OUTPUT) \
    $(wildcard include/config/CC_HAS_ASM_GOTO_TIED_OUTPUT) \
    $(wildcard include/config/ARCH_HAS_COPY_MC) \
    $(wildcard include/config/X86_INTEL_USERCOPY) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/smap.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/tlbflush.h \
  /home/nixon/kernel-build-env/tree/include/linux/mmu_notifier.h \
  /home/nixon/kernel-build-env/tree/include/linux/interval_tree.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/invpcid.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/pti.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/uaccess_64.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/runtime-const.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/access_ok.h \
    $(wildcard include/config/ALTERNATE_USER_ADDRESS_SPACE) \
  /home/nixon/kernel-build-env/tree/include/linux/cred.h \
  /home/nixon/kernel-build-env/tree/include/linux/capability.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/capability.h \
  /home/nixon/kernel-build-env/tree/include/linux/key.h \
    $(wildcard include/config/KEY_NOTIFICATIONS) \
    $(wildcard include/config/NET) \
  /home/nixon/kernel-build-env/tree/include/linux/assoc_array.h \
    $(wildcard include/config/ASSOCIATIVE_ARRAY) \
  /home/nixon/kernel-build-env/tree/include/linux/sched/user.h \
    $(wildcard include/config/EPOLL) \
    $(wildcard include/config/VFIO_PCI_ZDEV_KVM) \
    $(wildcard include/config/IOMMUFD) \
    $(wildcard include/config/SECRETMEM) \
    $(wildcard include/config/WATCH_QUEUE) \
  /home/nixon/kernel-build-env/tree/include/linux/pid.h \
  /home/nixon/kernel-build-env/tree/include/linux/rhashtable-types.h \
  /home/nixon/kernel-build-env/tree/include/linux/posix-timers.h \
  /home/nixon/kernel-build-env/tree/include/linux/alarmtimer.h \
    $(wildcard include/config/RTC_CLASS) \
  /home/nixon/kernel-build-env/tree/include/linux/timerqueue.h \
  /home/nixon/kernel-build-env/tree/include/linux/rcuref.h \
  /home/nixon/kernel-build-env/tree/include/linux/iommu-debug-pagealloc.h \
    $(wildcard include/config/IOMMU_DEBUG_PAGEALLOC) \
  /home/nixon/kernel-build-env/tree/include/linux/huge_mm.h \
    $(wildcard include/config/PGTABLE_HAS_HUGE_LEAVES) \
    $(wildcard include/config/PERSISTENT_HUGE_ZERO_FOLIO) \
  /home/nixon/kernel-build-env/tree/include/linux/fs.h \
    $(wildcard include/config/FANOTIFY_ACCESS_PERMISSIONS) \
    $(wildcard include/config/FS_POSIX_ACL) \
    $(wildcard include/config/CGROUP_WRITEBACK) \
    $(wildcard include/config/IMA) \
    $(wildcard include/config/FILE_LOCKING) \
    $(wildcard include/config/FSNOTIFY) \
    $(wildcard include/config/FS_DAX) \
    $(wildcard include/config/BLOCK) \
    $(wildcard include/config/UNICODE) \
  /home/nixon/kernel-build-env/tree/include/linux/fs/super.h \
  /home/nixon/kernel-build-env/tree/include/linux/fs/super_types.h \
    $(wildcard include/config/QUOTA) \
    $(wildcard include/config/FS_ENCRYPTION) \
    $(wildcard include/config/FS_VERITY) \
  /home/nixon/kernel-build-env/tree/include/linux/fs_dirent.h \
  /home/nixon/kernel-build-env/tree/include/linux/errseq.h \
  /home/nixon/kernel-build-env/tree/include/linux/list_lru.h \
  /home/nixon/kernel-build-env/tree/include/linux/list_bl.h \
  /home/nixon/kernel-build-env/tree/include/linux/uuid.h \
  /home/nixon/kernel-build-env/tree/include/linux/percpu-rwsem.h \
  /home/nixon/kernel-build-env/tree/include/linux/rcu_sync.h \
  /home/nixon/kernel-build-env/tree/include/linux/quota.h \
    $(wildcard include/config/QUOTA_NETLINK_INTERFACE) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/dqblk_xfs.h \
  /home/nixon/kernel-build-env/tree/include/linux/dqblk_v1.h \
  /home/nixon/kernel-build-env/tree/include/linux/dqblk_v2.h \
  /home/nixon/kernel-build-env/tree/include/linux/dqblk_qtree.h \
  /home/nixon/kernel-build-env/tree/include/linux/projid.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/quota.h \
  /home/nixon/kernel-build-env/tree/include/linux/unicode.h \
  /home/nixon/kernel-build-env/tree/include/linux/dcache.h \
  /home/nixon/kernel-build-env/tree/include/linux/rculist_bl.h \
  /home/nixon/kernel-build-env/tree/include/linux/lockref.h \
    $(wildcard include/config/ARCH_USE_CMPXCHG_LOCKREF) \
  /home/nixon/kernel-build-env/tree/include/linux/stringhash.h \
    $(wildcard include/config/DCACHE_WORD_ACCESS) \
  /home/nixon/kernel-build-env/tree/include/linux/vfsdebug.h \
    $(wildcard include/config/DEBUG_VFS) \
  /home/nixon/kernel-build-env/tree/include/linux/wait_bit.h \
  /home/nixon/kernel-build-env/tree/include/linux/kdev_t.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/kdev_t.h \
  /home/nixon/kernel-build-env/tree/include/linux/path.h \
  /home/nixon/kernel-build-env/tree/include/linux/semaphore.h \
  /home/nixon/kernel-build-env/tree/include/linux/fcntl.h \
    $(wildcard include/config/ARCH_32BIT_OFF_T) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/fcntl.h \
  arch/x86/include/generated/uapi/asm/fcntl.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/fcntl.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/openat2.h \
  /home/nixon/kernel-build-env/tree/include/linux/migrate_mode.h \
  /home/nixon/kernel-build-env/tree/include/linux/delayed_call.h \
  /home/nixon/kernel-build-env/tree/include/linux/ioprio.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/rt.h \
  /home/nixon/kernel-build-env/tree/include/linux/iocontext.h \
    $(wildcard include/config/BLK_ICQ) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/ioprio.h \
  /home/nixon/kernel-build-env/tree/include/linux/mount.h \
  /home/nixon/kernel-build-env/tree/include/linux/mnt_idmapping.h \
  /home/nixon/kernel-build-env/tree/include/linux/rw_hint.h \
  /home/nixon/kernel-build-env/tree/include/linux/file_ref.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/fs.h \
  /home/nixon/kernel-build-env/tree/include/linux/vmstat.h \
    $(wildcard include/config/VM_EVENT_COUNTERS) \
    $(wildcard include/config/DEBUG_TLBFLUSH) \
    $(wildcard include/config/PER_VMA_LOCK_STATS) \
  /home/nixon/kernel-build-env/tree/include/linux/vm_event_item.h \
    $(wildcard include/config/BALLOON) \
    $(wildcard include/config/BALLOON_MIGRATION) \
    $(wildcard include/config/X86) \
    $(wildcard include/config/DEBUG_STACK_USAGE) \
  /home/nixon/kernel-build-env/tree/include/linux/poll.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/poll.h \
  arch/x86/include/generated/uapi/asm/poll.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/poll.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/eventpoll.h \
  /home/nixon/kernel-build-env/tree/include/linux/ring_buffer_types.h \
    $(wildcard include/config/HAVE_64BIT_ALIGNED_ACCESS) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/local.h \
  /home/nixon/kernel-build-env/tree/include/linux/seq_file.h \
  /home/nixon/kernel-build-env/tree/include/linux/string_helpers.h \
  /home/nixon/kernel-build-env/tree/include/linux/ctype.h \
  /home/nixon/kernel-build-env/tree/include/linux/string_choices.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/trace_mmap.h \
  /home/nixon/kernel-build-env/tree/include/linux/trace_seq.h \
  /home/nixon/kernel-build-env/tree/include/linux/seq_buf.h \
  /home/nixon/kernel-build-env/tree/include/linux/perf_event.h \
    $(wildcard include/config/HAVE_HW_BREAKPOINT) \
    $(wildcard include/config/FUNCTION_TRACER) \
    $(wildcard include/config/CGROUP_PERF) \
    $(wildcard include/config/PERF_GUEST_MEDIATED_PMU) \
    $(wildcard include/config/CPU_SUP_INTEL) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/perf_event.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/bpf_perf_event.h \
  arch/x86/include/generated/uapi/asm/bpf_perf_event.h \
  /home/nixon/kernel-build-env/tree/include/uapi/asm-generic/bpf_perf_event.h \
  /home/nixon/kernel-build-env/tree/include/linux/ptrace.h \
  /home/nixon/kernel-build-env/tree/include/linux/pid_namespace.h \
    $(wildcard include/config/MEMFD_CREATE) \
    $(wildcard include/config/PID_NS) \
  /home/nixon/kernel-build-env/tree/include/linux/nsproxy.h \
  /home/nixon/kernel-build-env/tree/include/linux/ns_common.h \
  /home/nixon/kernel-build-env/tree/include/linux/ns/ns_common_types.h \
    $(wildcard include/config/IPC_NS) \
    $(wildcard include/config/NET_NS) \
    $(wildcard include/config/TIME_NS) \
    $(wildcard include/config/UTS_NS) \
  /home/nixon/kernel-build-env/tree/include/linux/ns/nstree_types.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/nsfs.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/ptrace.h \
  /home/nixon/kernel-build-env/tree/include/linux/seccomp.h \
    $(wildcard include/config/HAVE_ARCH_SECCOMP_FILTER) \
    $(wildcard include/config/SECCOMP_FILTER) \
    $(wildcard include/config/CHECKPOINT_RESTORE) \
    $(wildcard include/config/SECCOMP_CACHE_DEBUG) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/seccomp.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/perf_event.h \
    $(wildcard include/config/PERF_EVENTS_AMD_BRS) \
  /home/nixon/kernel-build-env/tree/include/linux/static_call.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/static_call.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/text-patching.h \
    $(wildcard include/config/UML_X86) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/stacktrace.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cpu_entry_area.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/intel_ds.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/switch_to.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/task_stack.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/magic.h \
  arch/x86/include/generated/asm/local64.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/local64.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/hw_breakpoint.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/hw_breakpoint.h \
  /home/nixon/kernel-build-env/tree/include/linux/kdebug.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/kdebug.h \
  /home/nixon/kernel-build-env/tree/include/linux/ftrace.h \
    $(wildcard include/config/TRACER_SNAPSHOT) \
    $(wildcard include/config/HAVE_FUNCTION_GRAPH_FREGS) \
    $(wildcard include/config/HAVE_DYNAMIC_FTRACE_WITH_ARGS) \
    $(wildcard include/config/HAVE_FTRACE_REGS_HAVING_PT_REGS) \
    $(wildcard include/config/HAVE_REGS_AND_STACK_ACCESS_API) \
    $(wildcard include/config/DYNAMIC_FTRACE_WITH_REGS) \
    $(wildcard include/config/DYNAMIC_FTRACE_WITH_ARGS) \
    $(wildcard include/config/DYNAMIC_FTRACE_WITH_DIRECT_CALLS) \
    $(wildcard include/config/DYNAMIC_FTRACE_WITH_JMP) \
    $(wildcard include/config/STACK_TRACER) \
    $(wildcard include/config/DYNAMIC_FTRACE_WITH_CALL_OPS) \
    $(wildcard include/config/FUNCTION_GRAPH_RETVAL) \
    $(wildcard include/config/FTRACE_SYSCALLS) \
  /home/nixon/kernel-build-env/tree/include/linux/trace_recursion.h \
    $(wildcard include/config/FTRACE_RECORD_RECURSION) \
    $(wildcard include/config/FTRACE_VALIDATE_RCU_IS_WATCHING) \
  /home/nixon/kernel-build-env/tree/include/linux/trace_clock.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/trace_clock.h \
  /home/nixon/kernel-build-env/tree/include/linux/kallsyms.h \
    $(wildcard include/config/KALLSYMS_ALL) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/ftrace.h \
    $(wildcard include/config/HAVE_FENTRY) \
  /home/nixon/kernel-build-env/tree/include/linux/irq_work.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/irq_work.h \
  /home/nixon/kernel-build-env/tree/include/linux/jump_label_ratelimit.h \
  /home/nixon/kernel-build-env/tree/include/linux/perf_regs.h \
    $(wildcard include/config/HAVE_PERF_REGS) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/perf_regs.h \
  /home/nixon/kernel-build-env/tree/include/linux/cgroup.h \
    $(wildcard include/config/DEBUG_CGROUP_REF) \
    $(wildcard include/config/CGROUP_CPUACCT) \
    $(wildcard include/config/SOCK_CGROUP_DATA) \
    $(wildcard include/config/CGROUP_DATA) \
    $(wildcard include/config/CGROUP_BPF) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/cgroupstats.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/taskstats.h \
  /home/nixon/kernel-build-env/tree/include/linux/user_namespace.h \
    $(wildcard include/config/INOTIFY_USER) \
    $(wildcard include/config/FANOTIFY) \
    $(wildcard include/config/BINFMT_MISC) \
    $(wildcard include/config/PERSISTENT_KEYRINGS) \
  /home/nixon/kernel-build-env/tree/include/linux/rculist_nulls.h \
  /home/nixon/kernel-build-env/tree/include/linux/cgroup-defs.h \
    $(wildcard include/config/CGROUP_NET_CLASSID) \
    $(wildcard include/config/CGROUP_NET_PRIO) \
  /home/nixon/kernel-build-env/tree/include/linux/u64_stats_sync.h \
  /home/nixon/kernel-build-env/tree/include/linux/bpf-cgroup-defs.h \
    $(wildcard include/config/BPF_LSM) \
  /home/nixon/kernel-build-env/tree/include/linux/psi_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/cgroup_subsys.h \
    $(wildcard include/config/CGROUP_DEVICE) \
    $(wildcard include/config/CGROUP_FREEZER) \
    $(wildcard include/config/CGROUP_HUGETLB) \
    $(wildcard include/config/CGROUP_PIDS) \
    $(wildcard include/config/CGROUP_RDMA) \
    $(wildcard include/config/CGROUP_MISC) \
    $(wildcard include/config/CGROUP_DMEM) \
    $(wildcard include/config/CGROUP_DEBUG) \
  /home/nixon/kernel-build-env/tree/include/linux/cgroup_namespace.h \
  /home/nixon/kernel-build-env/tree/include/linux/cgroup_refcnt.h \
  /home/nixon/kernel-build-env/tree/include/linux/security.h \
    $(wildcard include/config/SECURITY_NETWORK) \
    $(wildcard include/config/SECURITY_PATH) \
    $(wildcard include/config/SECURITY_INFINIBAND) \
    $(wildcard include/config/SECURITY_NETWORK_XFRM) \
    $(wildcard include/config/SECURITYFS) \
  /home/nixon/kernel-build-env/tree/include/linux/kernel_read_file.h \
  /home/nixon/kernel-build-env/tree/include/linux/file.h \
  /home/nixon/kernel-build-env/tree/include/linux/sockptr.h \
  /home/nixon/kernel-build-env/tree/include/linux/bpf.h \
    $(wildcard include/config/DEBUG_KERNEL) \
    $(wildcard include/config/FINEIBT) \
    $(wildcard include/config/BPF_JIT_ALWAYS_ON) \
    $(wildcard include/config/INET) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/bpf.h \
    $(wildcard include/config/BPF_LIRC_MODE2) \
    $(wildcard include/config/EFFICIENT_UNALIGNED_ACCESS) \
    $(wildcard include/config/IP_ROUTE_CLASSID) \
    $(wildcard include/config/BPF_KPROBE_OVERRIDE) \
    $(wildcard include/config/XFRM) \
    $(wildcard include/config/IPV6) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/bpf_common.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/filter.h \
  /home/nixon/kernel-build-env/tree/include/linux/bpf_defs.h \
  /home/nixon/kernel-build-env/tree/include/crypto/sha2.h \
  /home/nixon/kernel-build-env/tree/include/linux/bpfptr.h \
  /home/nixon/kernel-build-env/tree/include/linux/btf.h \
  /home/nixon/kernel-build-env/tree/include/linux/bsearch.h \
  /home/nixon/kernel-build-env/tree/include/linux/btf_ids.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/btf.h \
  /home/nixon/kernel-build-env/tree/include/linux/rcupdate_trace.h \
    $(wildcard include/config/TASKS_TRACE_RCU_NO_MB) \
  /home/nixon/kernel-build-env/tree/include/linux/memcontrol.h \
    $(wildcard include/config/MEMCG_NMI_SAFETY_REQUIRES_ATOMIC) \
  /home/nixon/kernel-build-env/tree/include/linux/page_counter.h \
  /home/nixon/kernel-build-env/tree/include/linux/vmpressure.h \
  /home/nixon/kernel-build-env/tree/include/linux/eventfd.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/eventfd.h \
  /home/nixon/kernel-build-env/tree/include/linux/writeback.h \
  /home/nixon/kernel-build-env/tree/include/linux/flex_proportions.h \
  /home/nixon/kernel-build-env/tree/include/linux/backing-dev-defs.h \
    $(wildcard include/config/DEBUG_FS) \
  /home/nixon/kernel-build-env/tree/include/linux/blk_types.h \
    $(wildcard include/config/FAIL_MAKE_REQUEST) \
    $(wildcard include/config/BLK_CGROUP_IOCOST) \
    $(wildcard include/config/BLK_INLINE_ENCRYPTION) \
    $(wildcard include/config/BLK_DEV_INTEGRITY) \
  /home/nixon/kernel-build-env/tree/include/linux/bvec.h \
  /home/nixon/kernel-build-env/tree/include/linux/highmem.h \
  /home/nixon/kernel-build-env/tree/include/linux/cacheflush.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cacheflush.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/cacheflush.h \
  /home/nixon/kernel-build-env/tree/include/linux/kmsan.h \
  /home/nixon/kernel-build-env/tree/include/linux/dma-direction.h \
  /home/nixon/kernel-build-env/tree/include/linux/highmem-internal.h \
  /home/nixon/kernel-build-env/tree/include/linux/folio_batch.h \
  /home/nixon/kernel-build-env/tree/include/linux/cfi.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/cfi.h \
    $(wildcard include/config/FINEIBT_BHI) \
    $(wildcard include/config/FUNCTION_PADDING_CFI) \
  /home/nixon/kernel-build-env/tree/include/linux/xattr.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/xattr.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/libc-compat.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/rqspinlock.h \
    $(wildcard include/config/QUEUED_SPINLOCKS) \
  /home/nixon/kernel-build-env/tree/include/asm-generic/rqspinlock.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/lsm.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/unistd.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/unistd.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/unistd.h \
  arch/x86/include/generated/uapi/asm/unistd_64.h \
  arch/x86/include/generated/asm/unistd_64_x32.h \
  arch/x86/include/generated/asm/unistd_32_ia32.h \
  /home/nixon/kernel-build-env/tree/include/linux/lsm/selinux.h \
    $(wildcard include/config/SECURITY_SELINUX) \
  /home/nixon/kernel-build-env/tree/include/linux/lsm/smack.h \
    $(wildcard include/config/SECURITY_SMACK) \
  /home/nixon/kernel-build-env/tree/include/linux/lsm/apparmor.h \
    $(wildcard include/config/SECURITY_APPARMOR) \
  /home/nixon/kernel-build-env/tree/include/linux/lsm/bpf.h \
  /home/nixon/kernel-build-env/tree/include/linux/tracepoint.h \
    $(wildcard include/config/HAVE_SYSCALL_TRACEPOINTS) \
  /home/nixon/kernel-build-env/tree/include/linux/suspend.h \
    $(wildcard include/config/VT) \
    $(wildcard include/config/SUSPEND) \
    $(wildcard include/config/HIBERNATION) \
    $(wildcard include/config/HIBERNATION_SNAPSHOT_DEV) \
    $(wildcard include/config/PM_SLEEP_DEBUG) \
    $(wildcard include/config/PM_AUTOSLEEP) \
  /home/nixon/kernel-build-env/tree/include/linux/swap.h \
    $(wildcard include/config/THP_SWAP) \
  /home/nixon/kernel-build-env/tree/include/linux/pagemap.h \
  /home/nixon/kernel-build-env/tree/include/linux/hugetlb_inline.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/mempolicy.h \
  /home/nixon/kernel-build-env/tree/include/linux/freezer.h \
  /home/nixon/kernel-build-env/tree/include/linux/tick.h \
    $(wildcard include/config/GENERIC_CLOCKEVENTS) \
    $(wildcard include/config/TICK_ONESHOT) \
    $(wildcard include/config/GENERIC_CLOCKEVENTS_BROADCAST) \
  /home/nixon/kernel-build-env/tree/include/linux/clockchips.h \
    $(wildcard include/config/ARCH_HAS_TICK_BROADCAST) \
  /home/nixon/kernel-build-env/tree/include/linux/clocksource.h \
    $(wildcard include/config/GENERIC_GETTIMEOFDAY) \
    $(wildcard include/config/CLOCKSOURCE_WATCHDOG) \
    $(wildcard include/config/ARCH_CLOCKSOURCE_INIT) \
    $(wildcard include/config/TIMER_PROBE) \
  /home/nixon/kernel-build-env/tree/include/linux/of.h \
    $(wildcard include/config/OF_DYNAMIC) \
    $(wildcard include/config/SPARC) \
    $(wildcard include/config/OF_PROMTREE) \
    $(wildcard include/config/OF_KOBJ) \
    $(wildcard include/config/OF_NUMA) \
    $(wildcard include/config/OF_OVERLAY) \
  /home/nixon/kernel-build-env/tree/include/linux/property.h \
  /home/nixon/kernel-build-env/tree/include/linux/fwnode.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/io.h \
    $(wildcard include/config/MTRR) \
    $(wildcard include/config/X86_PAT) \
  arch/x86/include/generated/asm/early_ioremap.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/early_ioremap.h \
    $(wildcard include/config/GENERIC_EARLY_IOREMAP) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/shared/io.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/io.h \
    $(wildcard include/config/GENERIC_IOMAP) \
    $(wildcard include/config/TRACE_MMIO_ACCESS) \
    $(wildcard include/config/HAS_IOPORT) \
    $(wildcard include/config/GENERIC_IOREMAP) \
    $(wildcard include/config/HAS_IOPORT_MAP) \
  /home/nixon/kernel-build-env/tree/include/asm-generic/iomap.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/pci_iomap.h \
    $(wildcard include/config/PCI) \
    $(wildcard include/config/NO_GENERIC_PCI_IOPORT_MAP) \
    $(wildcard include/config/GENERIC_PCI_IOMAP) \
  /home/nixon/kernel-build-env/tree/include/linux/logic_pio.h \
    $(wildcard include/config/INDIRECT_PIO) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/clocksource.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/vdso/clocksource.h \
  /home/nixon/kernel-build-env/tree/include/vdso/clocksource.h \
  /home/nixon/kernel-build-env/tree/include/linux/sysrq.h \
    $(wildcard include/config/MAGIC_SYSRQ) \
  /home/nixon/kernel-build-env/tree/include/linux/kprobes.h \
    $(wildcard include/config/KRETPROBE_ON_RETHOOK) \
    $(wildcard include/config/OPTPROBES) \
    $(wildcard include/config/KPROBES_ON_FTRACE) \
  /home/nixon/kernel-build-env/tree/include/linux/objpool.h \
  /home/nixon/kernel-build-env/tree/include/linux/rethook.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/kprobes.h \
  /home/nixon/kernel-build-env/tree/include/asm-generic/kprobes.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/insn.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/inat.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/inat_types.h \
  /home/nixon/kernel-build-env/tree/include/linux/oom.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/oom.h \
  /home/nixon/kernel-build-env/tree/include/linux/smpboot.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/isolation.h \
    $(wildcard include/config/CPU_ISOLATION) \
  /home/nixon/kernel-build-env/tree/include/linux/sched/clock.h \
    $(wildcard include/config/ARCH_WANTS_NO_INSTR) \
    $(wildcard include/config/GENERIC_SCHED_CLOCK) \
    $(wildcard include/config/HAVE_UNSTABLE_SCHED_CLOCK) \
  /home/nixon/kernel-build-env/tree/include/linux/context_tracking.h \
    $(wildcard include/config/HAVE_CONTEXT_TRACKING_USER_OFFSTACK) \
    $(wildcard include/config/CONTEXT_TRACKING_USER_FORCE) \
  /home/nixon/kernel-build-env/tree/kernel/rcu/../time/tick-internal.h \
  /home/nixon/kernel-build-env/tree/include/linux/hrtimer_bases.h \
  /home/nixon/kernel-build-env/tree/kernel/rcu/../time/timekeeping.h \
  /home/nixon/kernel-build-env/tree/kernel/rcu/../time/tick-sched.h \
  /home/nixon/kernel-build-env/tree/kernel/rcu/tree.h \
  /home/nixon/kernel-build-env/tree/include/linux/rtmutex.h \
    $(wildcard include/config/DEBUG_RT_MUTEXES) \
  /home/nixon/kernel-build-env/tree/kernel/rcu/rcu_segcblist.h \
  /home/nixon/kernel-build-env/tree/kernel/rcu/rcu.h \
    $(wildcard include/config/RCU_TRACE) \
    $(wildcard include/config/RCU_CPU_STALL_NOTIFIER) \
  /home/nixon/kernel-build-env/tree/include/trace/events/rcu.h \
  /home/nixon/kernel-build-env/tree/include/trace/define_trace.h \
  /home/nixon/kernel-build-env/tree/kernel/rcu/tree_stall.h \
    $(wildcard include/config/RCU_EXP_CPU_STALL_TIMEOUT) \
    $(wildcard include/config/RCU_CPU_STALL_TIMEOUT) \
  /home/nixon/kernel-build-env/tree/include/linux/console.h \
    $(wildcard include/config/VGA_CONSOLE) \
    $(wildcard include/config/PRINTK_EXECUTION_CTX) \
    $(wildcard include/config/TTY) \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/vesa.h \
  /home/nixon/kernel-build-env/tree/include/linux/kvm_para.h \
  /home/nixon/kernel-build-env/tree/include/uapi/linux/kvm_para.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/kvm_para.h \
    $(wildcard include/config/KVM_GUEST) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/kvm_para.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/tdx.h \
    $(wildcard include/config/INTEL_TDX_GUEST) \
    $(wildcard include/config/INTEL_TDX_HOST) \
  /home/nixon/kernel-build-env/tree/include/linux/kvm_types.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/kvm_types.h \
    $(wildcard include/config/KVM_AMD) \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/trapnr.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/shared/tdx.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/shared/tdx_errno.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/uapi/asm/mce.h \
  /home/nixon/kernel-build-env/tree/arch/x86/include/asm/tdx_global_metadata.h \
  /home/nixon/kernel-build-env/tree/include/linux/rcu_notifier.h \
  /home/nixon/kernel-build-env/tree/kernel/rcu/tree_exp.h \
  /home/nixon/kernel-build-env/tree/kernel/rcu/tree_nocb.h \
    $(wildcard include/config/RCU_NOCB_CPU_DEFAULT_ALL) \
  /home/nixon/kernel-build-env/tree/kernel/rcu/tree_plugin.h \
    $(wildcard include/config/RCU_BOOST_DELAY) \
    $(wildcard include/config/RCU_EQS_DEBUG) \
  /home/nixon/kernel-build-env/tree/kernel/rcu/../locking/rtmutex_common.h \
  /home/nixon/kernel-build-env/tree/include/linux/sched/wake_q.h \

kernel/rcu/tree.o: $(deps_kernel/rcu/tree.o)

$(deps_kernel/rcu/tree.o):
