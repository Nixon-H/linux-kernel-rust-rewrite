# dec_and_lock concurrency-stress evidence

`lib/dec_and_lock.c` was already verified. This update strengthens only its embedded validation: four short-lived kernel threads decrement one atomic counter and exactly one caller must receive the zero transition with the lock held. A real lifetime defect in the first version of the test was found by QEMU: a thread could exit before `kthread_stop`, releasing kthread state. The final test takes the required caller-side task reference and uses `kthread_stop_put`.

The final warning-free build `#101` booted to `INITRAMFS_TESTS_COMPLETE`; `dec_and_lock_rust` passed 5/5 with no kernel WARNING, BUG, Oops, panic, or failing-KUnit report. Canonical/tested source sha256 `9b02e622e091a5ee7141d175650d200a34400bb7b860bcc57130ee4a2f1dd447`. Reconstruction through patches `0052` and `0053` is zero-difference. Nested KVM exposes only one boot CPU, so this is scheduler-interleaving coverage, not proof of multi-core parallel behavior.
