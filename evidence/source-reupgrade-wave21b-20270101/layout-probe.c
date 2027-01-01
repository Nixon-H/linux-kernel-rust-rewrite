// SPDX-License-Identifier: GPL-2.0
/* Comprehensive layout/constant probe for wave-21b build_utility conversion.
 * Compile with the exact kernel rq-offsets gcc invocation; extract ->NAME $val
 * ascii records from the assembly output.  No code is executed. */
#define COMPILE_OFFSETS
#include <linux/kbuild.h>
#include <linux/types.h>
#include <linux/sched.h>
#include <linux/sched/task.h>
#include <linux/sched/topology.h>
#include <linux/sched/cputime.h>
#include <linux/cpufreq.h>
#include <linux/wait.h>
#include <linux/wait_bit.h>
#include <linux/swait.h>
#include <linux/completion.h>
#include <linux/sched/loadavg.h>
#include <linux/sched/isolation.h>
#include <linux/kthread.h>
#include <linux/irq_work.h>
#include <linux/static_key.h>
#include <linux/cpumask.h>
#include "sched.h"

/* helper that does not depend on asm-offsets DEFINE naming */
#define P(name, val) DEFINE(name, val)
#define OFF(n, s, f) DEFINE(n, offsetof(struct s, f))
#define SZ(n, s) DEFINE(n, sizeof(struct s))
#define AL(n, s) DEFINE(n, __alignof__(struct s))

