// SPDX-License-Identifier: GPL-2.0-only
//! Exact sched-class tables for the policy quartet, emitted into the custom
//! linker sections used by DEFINE_SCHED_CLASS() upstream.

use super::build_policy_abi as abi;
use super::build_policy_deadline as dl;
use super::build_policy_idle as idle;
use super::build_policy_rt as rt;
use super::build_policy_sched as sched;
use kernel::ffi::c_void;

const Z: *const c_void = core::ptr::null();

#[link_section = "__dl_sched_class"]
#[export_name = "dl_sched_class"]
pub(crate) static DL_SCHED_CLASS: abi::SchedClassMirror = abi::SchedClassMirror {
    slots: [
        dl::enqueue_task_dl_impl as *const c_void,
        dl::dequeue_task_dl_impl as *const c_void,
        dl::yield_task_dl_impl as *const c_void,
        Z,
        dl::wakeup_preempt_dl_impl as *const c_void,
        dl::balance_dl_impl as *const c_void,
        dl::pick_task_dl_impl as *const c_void,
        dl::put_prev_task_dl_impl as *const c_void,
        dl::set_next_task_dl_impl as *const c_void,
        dl::select_task_rq_dl_impl as *const c_void,
        dl::migrate_task_rq_dl_impl as *const c_void,
        dl::task_woken_dl_impl as *const c_void,
        dl::set_cpus_allowed_dl_impl as *const c_void,
        dl::rq_online_dl_impl as *const c_void,
        dl::rq_offline_dl_impl as *const c_void,
        dl::find_lock_later_rq_impl as *const c_void,
        dl::task_tick_dl_impl as *const c_void,
        dl::task_fork_dl_impl as *const c_void,
        Z,
        Z,
        dl::switched_from_dl_impl as *const c_void,
        Z,
        dl::switched_to_dl_impl as *const c_void,
        dl::get_prio_dl_impl as *const c_void,
        dl::prio_changed_dl_impl as *const c_void,
        Z,
        Z,
        dl::update_curr_dl_impl as *const c_void,
    ],
};

#[link_section = "__rt_sched_class"]
#[export_name = "rt_sched_class"]
pub(crate) static RT_SCHED_CLASS: abi::SchedClassMirror = abi::SchedClassMirror {
    slots: [
        rt::enqueue_task_rt_impl as *const c_void,
        rt::dequeue_task_rt_impl as *const c_void,
        rt::yield_task_rt_impl as *const c_void,
        Z,
        rt::wakeup_preempt_rt_impl as *const c_void,
        rt::balance_rt_impl as *const c_void,
        rt::pick_task_rt_impl as *const c_void,
        rt::put_prev_task_rt_impl as *const c_void,
        rt::set_next_task_rt_impl as *const c_void,
        rt::select_task_rq_rt_impl as *const c_void,
        Z,
        rt::task_woken_rt_impl as *const c_void,
        sched::set_cpus_allowed_common as *const c_void,
        rt::rq_online_rt_impl as *const c_void,
        rt::rq_offline_rt_impl as *const c_void,
        rt::find_lock_lowest_rq_impl as *const c_void,
        rt::task_tick_rt_impl as *const c_void,
        Z,
        Z,
        Z,
        rt::switched_from_rt_impl as *const c_void,
        Z,
        rt::switched_to_rt_impl as *const c_void,
        Z,
        rt::prio_changed_rt_impl as *const c_void,
        Z,
        rt::get_rr_interval_rt_impl as *const c_void,
        rt::update_curr_rt_impl as *const c_void,
    ],
};

#[link_section = "__idle_sched_class"]
#[export_name = "idle_sched_class"]
pub(crate) static IDLE_SCHED_CLASS: abi::SchedClassMirror = abi::SchedClassMirror {
    slots: [
        Z,
        idle::dequeue_task_idle_impl as *const c_void,
        Z,
        Z,
        idle::wakeup_preempt_idle_impl as *const c_void,
        idle::balance_idle_impl as *const c_void,
        idle::pick_task_idle_impl as *const c_void,
        idle::put_prev_task_idle_impl as *const c_void,
        idle::set_next_task_idle_impl as *const c_void,
        idle::select_task_rq_idle_impl as *const c_void,
        Z,
        Z,
        sched::set_cpus_allowed_common as *const c_void,
        Z,
        Z,
        Z,
        idle::task_tick_idle_impl as *const c_void,
        Z,
        Z,
        Z,
        Z,
        idle::switching_to_idle_impl as *const c_void,
        Z,
        Z,
        idle::prio_changed_idle_impl as *const c_void,
        Z,
        Z,
        idle::update_curr_idle_impl as *const c_void,
    ],
};
