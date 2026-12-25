// SPDX-License-Identifier: GPL-2.0-only
/*
 * Composition-exact allocation shim for crypto/skcipher.c.
 * kzalloc(sizeof(*inst) + sizeof(*spawn), GFP_KERNEL) — constant-size
 * 0x230-byte allocation (object-verified movl $0x230 in pristine).
 */
#include <linux/slab.h>
#include <linux/types.h>
#include <linux/gfp.h>

struct skcipher_instance_spawn_layout {
	char blob[0x230];
};

__rust_helper void *rust_helper_kzalloc_skcipher_instance(void)
{
	return kzalloc(sizeof(struct skcipher_instance_spawn_layout), GFP_KERNEL);
}
