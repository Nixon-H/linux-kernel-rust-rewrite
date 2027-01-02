// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/build_policy.c`.
//!
//! Upstream `build_policy.o` is one textual-inclusion translation unit:
//! idle.c, rt.c, cpudeadline.c, pelt.c, cputime.c, deadline.c, and syscalls.c
//! in that order.  This crate mirrors those inclusions as Rust modules while
//! preserving the single-object kernel ABI boundary and scheduler-private data
//! layouts used by the sibling core/fair/build_utility objects.
//!
//! Active configuration validated for this port: x86-64 SMP=y, NR_CPUS=2,
//! HZ=250 periodic tick, CPUMASK_OFFSTACK unset, CPU_FREQ=y, HOTPLUG_CPU=y,
//! IRQ_WORK=y (hence HAVE_RT_PUSH_IPI), TICK_CPU_ACCOUNTING=y; RT_GROUP_SCHED,
//! FAIR_GROUP_SCHED, CGROUP_SCHED, UCLAMP_TASK, SCHEDSTATS, SCHED_CORE,
//! SCHED_CLASS_EXT, CPU_IDLE, HIGH_RES_TIMERS, NO_HZ_COMMON, NUMA, and
//! ENERGY_MODEL are unset.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]
#![allow(clippy::undocumented_unsafe_blocks)]

mod build_policy_abi;
mod build_policy_sched;
mod build_policy_cpudeadline;
mod build_policy_pelt;
mod build_policy_cputime;
mod build_policy_idle;
mod build_policy_rt;
mod build_policy_deadline;
mod build_policy_syscalls;
mod build_policy_classes;
