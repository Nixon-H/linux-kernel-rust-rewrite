// SPDX-License-Identifier: GPL-2.0-only
/*
 * Composition-exact allocation shim for crypto/ecb.c.
 *
 * kzalloc(sizeof(*inst) + sizeof(*spawn), GFP_KERNEL) — constant-size
 * 0x218-byte allocation compiles through the kmem_buckets kmalloc chain
 * (compile-time kmalloc_index folding, kmalloc_caches[] selection,
 * __kmalloc_cache_noprof). Literal-expression compilation guarantees
 * identical folding (precedent: rust/helpers/async.c, crypto_api.c).
 * Size object-verified in pristine crypto_ecb_create: movl $0x218.
 */
#include <linux/slab.h>
#include <linux/types.h>
#include <linux/gfp.h>

struct ecb_instance_spawn_layout {
	char blob[0x218];
};

__rust_helper void *rust_helper_kzalloc_ecb_instance(void)
{
	return kzalloc(sizeof(struct ecb_instance_spawn_layout), GFP_KERNEL);
}
