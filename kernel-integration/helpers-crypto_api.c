// SPDX-License-Identifier: GPL-2.0-only
/*
 * Composition-exact allocation shim for crypto/api.c.
 *
 * kzalloc_obj(*larval) — constant-size kzalloc(sizeof(struct
 * crypto_larval), GFP_KERNEL) — compiles through the kmem_buckets
 * kmalloc chain (compile-time kmalloc_index folding, kmalloc_caches[]
 * bucket selection, __kmalloc_cache_noprof): a deep config-sensitive
 * inline chain. Compiling the literal C expression here guarantees
 * identical folding (precedent: rust/helpers/async.c). Size object-
 * verified in pristine larval_alloc: movl $0x1b8 cache-size argument.
 */
#include <linux/slab.h>
#include <linux/types.h>
#include <linux/gfp.h>

struct crypto_larval_layout {
	char blob[0x1b8];
};

__rust_helper void *rust_helper_kzalloc_crypto_larval(void)
{
	return kzalloc(sizeof(struct crypto_larval_layout), GFP_KERNEL);
}
