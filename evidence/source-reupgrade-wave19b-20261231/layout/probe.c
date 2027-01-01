#include "vma_internal.h"
#include "vma.h"
#include <linux/mm_types.h>
#include <asm-generic/tlb.h>
#include <linux/personality.h>

/* Copy of the private struct mmap_state from mm/vma.c, byte-for-byte in
 * declaration order. */
struct mmap_state_probe {
	struct mm_struct *mm;
	struct vma_iterator *vmi;
	unsigned long addr;
	unsigned long end;
	pgoff_t pgoff;
	pgoff_t anon_pgoff;
	unsigned long pglen;
	union {
		vm_flags_t vm_flags;
		vma_flags_t vma_flags;
	};
	struct file *file;
	pgprot_t page_prot;
	const struct vm_operations_struct *vm_ops;
	void *vm_private_data;
	unsigned long charged;
	struct vm_area_struct *prev;
	struct vm_area_struct *next;
	struct vma_munmap_struct vms;
	struct ma_state mas_detach;
	struct maple_tree mt_detach;
	bool check_ksm_early :1;
	bool file_doesnt_need_get :1;
};

#define RETFN(name, expr) unsigned long name(void) { return (unsigned long)(expr); }

RETFN(c_size_vma_merge_struct, sizeof(struct vma_merge_struct))
RETFN(c_off_vmg_mm, offsetof(struct vma_merge_struct, mm))
RETFN(c_off_vmg_vmi, offsetof(struct vma_merge_struct, vmi))
RETFN(c_off_vmg_prev, offsetof(struct vma_merge_struct, prev))
RETFN(c_off_vmg_middle, offsetof(struct vma_merge_struct, middle))
RETFN(c_off_vmg_next, offsetof(struct vma_merge_struct, next))
RETFN(c_off_vmg_target, offsetof(struct vma_merge_struct, target))
RETFN(c_off_vmg_start, offsetof(struct vma_merge_struct, start))
RETFN(c_off_vmg_end, offsetof(struct vma_merge_struct, end))
RETFN(c_off_vmg_pgoff, offsetof(struct vma_merge_struct, pgoff))
RETFN(c_off_vmg_anon_pgoff, offsetof(struct vma_merge_struct, anon_pgoff))
RETFN(c_off_vmg_flags, offsetof(struct vma_merge_struct, vma_flags))
RETFN(c_off_vmg_file, offsetof(struct vma_merge_struct, file))
RETFN(c_off_vmg_anon_vma, offsetof(struct vma_merge_struct, anon_vma))
RETFN(c_off_vmg_policy, offsetof(struct vma_merge_struct, policy))
RETFN(c_off_vmg_uffd, offsetof(struct vma_merge_struct, uffd_ctx))
RETFN(c_size_uffd, sizeof(struct vm_userfaultfd_ctx))
RETFN(c_off_vmg_anon_name, offsetof(struct vma_merge_struct, anon_name))
RETFN(c_off_vmg_state, offsetof(struct vma_merge_struct, state))
RETFN(c_off_vmg_copied_from, offsetof(struct vma_merge_struct, copied_from))

#define BITPOSFN(name, type, field) \
unsigned long name(void) { \
	type s; unsigned char *p = (unsigned char *)&s; unsigned long i; int bit; \
	__builtin_memset(&s, 0, sizeof(s)); s.field = 1; \
	for (i = 0; i < sizeof(s); i++) for (bit = 0; bit < 8; bit++) \
		if (p[i] == (unsigned char)(1u << bit)) return i * 8 + (unsigned long)bit; \
	return 9999; \
}

BITPOSFN(c_bit_vmg_just_expand, struct vma_merge_struct, just_expand)
BITPOSFN(c_bit_vmg_give_up_on_oom, struct vma_merge_struct, give_up_on_oom)
BITPOSFN(c_bit_vmg_skip_vma_uprobe, struct vma_merge_struct, skip_vma_uprobe)
BITPOSFN(c_bit_vmg_adjust_middle_start, struct vma_merge_struct, __adjust_middle_start)
BITPOSFN(c_bit_vmg_adjust_next_start, struct vma_merge_struct, __adjust_next_start)
BITPOSFN(c_bit_vmg_remove_middle, struct vma_merge_struct, __remove_middle)
BITPOSFN(c_bit_vmg_remove_next, struct vma_merge_struct, __remove_next)