int main(void)
{
	/* ---- struct rq ---- */
	SZ(SZ_rq, rq);
	AL(AL_rq, rq);
	OFF(RQ_nr_running, rq, nr_running);
	OFF(RQ_ttwu_pending, rq, ttwu_pending);
	OFF(RQ_cpu_capacity, rq, cpu_capacity);
	OFF(RQ_curr, rq, curr);
	OFF(RQ_idle, rq, idle);
	OFF(RQ_nr_switches, rq, nr_switches);
	OFF(RQ_lock, rq, __lock);
	OFF(RQ_cfs, rq, cfs);
	OFF(RQ_rt, rq, rt);
	OFF(RQ_dl, rq, dl);
#ifdef CONFIG_SCHED_CACHE
	OFF(RQ_cpu_epoch_lock, rq, cpu_epoch_lock);
	OFF(RQ_cpu_runtime, rq, cpu_runtime);
	OFF(RQ_cpu_epoch, rq, cpu_epoch);
	OFF(RQ_cpu_epoch_next, rq, cpu_epoch_next);
#endif
	OFF(RQ_fair_server, rq, fair_server);
	OFF(RQ_nr_uninterruptible, rq, nr_uninterruptible);
	OFF(RQ_dl_server, rq, dl_server);
	OFF(RQ_stop, rq, stop);
	OFF(RQ_next_class, rq, next_class);
	OFF(RQ_next_balance, rq, next_balance);
	OFF(RQ_prev_mm, rq, prev_mm);
	OFF(RQ_clock_task, rq, clock_task);
	OFF(RQ_clock_pelt, rq, clock_pelt);
	OFF(RQ_clock, rq, clock);
	OFF(RQ_lost_idle_time, rq, lost_idle_time);
	OFF(RQ_clock_update_flags, rq, clock_update_flags);
	OFF(RQ_clock_pelt_idle, rq, clock_pelt_idle);
	OFF(RQ_clock_idle, rq, clock_idle);
	OFF(RQ_last_seen_need_resched_ns, rq, last_seen_need_resched_ns);
	OFF(RQ_ticks_without_resched, rq, ticks_without_resched);
	OFF(RQ_rd, rq, rd);
	OFF(RQ_sd, rq, sd);
	OFF(RQ_balance_callback, rq, balance_callback);
	OFF(RQ_nohz_idle_balance, rq, nohz_idle_balance);
	OFF(RQ_idle_balance, rq, idle_balance);
	OFF(RQ_misfit_task_load, rq, misfit_task_load);
	OFF(RQ_active_balance, rq, active_balance);
	OFF(RQ_push_cpu, rq, push_cpu);
	OFF(RQ_cpu, rq, cpu);
	OFF(RQ_online, rq, online);
	OFF(RQ_cfs_tasks, rq, cfs_tasks);
	OFF(RQ_avg_rt, rq, avg_rt);
	OFF(RQ_avg_dl, rq, avg_dl);
	OFF(RQ_idle_stamp, rq, idle_stamp);
	OFF(RQ_avg_idle, rq, avg_idle);
	OFF(RQ_max_idle_balance_cost, rq, max_idle_balance_cost);
#ifdef CONFIG_HOTPLUG_CPU
	OFF(RQ_hotplug_wait, rq, hotplug_wait);
#endif
	OFF(RQ_calc_load_update, rq, calc_load_update);
	OFF(RQ_calc_load_active, rq, calc_load_active);
	OFF(RQ_nr_pinned, rq, nr_pinned);
	OFF(RQ_push_busy, rq, push_busy);
	OFF(RQ_scratch_mask, rq, scratch_mask);
	OFF(RQ_nr_iowait, rq, nr_iowait);
#ifdef CONFIG_SCHED_CACHE
	OFF(RQ_nr_pref_llc_running, rq, nr_pref_llc_running);
	OFF(RQ_nr_llc_running, rq, nr_llc_running);
#endif

	/* ---- struct cfs_rq ---- */
	SZ(SZ_cfs_rq, cfs_rq);
	OFF(CFS_load, cfs_rq, load);
	OFF(CFS_nr_queued, cfs_rq, nr_queued);
	OFF(CFS_h_nr_queued, cfs_rq, h_nr_queued);
	OFF(CFS_h_nr_runnable, cfs_rq, h_nr_runnable);
	OFF(CFS_h_nr_idle, cfs_rq, h_nr_idle);
	OFF(CFS_sum_w_vruntime, cfs_rq, sum_w_vruntime);
	OFF(CFS_sum_weight, cfs_rq, sum_weight);
	OFF(CFS_zero_vruntime, cfs_rq, zero_vruntime);
	OFF(CFS_sum_shift, cfs_rq, sum_shift);
	OFF(CFS_tasks_timeline, cfs_rq, tasks_timeline);
	OFF(CFS_curr, cfs_rq, curr);
	OFF(CFS_next, cfs_rq, next);
	OFF(CFS_h_curr, cfs_rq, h_curr);
	OFF(CFS_avg, cfs_rq, avg);
	OFF(CFS_removed, cfs_rq, removed);

	/* ---- struct rt_rq ---- */
	SZ(SZ_rt_rq, rt_rq);
	OFF(RT_active, rt_rq, active);
	OFF(RT_rt_nr_running, rt_rq, rt_nr_running);
	OFF(RT_rr_nr_running, rt_rq, rr_nr_running);
	OFF(RT_rt_queued, rt_rq, rt_queued);

	/* ---- struct dl_rq ---- */
	SZ(SZ_dl_rq, dl_rq);
	OFF(DL_root, dl_rq, root);
	OFF(DL_dl_nr_running, dl_rq, dl_nr_running);
	OFF(DL_running_bw, dl_rq, running_bw);
	OFF(DL_this_bw, dl_rq, this_bw);

	/* ---- struct root_domain ---- */
	SZ(SZ_root_domain, root_domain);
	OFF(RD_refcount, root_domain, refcount);
	OFF(RD_rto_count, root_domain, rto_count);
	OFF(RD_rcu, root_domain, rcu);
	OFF(RD_span, root_domain, span);
	OFF(RD_online, root_domain, online);
	OFF(RD_overloaded, root_domain, overloaded);
	OFF(RD_overutilized, root_domain, overutilized);
	OFF(RD_dlo_mask, root_domain, dlo_mask);
	OFF(RD_dlo_count, root_domain, dlo_count);
	OFF(RD_dl_bw, root_domain, dl_bw);
	OFF(RD_cpudl, root_domain, cpudl);
	OFF(RD_visit_cookie, root_domain, visit_cookie);
#ifdef HAVE_RT_PUSH_IPI
	OFF(RD_rto_push_work, root_domain, rto_push_work);
	OFF(RD_rto_lock, root_domain, rto_lock);
	OFF(RD_rto_loop, root_domain, rto_loop);
	OFF(RD_rto_cpu, root_domain, rto_cpu);
	OFF(RD_rto_loop_next, root_domain, rto_loop_next);
	OFF(RD_rto_loop_start, root_domain, rto_loop_start);
#endif
	OFF(RD_rto_mask, root_domain, rto_mask);
	OFF(RD_cpupri, root_domain, cpupri);
	OFF(RD_pd, root_domain, pd);

	/* ---- struct cpupri / cpupri_vec ---- */
	SZ(SZ_cpupri, cpupri);
	SZ(SZ_cpupri_vec, cpupri_vec);
	OFF(CPV_count, cpupri_vec, count);
	OFF(CPV_mask, cpupri_vec, mask);
	OFF(CP_pri_to_cpu, cpupri, pri_to_cpu);
	OFF(CP_cpu_to_pri, cpupri, cpu_to_pri);
	P(CPUPRI_NR_PRIORITIES_V, CPUPRI_NR_PRIORITIES);
	P(CPUPRI_INVALID_V, CPUPRI_INVALID);
	P(CPUPRI_NORMAL_V, CPUPRI_NORMAL);
	P(CPUPRI_HIGHER_V, CPUPRI_HIGHER);

	/* ---- struct sched_class ---- */
	SZ(SZ_sched_class, sched_class);
#ifdef CONFIG_UCLAMP_TASK
	OFF(SC_uclamp_enabled, sched_class, uclamp_enabled);
#endif
	OFF(SC_enqueue_task, sched_class, enqueue_task);
	OFF(SC_dequeue_task, sched_class, dequeue_task);
	OFF(SC_yield_task, sched_class, yield_task);
	OFF(SC_yield_to_task, sched_class, yield_to_task);
	OFF(SC_wakeup_preempt, sched_class, wakeup_preempt);
	OFF(SC_balance, sched_class, balance);
	OFF(SC_pick_task, sched_class, pick_task);
	OFF(SC_put_prev_task, sched_class, put_prev_task);
	OFF(SC_set_next_task, sched_class, set_next_task);
	OFF(SC_select_task_rq, sched_class, select_task_rq);
	OFF(SC_migrate_task_rq, sched_class, migrate_task_rq);
	OFF(SC_task_woken, sched_class, task_woken);
	OFF(SC_set_cpus_allowed, sched_class, set_cpus_allowed);
	OFF(SC_rq_online, sched_class, rq_online);
	OFF(SC_rq_offline, sched_class, rq_offline);
	OFF(SC_find_lock_rq, sched_class, find_lock_rq);
	OFF(SC_task_tick, sched_class, task_tick);
	OFF(SC_task_fork, sched_class, task_fork);
	OFF(SC_task_dead, sched_class, task_dead);
	OFF(SC_switching_from, sched_class, switching_from);
	OFF(SC_switched_from, sched_class, switched_from);
	OFF(SC_switching_to, sched_class, switching_to);
	OFF(SC_switched_to, sched_class, switched_to);
	OFF(SC_get_prio, sched_class, get_prio);
	OFF(SC_prio_changed, sched_class, prio_changed);
	OFF(SC_reweight_task, sched_class, reweight_task);
	OFF(SC_get_rr_interval, sched_class, get_rr_interval);
	OFF(SC_update_curr, sched_class, update_curr);

	/* ---- sched domain support structs ---- */
	SZ(SZ_sched_domain, sched_domain);
	OFF(SD_parent, sched_domain, parent);
	OFF(SD_child, sched_domain, child);
	OFF(SD_groups, sched_domain, groups);
	OFF(SD_min_interval, sched_domain, min_interval);
	OFF(SD_max_interval, sched_domain, max_interval);
	OFF(SD_busy_factor, sched_domain, busy_factor);
	OFF(SD_imbalance_pct, sched_domain, imbalance_pct);
	OFF(SD_cache_nice_tries, sched_domain, cache_nice_tries);
	OFF(SD_nohz_idle, sched_domain, nohz_idle);
	OFF(SD_flags, sched_domain, flags);
	OFF(SD_level, sched_domain, level);
	OFF(SD_last_balance, sched_domain, last_balance);
	OFF(SD_balance_interval, sched_domain, balance_interval);
	OFF(SD_nr_balance_failed, sched_domain, nr_balance_failed);
	OFF(SD_newidle_call, sched_domain, newidle_call);
	OFF(SD_newidle_success, sched_domain, newidle_success);
	OFF(SD_newidle_ratio, sched_domain, newidle_ratio);
	OFF(SD_newidle_stamp, sched_domain, newidle_stamp);
	OFF(SD_max_newidle_lb_cost, sched_domain, max_newidle_lb_cost);
	OFF(SD_last_decay_max_lb_cost, sched_domain, last_decay_max_lb_cost);
#ifdef CONFIG_SCHED_CACHE
	OFF(SD_llc_max, sched_domain, llc_max);
	OFF(SD_llc_counts, sched_domain, llc_counts);
	OFF(SD_llc_bytes, sched_domain, llc_bytes);
#endif
	OFF(SD_name, sched_domain, name);
	OFF(SD_private, sched_domain, private);
	OFF(SD_shared, sched_domain, shared);
	OFF(SD_span_weight, sched_domain, span_weight);

	SZ(SZ_sched_group, sched_group);
	OFF(SG_next, sched_group, next);
	OFF(SG_ref, sched_group, ref);
	OFF(SG_group_weight, sched_group, group_weight);
	OFF(SG_cores, sched_group, cores);
	OFF(SG_sgc, sched_group, sgc);
	OFF(SG_flags, sched_group, flags);
	OFF(SG_asym_prefer_cpu, sched_group, asym_prefer_cpu);

	SZ(SZ_sgc, sched_group_capacity);
	OFF(SGC_id, sched_group_capacity, id);
	OFF(SGC_ref, sched_group_capacity, ref);
	OFF(SGC_capacity, sched_group_capacity, capacity);
	OFF(SGC_min_capacity, sched_group_capacity, min_capacity);
	OFF(SGC_max_capacity, sched_group_capacity, max_capacity);

	SZ(SZ_sds, sched_domain_shared);
	OFF(SDS_ref, sched_domain_shared, ref);
	OFF(SDS_nr_busy_cpus, sched_domain_shared, nr_busy_cpus);
	OFF(SDS_has_idle_cores, sched_domain_shared, has_idle_cores);
	OFF(SDS_nr_idle_scan, sched_domain_shared, nr_idle_scan);
#ifdef CONFIG_SCHED_CACHE
	OFF(SDS_util_avg, sched_domain_shared, util_avg);
	OFF(SDS_capacity, sched_domain_shared, capacity);
#endif

	SZ(SZ_sd_data, sd_data);
	SZ(SZ_sdtl, sched_domain_topology_level);
	OFF(SDTL_mask, sched_domain_topology_level, mask);
	OFF(SDTL_sd_flags, sched_domain_topology_level, sd_flags);
	OFF(SDTL_numa_level, sched_domain_topology_level, numa_level);
	OFF(SDTL_data, sched_domain_topology_level, data);
	OFF(SDTL_name, sched_domain_topology_level, name);

	/* ---- cpumask sizing ---- */
	SZ(SZ_cpumask, cpumask);
	P(NR_CPUS_V, NR_CPUS);

	/* ---- SD flags ---- */
	P(V_SD_BALANCE_NEWIDLE, SD_BALANCE_NEWIDLE);
	P(V_SD_BALANCE_EXEC, SD_BALANCE_EXEC);
	P(V_SD_BALANCE_FORK, SD_BALANCE_FORK);
	P(V_SD_BALANCE_WAKE, SD_BALANCE_WAKE);
	P(V_SD_WAKE_AFFINE, SD_WAKE_AFFINE);
	P(V_SD_ASYM_CPUCAPACITY, SD_ASYM_CPUCAPACITY);
	P(V_SD_ASYM_CPUCAPACITY_FULL, SD_ASYM_CPUCAPACITY_FULL);
	P(V_SD_SHARE_CPUCAPACITY, SD_SHARE_CPUCAPACITY);
	P(V_SD_CLUSTER, SD_CLUSTER);
	P(V_SD_SHARE_LLC, SD_SHARE_LLC);
	P(V_SD_SERIALIZE, SD_SERIALIZE);
	P(V_SD_ASYM_PACKING, SD_ASYM_PACKING);
	P(V_SD_PREFER_SIBLING, SD_PREFER_SIBLING);
	P(V_SD_NUMA, SD_NUMA);
	P(V___SD_FLAG_CNT, __SD_FLAG_CNT);
	P(V_SDF_SHARED_CHILD, SDF_SHARED_CHILD);
	P(V_SDF_SHARED_PARENT, SDF_SHARED_PARENT);
	P(V_SDF_NEEDS_GROUPS, SDF_NEEDS_GROUPS);

	/* ---- task flags / state ---- */
	P(V_TASK_RUNNING, TASK_RUNNING);
	P(V_TASK_INTERRUPTIBLE, TASK_INTERRUPTIBLE);
	P(V_TASK_UNINTERRUPTIBLE, TASK_UNINTERRUPTIBLE);
	P(V_TASK_KILLABLE, TASK_KILLABLE);
	P(V_TASK_WAKEKILL, TASK_WAKEKILL);
	P(V_TASK_NORMAL, TASK_NORMAL);
	P(V_WQ_FLAG_EXCLUSIVE, WQ_FLAG_EXCLUSIVE);
	P(V_WQ_FLAG_WOKEN, WQ_FLAG_WOKEN);
	P(V_WQ_FLAG_CUSTOM, WQ_FLAG_CUSTOM);
	P(V_WQ_FLAG_DONE, WQ_FLAG_DONE);
	P(V_WQ_FLAG_PRIORITY, WQ_FLAG_PRIORITY);
	P(V_WF_SYNC, WF_SYNC);
	P(V_WF_CURRENT_CPU, WF_CURRENT_CPU);
	P(V_MAX_RT_PRIO, MAX_RT_PRIO);
	P(V_SCHED_CAPACITY_SCALE, SCHED_CAPACITY_SCALE);
	P(V_HZ_V, HZ);
	P(V_TICK_NSEC, TICK_NSEC);
	P(V_NSEC_PER_SEC, NSEC_PER_SEC);
	P(V_NSEC_PER_USEC, NSEC_PER_USEC);
	P(V_NSEC_PER_MSEC, NSEC_PER_MSEC);
	P(V_MAX_SCHEDULE_TIMEOUT, MAX_SCHEDULE_TIMEOUT);
	P(V_ERESTARTSYS, ERESTARTSYS);
	P(V_EINTR, EINTR);
	P(V_EAGAIN, EAGAIN);
	P(V_ENOMEM, ENOMEM);
	P(V_EINVAL, EINVAL);
	P(V_EBUSY, EBUSY);
	P(V_EPERM, EPERM);
	P(V_INITIAL_JIFFIES, INITIAL_JIFFIES);
	P(V_FSHIFT, FSHIFT);
	P(V_FIXED_1, FIXED_1);
	P(V_LOAD_FREQ, LOAD_FREQ);
	P(V_EXP_1, EXP_1);
	P(V_EXP_5, EXP_5);
	P(V_EXP_15, EXP_15);
	P(V_CPUFREQ_RELATION_L, CPUFREQ_RELATION_L);
	P(V_CPUFREQ_NEED_UPDATE_LIMITS, CPUFREQ_NEED_UPDATE_LIMITS);
	P(V_CPUFREQ_GOV_DYNAMIC_SWITCHING, CPUFREQ_GOV_DYNAMIC_SWITCHING);
	P(V_SCHED_DEADLINE, SCHED_DEADLINE);
	P(V_SCHED_FLAG_SUGOV, SCHED_FLAG_SUGOV);
	P(V_HK_TYPE_MAX, HK_TYPE_MAX);
	P(V_HK_TYPE_DOMAIN_BOOT, HK_TYPE_DOMAIN_BOOT);
	P(V_HK_TYPE_DOMAIN, HK_TYPE_DOMAIN);
	P(V_HK_TYPE_MANAGED_IRQ, HK_TYPE_MANAGED_IRQ);
	P(V_HK_TYPE_KERNEL_NOISE, HK_TYPE_KERNEL_NOISE);
	P(V_HK_TYPE_TIMER, HK_TYPE_TIMER);
	P(V_TASK_COMM_LEN, TASK_COMM_LEN);
	P(V_BITS_PER_LONG, BITS_PER_LONG);

	/* ---- swait/wait/completion structs ---- */
	SZ(SZ_wait_queue_head, wait_queue_head);
	OFF(WQH_lock, wait_queue_head, lock);
	OFF(WQH_head, wait_queue_head, head);
	SZ(SZ_wait_queue_entry, wait_queue_entry);
	OFF(WQE_flags, wait_queue_entry, flags);
	OFF(WQE_private, wait_queue_entry, private);
	OFF(WQE_func, wait_queue_entry, func);
	OFF(WQE_entry, wait_queue_entry, entry);
	SZ(SZ_swait_queue_head, swait_queue_head);
	OFF(SWQH_lock, swait_queue_head, lock);
	OFF(SWQH_task_list, swait_queue_head, task_list);
	SZ(SZ_swait_queue, swait_queue);
	OFF(SWQ_task, swait_queue, task);
	OFF(SWQ_task_list, swait_queue, task_list);
	SZ(SZ_completion, completion);
	OFF(COMP_done, completion, done);
	OFF(COMP_wait, completion, wait);
	SZ(SZ_wait_bit_key, wait_bit_key);
	OFF(WBK_flags, wait_bit_key, flags);
	OFF(WBK_bit_nr, wait_bit_key, bit_nr);
	OFF(WBK_timeout, wait_bit_key, timeout);
	SZ(SZ_wait_bit_queue_entry, wait_bit_queue_entry);
	OFF(WBQE_key, wait_bit_queue_entry, key);
	OFF(WBQE_wq_entry, wait_bit_queue_entry, wq_entry);

	/* ---- sched_entity (validate bindgen) ---- */
	SZ(SZ_sched_entity, sched_entity);
	OFF(SE_load, sched_entity, load);
	OFF(SE_h_load, sched_entity, h_load);
	OFF(SE_min_vruntime, sched_entity, min_vruntime);
	OFF(SE_min_slice, sched_entity, min_slice);
	OFF(SE_max_slice, sched_entity, max_slice);
	OFF(SE_sched_delayed, sched_entity, sched_delayed);
	OFF(SE_rel_deadline, sched_entity, rel_deadline);
	OFF(SE_prev_sum_exec_runtime, sched_entity, prev_sum_exec_runtime);
	OFF(SE_vlag, sched_entity, vlag);
	OFF(SE_vprot, sched_entity, vprot);
	OFF(SE_run_node, sched_entity, run_node);
	OFF(SE_group_node, sched_entity, group_node);
	OFF(SE_on_rq, sched_entity, on_rq);
	OFF(SE_exec_start, sched_entity, exec_start);
	OFF(SE_sum_exec_runtime, sched_entity, sum_exec_runtime);
	OFF(SE_nr_migrations, sched_entity, nr_migrations);
	OFF(SE_vruntime, sched_entity, vruntime);
	OFF(SE_deadline, sched_entity, deadline);
	OFF(SE_slice, sched_entity, slice);
	OFF(SE_custom_slice, sched_entity, custom_slice);
	OFF(SE_avg, sched_entity, avg);

	/* ---- sched_avg ---- */
	SZ(SZ_sched_avg, sched_avg);
	OFF(SA_last_update_time, sched_avg, last_update_time);
	OFF(SA_load_sum, sched_avg, load_sum);
	OFF(SA_runnable_sum, sched_avg, runnable_sum);
	OFF(SA_util_sum, sched_avg, util_sum);
	OFF(SA_period_contrib, sched_avg, period_contrib);
	OFF(SA_load_avg, sched_avg, load_avg);
	OFF(SA_runnable_avg, sched_avg, runnable_avg);
	OFF(SA_util_avg, sched_avg, util_avg);
	OFF(SA_util_est, sched_avg, util_est);

	/* ---- sched_statistics (config probe) ---- */
#ifdef CONFIG_SCHEDSTATS
	P(V_HAVE_SCHEDSTATS, 1);
	SZ(SZ_sched_statistics, sched_statistics);
#else
	P(V_HAVE_SCHEDSTATS, 0);
#endif
	P(SZOF_task_stats, sizeof(((struct task_struct *)0)->stats));

	/* ---- misc ---- */
	SZ(SZ_load_weight, load_weight);
	P(V_SCHED_FIXEDPOINT_SHIFT, SCHED_FIXEDPOINT_SHIFT);
	P(V_SCHED_FIXEDPOINT_SCALE, SCHED_FIXEDPOINT_SCALE);

	return 0;
}
