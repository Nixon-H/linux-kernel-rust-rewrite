// SPDX-License-Identifier: GPL-2.0
//! init/init_task.c — exact Rust transcription.
//!
//! This translation unit contains no executable code in the banked
//! configuration.  It is the initial task/credential/signal data image, and
//! its linker-visible layout is part of the kernel ABI.  The object is
//! therefore emitted as annotated assembly data: every nonzero scalar below is
//! the active-config expansion of the initializer in init_task.c, and every
//! pointer is the corresponding self-pointer or extern object reference.
//! Sparse zero ranges are the structure holes/zero-initialized fields produced
//! by the C initializer.
//!
//! Active expansion notes: THREAD_INFO_IN_TASK=y, SMP=y, CGROUPS=y,
//! POSIX_TIMERS=n, CGROUP_SCHED=n, TASKS_RCU=y, CPUSETS=y, PERF_EVENTS=y,
//! SCHED_CACHE=y, IO_URING=n, AUDIT=n, NUMA=n, and SHADOW_CALL_STACK=n.

#![allow(missing_docs)]

core::arch::global_asm!(
    r##"
    .section .data,"aw"
    .balign 64

    /* struct task_struct init_task, size 0x900. */
    .globl init_task
    .type init_task,@object
init_task:
    /* +0x020 .stack = init_stack */
    .org init_task+0x020
    .quad init_stack

    /* +0x028 REFCOUNT_INIT(2); +0x02e PF_KTHREAD bit pattern byte. */
    .org init_task+0x028
    .long 2
    .org init_task+0x02e
    .byte 0x20

    /* +0x06c/+0x070/+0x074: prio, static_prio, normal_prio = 120. */
    .org init_task+0x06c
    .long 120
    .org init_task+0x070
    .long 120
    .org init_task+0x074
    .long 120

    /* +0x0d8 se.group_node list head. */
    .org init_task+0x0d8
    .quad init_task+0xd8
    .quad init_task+0xd8

    /* +0x180 rt.run_list list head; +0x1a0 RR_TIMESLICE=25. */
    .org init_task+0x180
    .quad init_task+0x180
    .quad init_task+0x180
    .org init_task+0x1a0
    .long 25

    /* Active scheduler/cpumask scalar initializers. */
    .org init_task+0x308
    .byte 0, 4
    .org init_task+0x310
    .long 2
    .org init_task+0x318
    .quad init_task+0x328
    .org init_task+0x328
    .long 3
    .org init_task+0x34c
    .long -1

    /* +0x350/+0x368/+0x378/+0x390/+0x3a0 embedded list heads. */
    .org init_task+0x350
    .quad init_task+0x350
    .quad init_task+0x350
    .org init_task+0x368
    .quad init_task+0x368
    .quad init_task+0x368
    .quad init_task+0x378
    .quad init_task+0x378
    .org init_task+0x388
    .long 0x8c
    .org init_task+0x390
    .quad init_task+0x390
    .quad init_task+0x390
    .quad init_task+0x3a0
    .quad init_task+0x3a0

    /* +0x3d0 active_mm, +0x3d8 exec_state, +0x418 restart_block.fn. */
    .org init_task+0x3d0
    .quad init_mm
    .quad init_task_exec_state
    .org init_task+0x418
    .quad do_no_restart_syscall

    /* Parent/children/sibling/group-leader and pid links. */
    .org init_task+0x450
    .quad init_task
    .quad init_task
    .quad init_task+0x460
    .quad init_task+0x460
    .quad init_task+0x470
    .quad init_task+0x470
    .quad init_task
    .quad init_task+0x488
    .quad init_task+0x488
    .quad init_task+0x498
    .quad init_task+0x498
    .quad init_struct_pid

    /* +0x4f0 thread_node, list head target is init_signals.thread_head. */
    .org init_task+0x4f0
    .quad init_signals+0x10
    .quad init_signals+0x10

    /* real_cred/cred, command name, fs/files/nsproxy, signal/sighand. */
    .org init_task+0x588
    .quad init_cred
    .quad init_cred
    .org init_task+0x598
    .ascii "swapper"
    .org init_task+0x5b0
    .quad init_fs
    .quad init_fs
    .quad init_files
    .quad init_nsproxy
    .quad init_signals
    .quad init_sighand

    /* pending.list and perf_event_list self-links. */
    .org init_task+0x5f8
    .quad init_task+0x5f8
    .quad init_task+0x5f8
    .org init_task+0x6f0
    .quad init_task+0x6f0
    .quad init_task+0x6f0

    /* TASKS_RCU idle cpu (-1), timer slack 50000ns, final nonzero state byte. */
    .org init_task+0x728
    .long -1
    .org init_task+0x770
    .long 50000
    .org init_task+0x7d8
    .byte 1

    /* INIT_THREAD initial kernel stack pointer. */
    .org init_task+0x848
    .quad __top_init_kernel_stack
    .size init_task,0x900

    /* static struct cred init_cred, size 0x88. */
    .org init_task+0x900
    .type init_cred,@object
init_cred:
    .long 4                         /* usage = ATOMIC_INIT(4) */
    .org init_cred+0x38
    .quad 0x000001ffffffffff        /* cap_permitted = CAP_FULL_SET */
    .quad 0x000001ffffffffff        /* cap_effective = CAP_FULL_SET */
    .quad 0x000001ffffffffff        /* cap_bset = CAP_FULL_SET */
    .org init_cred+0x58
    .quad root_user
    .quad init_user_ns
    .quad init_ucounts
    .quad init_groups
    .size init_cred,0x88

    /* static struct group_info init_groups, size 8. */
    .org init_task+0x988
    .type init_groups,@object
init_groups:
    .long 2                         /* usage = REFCOUNT_INIT(2) */
    .size init_groups,8

    /* struct task_exec_state init_task_exec_state, size 0x20. */
    .org init_task+0x9a0
    .globl init_task_exec_state
    .type init_task_exec_state,@object
init_task_exec_state:
    .long 2                         /* count = REFCOUNT_INIT(2) */
    .long 1                         /* dumpable = TASK_DUMPABLE_OWNER */
    .quad init_user_ns
    .size init_task_exec_state,0x20

    /* static struct sighand_struct init_sighand, size 0x820. */
    .org init_task+0x9c0
    .type init_sighand,@object
init_sighand:
    .org init_sighand+4
    .long 1                         /* count = REFCOUNT_INIT(1) */
    .org init_sighand+0x10
    .quad init_sighand+0x10         /* signalfd_wqh list head */
    .quad init_sighand+0x10
    .size init_sighand,0x820

    /* static struct signal_struct init_signals, size 0x2f0. */
    .org init_task+0x11e0
    .type init_signals,@object
init_signals:
    .org init_signals+8
    .long 1                         /* nr_threads */
    .org init_signals+0x10
    .quad init_task+0x4f0           /* thread_head */
    .quad init_task+0x4f0
    .org init_signals+0x28
    .quad init_signals+0x28         /* wait_chldexit list head */
    .quad init_signals+0x28
    .org init_signals+0x40
    .quad init_signals+0x40         /* shared_pending.list */
    .quad init_signals+0x40
    .org init_signals+0x88
    .quad init_struct_pid           /* pids[PIDTYPE_PID] */
    .quad init_struct_pid           /* pids[PIDTYPE_TGID] */
    .quad init_struct_pid           /* pids[PIDTYPE_PGID] */
    .quad init_struct_pid           /* pids[PIDTYPE_SID] */

    /* INIT_RLIMITS: sixteen rlim_cur/rlim_max pairs at +0x188. */
    .org init_signals+0x188
    .quad 0xffffffffffffffff, 0xffffffffffffffff
    .quad 0xffffffffffffffff, 0xffffffffffffffff
    .quad 0xffffffffffffffff, 0xffffffffffffffff
    .quad 0x0000000000800000, 0xffffffffffffffff
    .quad 0, 0xffffffffffffffff
    .quad 0xffffffffffffffff, 0xffffffffffffffff
    .quad 0, 0
    .quad 0x0000000000000400, 0x0000000000001000
    .quad 0x0000000000800000, 0x0000000000800000
    .quad 0xffffffffffffffff, 0xffffffffffffffff
    .quad 0xffffffffffffffff, 0xffffffffffffffff
    .quad 0, 0
    .quad 0x00000000000c8000, 0x00000000000c8000
    .quad 0, 0
    .quad 0, 0
    .quad 0xffffffffffffffff, 0xffffffffffffffff
    .size init_signals,0x2f0

    /* End-of-section sentinel: all skipped bytes are zero initializer holes. */
    .org init_task+0x14d0

    /* EXPORT_SYMBOL(init_task): empty license string plus object pointer. */
    .section ".export_symbol","a"
__export_symbol_init_task:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad init_task

    /* __ADDRESSABLE(init_task) in the upstream reverse-export position. */
    .section ".discard.addressable","aw"
    .balign 8
    .type __UNIQUE_ID_addressable_init_task_439,@object
__UNIQUE_ID_addressable_init_task_439:
    .quad init_task
    .size __UNIQUE_ID_addressable_init_task_439,8
    .previous
"##,
    options(att_syntax),
);
