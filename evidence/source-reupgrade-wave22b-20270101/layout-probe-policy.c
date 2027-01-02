#include "/home/nixon/kernel-build-env/pristine-7.3.7/kernel/sched/sched.h"
#include <uapi/linux/sched/types.h>

#define DEFINE_HEX(sym, val) asm volatile("\n.ascii \"D#" #sym "=0x%0\"\n" :: "i" (val))
#define OFFSETOF(type, member) __builtin_offsetof(type, member)

void layout_probe_policy_defs(void)
{
    DEFINE_HEX(SIZEOF_RQ, sizeof(struct rq));
    DEFINE_HEX(RQ_DONOR, OFFSETOF(struct rq, donor));
    DEFINE_HEX(RQ_CURR, OFFSETOF(struct rq, curr));
    DEFINE_HEX(RQ_RT, OFFSETOF(struct rq, rt));
    DEFINE_HEX(RQ_DL, OFFSETOF(struct rq, dl));
    DEFINE_HEX(RQ_FAIR_SERVER, OFFSETOF(struct rq, fair_server));
    DEFINE_HEX(RQ_LOCK, OFFSETOF(struct rq, __lock));
    DEFINE_HEX(SIZEOF_RT_RQ, sizeof(struct rt_rq));
    DEFINE_HEX(RT_RQ_HIGHEST, OFFSETOF(struct rt_rq, highest_prio));
    DEFINE_HEX(RT_RQ_PUSHABLE, OFFSETOF(struct rt_rq, pushable_tasks));
    DEFINE_HEX(SIZEOF_DL_RQ, sizeof(struct dl_rq));
    DEFINE_HEX(DL_RQ_EARLIEST, OFFSETOF(struct dl_rq, earliest_dl));
    DEFINE_HEX(DL_RQ_CURR, OFFSETOF(struct dl_rq, curr));
    DEFINE_HEX(DL_RQ_RUNNING_BW, OFFSETOF(struct dl_rq, running_bw));
    DEFINE_HEX(DL_RQ_BW_RATIO, OFFSETOF(struct dl_rq, bw_ratio));
    DEFINE_HEX(SIZEOF_ROOT_DOMAIN, sizeof(struct root_domain));
    DEFINE_HEX(SIZEOF_CPUDL, sizeof(struct cpudl));
    DEFINE_HEX(CPUDL_LOCK, OFFSETOF(struct cpudl, lock));
    DEFINE_HEX(CPUDL_SIZE, OFFSETOF(struct cpudl, size));
    DEFINE_HEX(CPUDL_FREE_CPUS, OFFSETOF(struct cpudl, free_cpus));
    DEFINE_HEX(CPUDL_ELEMENTS, OFFSETOF(struct cpudl, elements));
    DEFINE_HEX(SIZEOF_CPUDL_ITEM, sizeof(struct cpudl_item));
    DEFINE_HEX(CPUDL_ITEM_DL, OFFSETOF(struct cpudl_item, dl));
    DEFINE_HEX(CPUDL_ITEM_CPU, OFFSETOF(struct cpudl_item, cpu));
    DEFINE_HEX(CPUDL_ITEM_IDX, OFFSETOF(struct cpudl_item, idx));
    DEFINE_HEX(SIZEOF_RQ_FLAGS, sizeof(struct rq_flags));
    DEFINE_HEX(RQ_FLAGS_FLAGS, OFFSETOF(struct rq_flags, flags));
    DEFINE_HEX(RQ_FLAGS_COOKIE, OFFSETOF(struct rq_flags, cookie));
    DEFINE_HEX(RQ_FLAGS_CLOCK_UPDATE, OFFSETOF(struct rq_flags, clock_update_flags));
    DEFINE_HEX(SIZEOF_AFFINITY_CONTEXT, sizeof(struct affinity_context));
    DEFINE_HEX(AC_NEW_MASK, OFFSETOF(struct affinity_context, new_mask));
    DEFINE_HEX(AC_USER_MASK, OFFSETOF(struct affinity_context, user_mask));
    DEFINE_HEX(AC_FLAGS, OFFSETOF(struct affinity_context, flags));
    DEFINE_HEX(SIZEOF_SCHED_CLASS, sizeof(struct sched_class));
    DEFINE_HEX(SC_ENQUEUE, OFFSETOF(struct sched_class, enqueue_task));
    DEFINE_HEX(SC_DEQUEUE, OFFSETOF(struct sched_class, dequeue_task));
    DEFINE_HEX(SC_YIELD, OFFSETOF(struct sched_class, yield_task));
    DEFINE_HEX(SC_YIELD_TO, OFFSETOF(struct sched_class, yield_to_task));
    DEFINE_HEX(SC_WAKEUP_PREEMPT, OFFSETOF(struct sched_class, wakeup_preempt));
    DEFINE_HEX(SC_BALANCE, OFFSETOF(struct sched_class, balance));
    DEFINE_HEX(SC_PICK_TASK, OFFSETOF(struct sched_class, pick_task));
    DEFINE_HEX(SC_PUT_PREV, OFFSETOF(struct sched_class, put_prev_task));
    DEFINE_HEX(SC_SET_NEXT, OFFSETOF(struct sched_class, set_next_task));
    DEFINE_HEX(SC_SELECT_RQ, OFFSETOF(struct sched_class, select_task_rq));
    DEFINE_HEX(SC_MIGRATE, OFFSETOF(struct sched_class, migrate_task_rq));
    DEFINE_HEX(SC_TASK_WOKEN, OFFSETOF(struct sched_class, task_woken));
    DEFINE_HEX(SC_SET_CPUS, OFFSETOF(struct sched_class, set_cpus_allowed));
    DEFINE_HEX(SC_RQ_ONLINE, OFFSETOF(struct sched_class, rq_online));
    DEFINE_HEX(SC_RQ_OFFLINE, OFFSETOF(struct sched_class, rq_offline));
    DEFINE_HEX(SC_FIND_LOCK_RQ, OFFSETOF(struct sched_class, find_lock_rq));
    DEFINE_HEX(SC_TASK_TICK, OFFSETOF(struct sched_class, task_tick));
    DEFINE_HEX(SC_TASK_FORK, OFFSETOF(struct sched_class, task_fork));
    DEFINE_HEX(SC_TASK_DEAD, OFFSETOF(struct sched_class, task_dead));
    DEFINE_HEX(SC_SWITCHING_FROM, OFFSETOF(struct sched_class, switching_from));
    DEFINE_HEX(SC_SWITCHED_FROM, OFFSETOF(struct sched_class, switched_from));
    DEFINE_HEX(SC_SWITCHING_TO, OFFSETOF(struct sched_class, switching_to));
    DEFINE_HEX(SC_SWITCHED_TO, OFFSETOF(struct sched_class, switched_to));
    DEFINE_HEX(SC_GET_PRIO, OFFSETOF(struct sched_class, get_prio));
    DEFINE_HEX(SC_PRIO_CHANGED, OFFSETOF(struct sched_class, prio_changed));
    DEFINE_HEX(SC_REWEIGHT, OFFSETOF(struct sched_class, reweight_task));
    DEFINE_HEX(SC_GET_RR, OFFSETOF(struct sched_class, get_rr_interval));
    DEFINE_HEX(SC_UPDATE_CURR, OFFSETOF(struct sched_class, update_curr));
    DEFINE_HEX(SIZEOF_SCHED_ATTR, sizeof(struct sched_attr));
    DEFINE_HEX(SA_SIZE, OFFSETOF(struct sched_attr, size));
    DEFINE_HEX(SA_POLICY, OFFSETOF(struct sched_attr, sched_policy));
    DEFINE_HEX(SA_FLAGS, OFFSETOF(struct sched_attr, sched_flags));
    DEFINE_HEX(SA_NICE, OFFSETOF(struct sched_attr, sched_nice));
    DEFINE_HEX(SA_PRIORITY, OFFSETOF(struct sched_attr, sched_priority));
    DEFINE_HEX(SA_RUNTIME, OFFSETOF(struct sched_attr, sched_runtime));
    DEFINE_HEX(SA_DEADLINE, OFFSETOF(struct sched_attr, sched_deadline));
    DEFINE_HEX(SA_PERIOD, OFFSETOF(struct sched_attr, sched_period));
    DEFINE_HEX(SA_UTIL_MIN, OFFSETOF(struct sched_attr, sched_util_min));
    DEFINE_HEX(SA_UTIL_MAX, OFFSETOF(struct sched_attr, sched_util_max));
    DEFINE_HEX(SIZEOF_SCHED_DL_ENTITY, sizeof(struct sched_dl_entity));
    DEFINE_HEX(DLSE_TIMER, OFFSETOF(struct sched_dl_entity, dl_timer));
    DEFINE_HEX(DLSE_INACTIVE_TIMER, OFFSETOF(struct sched_dl_entity, inactive_timer));
    DEFINE_HEX(DLSE_RQ, OFFSETOF(struct sched_dl_entity, rq));
    DEFINE_HEX(DLSE_SERVER_PICK, OFFSETOF(struct sched_dl_entity, server_pick_task));
    DEFINE_HEX(SIZEOF_HRTIMER, sizeof(struct hrtimer));
    DEFINE_HEX(HRTIMER_NODE, OFFSETOF(struct hrtimer, node));
    DEFINE_HEX(HRTIMER_FUNCTION, OFFSETOF(struct hrtimer, function));
    DEFINE_HEX(SIZEOF_BALANCE_CALLBACK, sizeof(struct balance_callback));
    DEFINE_HEX(BC_NEXT, OFFSETOF(struct balance_callback, next));
    DEFINE_HEX(BC_FUNC, OFFSETOF(struct balance_callback, func));
}