RETFN(c_size_vma_prepare, sizeof(struct vma_prepare))
RETFN(c_off_vp_vma, offsetof(struct vma_prepare, vma))
RETFN(c_off_vp_adj_next, offsetof(struct vma_prepare, adj_next))
RETFN(c_off_vp_file, offsetof(struct vma_prepare, file))
RETFN(c_off_vp_mapping, offsetof(struct vma_prepare, mapping))
RETFN(c_off_vp_anon_vma, offsetof(struct vma_prepare, anon_vma))
RETFN(c_off_vp_insert, offsetof(struct vma_prepare, insert))
RETFN(c_off_vp_remove, offsetof(struct vma_prepare, remove))
RETFN(c_off_vp_remove2, offsetof(struct vma_prepare, remove2))
BITPOSFN(c_bit_vp_skip_vma_uprobe, struct vma_prepare, skip_vma_uprobe)

RETFN(c_size_vma_munmap_struct, sizeof(struct vma_munmap_struct))
RETFN(c_off_vms_vmi, offsetof(struct vma_munmap_struct, vmi))
RETFN(c_off_vms_vma, offsetof(struct vma_munmap_struct, vma))
RETFN(c_off_vms_prev, offsetof(struct vma_munmap_struct, prev))
RETFN(c_off_vms_next, offsetof(struct vma_munmap_struct, next))
RETFN(c_off_vms_uf, offsetof(struct vma_munmap_struct, uf))
RETFN(c_off_vms_start, offsetof(struct vma_munmap_struct, start))
RETFN(c_off_vms_end, offsetof(struct vma_munmap_struct, end))
RETFN(c_off_vms_unmap_start, offsetof(struct vma_munmap_struct, unmap_start))
RETFN(c_off_vms_unmap_end, offsetof(struct vma_munmap_struct, unmap_end))
RETFN(c_off_vms_vma_count, offsetof(struct vma_munmap_struct, vma_count))
RETFN(c_off_vms_unlock, offsetof(struct vma_munmap_struct, unlock))
RETFN(c_off_vms_clear_ptes, offsetof(struct vma_munmap_struct, clear_ptes))
RETFN(c_off_vms_nr_pages, offsetof(struct vma_munmap_struct, nr_pages))
RETFN(c_off_vms_nr_accounted, offsetof(struct vma_munmap_struct, nr_accounted))

RETFN(c_size_unmap_desc, sizeof(struct unmap_desc))
RETFN(c_off_unmap_mas, offsetof(struct unmap_desc, mas))
RETFN(c_off_unmap_first, offsetof(struct unmap_desc, first))
RETFN(c_off_unmap_pg_start, offsetof(struct unmap_desc, pg_start))
RETFN(c_off_unmap_pg_end, offsetof(struct unmap_desc, pg_end))
RETFN(c_off_unmap_vma_start, offsetof(struct unmap_desc, vma_start))
RETFN(c_off_unmap_vma_end, offsetof(struct unmap_desc, vma_end))
RETFN(c_off_unmap_tree_end, offsetof(struct unmap_desc, tree_end))
RETFN(c_off_unmap_tree_reset, offsetof(struct unmap_desc, tree_reset))
RETFN(c_off_unmap_mm_wr_locked, offsetof(struct unmap_desc, mm_wr_locked))

RETFN(c_size_mmap_state_probe, sizeof(struct mmap_state_probe))
RETFN(c_align_mmap_state_probe, _Alignof(struct mmap_state_probe))
RETFN(c_off_map_mm, offsetof(struct mmap_state_probe, mm))
RETFN(c_off_map_vmi, offsetof(struct mmap_state_probe, vmi))
RETFN(c_off_map_addr, offsetof(struct mmap_state_probe, addr))
RETFN(c_off_map_end, offsetof(struct mmap_state_probe, end))
RETFN(c_off_map_pgoff, offsetof(struct mmap_state_probe, pgoff))
RETFN(c_off_map_anon_pgoff, offsetof(struct mmap_state_probe, anon_pgoff))
RETFN(c_off_map_pglen, offsetof(struct mmap_state_probe, pglen))
RETFN(c_off_map_flags, offsetof(struct mmap_state_probe, vma_flags))
RETFN(c_off_map_file, offsetof(struct mmap_state_probe, file))
RETFN(c_off_map_page_prot, offsetof(struct mmap_state_probe, page_prot))
RETFN(c_off_map_vm_ops, offsetof(struct mmap_state_probe, vm_ops))
RETFN(c_off_map_private, offsetof(struct mmap_state_probe, vm_private_data))
RETFN(c_off_map_charged, offsetof(struct mmap_state_probe, charged))
RETFN(c_off_map_prev, offsetof(struct mmap_state_probe, prev))
RETFN(c_off_map_next, offsetof(struct mmap_state_probe, next))
RETFN(c_off_map_vms, offsetof(struct mmap_state_probe, vms))
RETFN(c_off_map_mas_detach, offsetof(struct mmap_state_probe, mas_detach))
RETFN(c_off_map_mt_detach, offsetof(struct mmap_state_probe, mt_detach))
BITPOSFN(c_bit_map_check_ksm_early, struct mmap_state_probe, check_ksm_early)
BITPOSFN(c_bit_map_file_doesnt_need_get, struct mmap_state_probe, file_doesnt_need_get)

