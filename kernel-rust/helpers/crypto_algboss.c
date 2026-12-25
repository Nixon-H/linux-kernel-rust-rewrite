// SPDX-License-Identifier: GPL-2.0-only
/*
 * Composition-exact allocation shims for crypto/algboss.c.
 *
 * kzalloc_obj(*param) — constant-size allocations compiling through the
 * kmem_buckets kmalloc chain (compile-time kmalloc_index folding,
 * kmalloc_caches[] selection, __kmalloc_cache_noprof). Sizes object-
 * verified in pristine cryptomgr_notify: movl $0x1230 (param),
 * movl $0x104 (test_param).
 */
#include <linux/slab.h>
#include <linux/types.h>
#include <linux/gfp.h>

struct algboss_param_layout {
	char blob[0x1230];
};

struct algboss_test_param_layout {
	char blob[0x104];
};

__rust_helper void *rust_helper_kzalloc_algboss_param(void)
{
	return kzalloc(sizeof(struct algboss_param_layout), GFP_KERNEL);
}

__rust_helper void *rust_helper_kzalloc_algboss_test_param(void)
{
	return kzalloc(sizeof(struct algboss_test_param_layout), GFP_KERNEL);
}
