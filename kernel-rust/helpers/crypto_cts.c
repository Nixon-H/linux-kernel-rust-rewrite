// SPDX-License-Identifier: GPL-2.0-only
/*
 * Composition-exact allocation shim for crypto/cts.c.
 *
 * kzalloc(sizeof(*inst) + sizeof(*spawn), GFP_KERNEL) — constant-size
 * 0x230-byte allocation through the kmem_buckets chain (precedent:
 * rust/helpers/crypto_ctr.c — same skcipher instance+spawn layout).
 */
#include <linux/slab.h>
#include <linux/types.h>
#include <linux/gfp.h>

struct cts_instance_spawn_layout {
	char blob[0x230];
};

__rust_helper void *rust_helper_kzalloc_cts_instance(void)
{
	return kzalloc(sizeof(struct cts_instance_spawn_layout), GFP_KERNEL);
}
