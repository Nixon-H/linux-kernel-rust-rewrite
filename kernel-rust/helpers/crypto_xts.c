// SPDX-License-Identifier: GPL-2.0-only
/*
 * Composition-exact allocation shim for crypto/xts.c.
 *
 * kzalloc(sizeof(*inst) + sizeof(*ctx), GFP_KERNEL) — constant-size
 * 0x260-byte allocation through the kmem_buckets chain (instance 0x200 +
 * dual-spawn ctx 0x60 — object-verified movl $0x260 in pristine xts_create).
 */
#include <linux/slab.h>
#include <linux/types.h>
#include <linux/gfp.h>

struct xts_instance_spawn_layout {
	char blob[0x260];
};

__rust_helper void *rust_helper_kzalloc_xts_instance(void)
{
	return kzalloc(sizeof(struct xts_instance_spawn_layout), GFP_KERNEL);
}