RETFN(c_size_unlink_batch, sizeof(struct unlink_vma_file_batch))
RETFN(c_off_unlink_vmas, offsetof(struct unlink_vma_file_batch, vmas))
RETFN(c_off_unlink_count, offsetof(struct unlink_vma_file_batch, count))
RETFN(c_size_mmu_gather, sizeof(struct mmu_gather))
RETFN(c_align_mmu_gather, _Alignof(struct mmu_gather))

RETFN(c_size_ma_state, sizeof(struct ma_state))
RETFN(c_align_ma_state, _Alignof(struct ma_state))
RETFN(c_off_mas_tree, offsetof(struct ma_state, tree))
RETFN(c_off_mas_index, offsetof(struct ma_state, index))
RETFN(c_off_mas_last, offsetof(struct ma_state, last))
RETFN(c_off_mas_depth, offsetof(struct ma_state, depth))
RETFN(c_off_mas_status, offsetof(struct ma_state, status))
RETFN(c_off_mas_node, offsetof(struct ma_state, node))
RETFN(c_off_mas_offset, offsetof(struct ma_state, offset))
RETFN(c_off_mas_min, offsetof(struct ma_state, min))
RETFN(c_off_mas_max, offsetof(struct ma_state, max))
RETFN(c_off_mas_alloc, offsetof(struct ma_state, alloc))
RETFN(c_size_ma_status, sizeof(((struct ma_state *)0)->status))
RETFN(c_size_ma_node, sizeof(((struct ma_state *)0)->node))
RETFN(c_size_ma_alloc, sizeof(((struct ma_state *)0)->alloc))
RETFN(c_val_ma_start, ma_start)
RETFN(c_val_ma_root, ma_root)
RETFN(c_val_ma_none, ma_none)
RETFN(c_val_ma_active, ma_active)
RETFN(c_val_ma_pause, ma_pause)
RETFN(c_val_ma_error, ma_error)

RETFN(c_size_maple_tree, sizeof(struct maple_tree))
RETFN(c_align_maple_tree, _Alignof(struct maple_tree))
RETFN(c_off_mt_lock, offsetof(struct maple_tree, ma_lock))
RETFN(c_off_mt_flags, offsetof(struct maple_tree, ma_flags))
RETFN(c_off_mt_root, offsetof(struct maple_tree, ma_root))
RETFN(c_val_mt_lock_mask, MT_FLAGS_LOCK_MASK)
RETFN(c_val_mt_lock_extern, MT_FLAGS_LOCK_EXTERN)
RETFN(c_val_mt_lock_irq, MT_FLAGS_LOCK_IRQ)
RETFN(c_size_vma_iterator, sizeof(struct vma_iterator))

RETFN(c_size_vm_area_desc, sizeof(struct vm_area_desc))
RETFN(c_off_desc_mm, offsetof(struct vm_area_desc, mm))
RETFN(c_off_desc_file, offsetof(struct vm_area_desc, file))
RETFN(c_off_desc_start, offsetof(struct vm_area_desc, start))
RETFN(c_off_desc_end, offsetof(struct vm_area_desc, end))
RETFN(c_off_desc_pgoff, offsetof(struct vm_area_desc, pgoff))
RETFN(c_off_desc_vm_file, offsetof(struct vm_area_desc, vm_file))
RETFN(c_off_desc_vma_flags, offsetof(struct vm_area_desc, vma_flags))
RETFN(c_off_desc_page_prot, offsetof(struct vm_area_desc, page_prot))
RETFN(c_off_desc_vm_ops, offsetof(struct vm_area_desc, vm_ops))
RETFN(c_off_desc_private_data, offsetof(struct vm_area_desc, private_data))
RETFN(c_off_desc_action, offsetof(struct vm_area_desc, action))
RETFN(c_size_mmap_action, sizeof(struct mmap_action))
RETFN(c_off_action_type, offsetof(struct mmap_action, type))
RETFN(c_off_action_error_override, offsetof(struct mmap_action, error_override))
BITPOSFN(c_bit_action_hide_rmap, struct mmap_action, hide_from_rmap_until_complete)

