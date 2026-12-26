# batch 0255 closeout draft — regenerate at close time if more files land
TRIPLES="\
kernel-rust/mm/highmem.c.rs:mm/highmem_rust.rs:mm/highmem.c \
kernel-rust/mm/mlock.c.rs:mm/mlock_rust.rs:mm/mlock.c \
kernel-rust/kernel/nsproxy.c.rs:kernel/nsproxy_rust.rs:kernel/nsproxy.c \
kernel-rust/kernel/smpboot.c.rs:kernel/smpboot_rust.rs:kernel/smpboot.c \
kernel-rust/kernel/module/tree_lookup.c.rs:kernel/module/tree_lookup_rust.rs:kernel/module/tree_lookup.c \
kernel-rust/kernel/module/kallsyms.c.rs:kernel/module/kallsyms_rust.rs:kernel/module/kallsyms.c \
kernel-rust/lib/dim/dim_kunit.c.rs:lib/dim/dim_kunit_rust.rs:lib/dim/dim_kunit.c \
kernel-rust/mm/workingset.c.rs:mm/workingset_rust.rs:mm/workingset.c \
kernel-rust/kernel/nstree.c.rs:kernel/nstree_rust.rs:kernel/nstree.c \
kernel-rust/kernel/power/qos.c.rs:kernel/power/qos_rust.rs:kernel/power/qos.c \
kernel-rust/kernel/rcu/rcu_segcblist.c.rs:kernel/rcu/rcu_segcblist_rust.rs:kernel/rcu/rcu_segcblist.c \
kernel-rust/mm/page_vma_mapped.c.rs:mm/page_vma_mapped_rust.rs:mm/page_vma_mapped.c \
kernel-rust/init/version.c.rs:init/version_rust.rs:init/version.c \
kernel-rust/init/version-timestamp.c.rs:init/version-timestamp_rust.rs:init/version-timestamp.c \
kernel-rust/init/do_mounts_initrd.c.rs:init/do_mounts_initrd_rust.rs:init/do_mounts_initrd.c \
kernel-rust/init/init_task.c.rs:init/init_task_rust.rs:init/init_task.c \
kernel-rust/init/calibrate.c.rs:init/calibrate_rust.rs:init/calibrate.c \
kernel-rust/init/do_mounts.c.rs:init/do_mounts_rust.rs:init/do_mounts.c \
kernel-rust/init/initramfs.c.rs:init/initramfs_rust.rs:init/initramfs.c \
kernel-rust/mm/mmap_lock.c.rs:mm/mmap_lock_rust.rs:mm/mmap_lock.c \
kernel-rust/kernel/events/callchain.c.rs:kernel/events/callchain_rust.rs:kernel/events/callchain.c \
kernel-rust/kernel/locking/mutex.c.rs:kernel/locking/mutex_rust.rs:kernel/locking/mutex.c \
kernel-rust/kernel/locking/rwsem.c.rs:kernel/locking/rwsem_rust.rs:kernel/locking/rwsem.c"

DELETIONS="\
mm/highmem.c \
mm/mlock.c \
kernel/nsproxy.c \
kernel/smpboot.c \
kernel/module/tree_lookup.c \
kernel/module/kallsyms.c \
lib/dim/dim_kunit.c \
mm/workingset.c \
kernel/nstree.c \
kernel/power/qos.c \
kernel/rcu/rcu_segcblist.c \
mm/page_vma_mapped.c \
init/version.c \
init/version-timestamp.c \
init/do_mounts_initrd.c \
init/init_task.c \
init/calibrate.c \
init/do_mounts.c \
init/initramfs.c \
mm/mmap_lock.c \
kernel/events/callchain.c \
kernel/locking/mutex.c \
kernel/locking/rwsem.c"

# version-timestamp banner refresh — run AFTER final validation build, BEFORE manifest+commit
UTS=$(grep -o '#[0-9]* SMP PREEMPT[^(]*' /home/nixon/kernel-build-env/build/include/generated/utsversion.h | head -1 | sed 's/ *$//')
echo "refresh banner to: $UTS"
grep -n "SMP PREEMPT" /home/nixon/linux-kernel-rust-rewrite/kernel-rust/init/version-timestamp.c.rs | head -3
