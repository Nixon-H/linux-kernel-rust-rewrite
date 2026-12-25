// SPDX-License-Identifier: GPL-2.0-only
/*
 * Composition-exact allocation shim for crypto/ctr.c.
 *
 * kzalloc(sizeof(*inst) + sizeof(*spawn), GFP_KERNEL) — constant-size
 * 0x230-byte allocation compiles through the kmem_buckets kmalloc chain
 * (precedent: rust/helpers/crypto_lskcipher.c). Sizes probe-verified:
 * sizeof(skcipher_instance)=0x200, sizeof(skcipher_spawn)=0x30.
 */
#include <linux/slab.h>
#include <linux/types.h>
#include <linux/gfp.h>

struct ctr_instance_spawn_layout {
	char blob[0x230];
};

__rust_helper void *rust_helper_kzalloc_ctr_rfc3686_instance(void)
{
	return kzalloc(sizeof(struct ctr_instance_spawn_layout), GFP_KERNEL);
}