RETFN(c_size_anon_vma, sizeof(struct anon_vma))
RETFN(c_off_av_root, offsetof(struct anon_vma, root))
RETFN(c_off_av_rwsem, offsetof(struct anon_vma, rwsem))
RETFN(c_off_av_refcount, offsetof(struct anon_vma, refcount))
RETFN(c_off_av_num_children, offsetof(struct anon_vma, num_children))
RETFN(c_off_av_num_active_vmas, offsetof(struct anon_vma, num_active_vmas))
RETFN(c_off_av_parent, offsetof(struct anon_vma, parent))
RETFN(c_off_av_rb_root, offsetof(struct anon_vma, rb_root))
RETFN(c_size_anon_vma_chain, sizeof(struct anon_vma_chain))
RETFN(c_off_avc_vma, offsetof(struct anon_vma_chain, vma))
RETFN(c_off_avc_anon_vma, offsetof(struct anon_vma_chain, anon_vma))
RETFN(c_off_avc_same_vma, offsetof(struct anon_vma_chain, same_vma))
RETFN(c_off_avc_rb, offsetof(struct anon_vma_chain, rb))
RETFN(c_off_avc_rb_subtree_last, offsetof(struct anon_vma_chain, rb_subtree_last))

RETFN(c_size_vma_flags, sizeof(vma_flags_t))
RETFN(c_size_vm_flags, sizeof(vm_flags_t))
RETFN(c_size_pgprot, sizeof(pgprot_t))
RETFN(c_size_file_ref, sizeof(file_ref_t))
RETFN(c_off_file_f_ref, offsetof(struct file, f_ref))
RETFN(c_off_file_f_op, offsetof(struct file, f_op))
RETFN(c_off_file_f_mapping, offsetof(struct file, f_mapping))
RETFN(c_off_fop_mmap, offsetof(struct file_operations, mmap))
RETFN(c_off_fop_mmap_prepare, offsetof(struct file_operations, mmap_prepare))
RETFN(c_off_vmops_open, offsetof(struct vm_operations_struct, open))
RETFN(c_off_vmops_close, offsetof(struct vm_operations_struct, close))
RETFN(c_off_vmops_may_split, offsetof(struct vm_operations_struct, may_split))
RETFN(c_off_vmops_pagesize, offsetof(struct vm_operations_struct, pagesize))

RETFN(c_off_task_thread_info, offsetof(struct task_struct, thread_info))
RETFN(c_off_task_flags, offsetof(struct task_struct, flags))
RETFN(c_off_task_personality, offsetof(struct task_struct, personality))
RETFN(c_off_task_mm, offsetof(struct task_struct, mm))
RETFN(c_off_task_signal, offsetof(struct task_struct, signal))
RETFN(c_off_ti_flags, offsetof(struct thread_info, flags))
RETFN(c_off_signal_rlim, offsetof(struct signal_struct, rlim))
RETFN(c_size_rlimit_entry, sizeof(struct rlimit))
RETFN(c_off_rlimit_cur, offsetof(struct rlimit, rlim_cur))

RETFN(c_off_mm_mt, offsetof(struct mm_struct, mm_mt))
RETFN(c_off_mm_map_count, offsetof(struct mm_struct, map_count))
RETFN(c_off_mm_total_vm, offsetof(struct mm_struct, total_vm))
RETFN(c_off_mm_locked_vm, offsetof(struct mm_struct, locked_vm))
RETFN(c_off_mm_exec_vm, offsetof(struct mm_struct, exec_vm))
RETFN(c_off_mm_stack_vm, offsetof(struct mm_struct, stack_vm))
RETFN(c_off_mm_data_vm, offsetof(struct mm_struct, data_vm))
RETFN(c_off_mm_hiwater_vm, offsetof(struct mm_struct, hiwater_vm))
RETFN(c_off_mm_hiwater_rss, offsetof(struct mm_struct, hiwater_rss))
RETFN(c_off_mm_rss_stat, offsetof(struct mm_struct, rss_stat))
RETFN(c_size_percpu_counter, sizeof(struct percpu_counter))
RETFN(c_off_percpu_count, offsetof(struct percpu_counter, count))
RETFN(c_off_mm_mmap_lock, offsetof(struct mm_struct, mmap_lock))
RETFN(c_off_mm_mm_lock_seq, offsetof(struct mm_struct, mm_lock_seq))
RETFN(c_off_mm_write_protect_seq, offsetof(struct mm_struct, write_protect_seq))
RETFN(c_off_mm_flags, offsetof(struct mm_struct, flags))
RETFN(c_off_mm_def_flags, offsetof(struct mm_struct, def_vma_flags))
RETFN(c_off_mm_vma_writer_wait, offsetof(struct mm_struct, vma_writer_wait))
RETFN(c_off_rwsem_count, offsetof(struct rw_semaphore, count))
RETFN(c_size_rwsem, sizeof(struct rw_semaphore))
RETFN(c_size_mutex, sizeof(struct mutex))
RETFN(c_size_spinlock, sizeof(spinlock_t))
RETFN(c_size_seqcount, sizeof(seqcount_t))

RETFN(c_off_vma_start, offsetof(struct vm_area_struct, vm_start))
RETFN(c_off_vma_end, offsetof(struct vm_area_struct, vm_end))
RETFN(c_off_vma_anon_vma_chain, offsetof(struct vm_area_struct, anon_vma_chain))
RETFN(c_off_vma_anon_vma, offsetof(struct vm_area_struct, anon_vma))
RETFN(c_off_vma_vm_ops, offsetof(struct vm_area_struct, vm_ops))
RETFN(c_off_vma_vm_pgoff, offsetof(struct vm_area_struct, vm_pgoff))
RETFN(c_off_vma_vm_file, offsetof(struct vm_area_struct, vm_file))
RETFN(c_off_vma_vm_private_data, offsetof(struct vm_area_struct, vm_private_data))
RETFN(c_off_vma_vm_mm, offsetof(struct vm_area_struct, vm_mm))
RETFN(c_off_vma_page_prot, offsetof(struct vm_area_struct, vm_page_prot))
RETFN(c_off_vma_flags, offsetof(struct vm_area_struct, flags))
RETFN(c_off_vma_refcnt, offsetof(struct vm_area_struct, vm_refcnt))
RETFN(c_off_vma_lock_seq, offsetof(struct vm_area_struct, vm_lock_seq))
RETFN(c_off_vma_anon_pgoff_hi, offsetof(struct vm_area_struct, __vm_anon_pgoff_hi))
RETFN(c_off_vma_anon_pgoff_lo, offsetof(struct vm_area_struct, __vm_anon_pgoff_lo))

RETFN(c_off_mapping_host, offsetof(struct address_space, host))
RETFN(c_off_mapping_flags, offsetof(struct address_space, flags))
RETFN(c_off_mapping_i_mmap_rwsem, offsetof(struct address_space, i_mmap_rwsem))
RETFN(c_off_bdi_capabilities, offsetof(struct backing_dev_info, capabilities))
RETFN(c_off_inode_mapping, offsetof(struct inode, i_mapping))

RETFN(c_size_atomic64, sizeof(atomic64_t))
RETFN(c_size_refcount, sizeof(refcount_t))
RETFN(c_size_list_head, sizeof(struct list_head))
RETFN(c_size_rb_node, sizeof(struct rb_node))
RETFN(c_size_rb_root_cached, sizeof(struct rb_root_cached))

RETFN(c_const_vma_merge_start, VMA_MERGE_START)
RETFN(c_const_vma_merge_error_nomem, VMA_MERGE_ERROR_NOMEM)
RETFN(c_const_vma_merge_nomerge, VMA_MERGE_NOMERGE)
RETFN(c_const_vma_merge_success, VMA_MERGE_SUCCESS)
RETFN(c_const_tif_sigpending, TIF_SIGPENDING)
RETFN(c_const_tif_notify_signal, TIF_NOTIFY_SIGNAL)
RETFN(c_const_tif_addr32, TIF_ADDR32)
RETFN(c_const_pf_no_notify_signal, PF_NO_NOTIFY_SIGNAL)
RETFN(c_const_read_implies_exec, READ_IMPLIES_EXEC)
RETFN(c_const_addr_limit_3gb, ADDR_LIMIT_3GB)
RETFN(c_const_mm_flags_mdwe, MMF_HAS_MDWE)
RETFN(c_const_vm_flags_clear, VM_FLAGS_CLEAR)
RETFN(c_const_vma_sticky_flags, vma_flags_to_legacy(VMA_STICKY_FLAGS))
RETFN(c_const_vma_atomic_set_allowed, vma_flags_to_legacy(VMA_ATOMIC_SET_ALLOWED))
RETFN(c_const_vm_special, VM_SPECIAL)
RETFN(c_const_vm_locked_mask, VM_LOCKED_MASK)
RETFN(c_const_vma_startgap_flags, vma_flags_to_legacy(VMA_STARTGAP_FLAGS))
