// SPDX-License-Identifier: GPL-2.0
#include <linux/jhash.h>
#include <linux/netdevice.h>
#include <linux/audit.h>
#include <net/xfrm.h>

__rust_helper u32 rust_helper_jhash2(const u32 *k, u32 length, u32 initval)
{
	return jhash2(k, length, initval);
}

__rust_helper u32 rust_helper_jhash_2words(u32 a, u32 b, u32 initval)
{
	return jhash_2words(a, b, initval);
}

__rust_helper void rust_helper_netdev_put(struct net_device *dev,
					  netdevice_tracker *tracker)
{
	netdev_put(dev, tracker);
}

__rust_helper struct audit_context *rust_helper_audit_context(void)
{
	return audit_context();
}

__rust_helper kuid_t rust_helper_audit_get_loginuid(struct task_struct *tsk)
{
	return audit_get_loginuid(tsk);
}

__rust_helper unsigned int rust_helper_audit_get_sessionid(struct task_struct *tsk)
{
	return audit_get_sessionid(tsk);
}

#include <linux/spinlock.h>
#include <linux/hrtimer.h>
#include <linux/timer.h>
#include <linux/ktime.h>
#include <linux/list.h>
#include <linux/random.h>
#include <linux/percpu.h>
#include <linux/security.h>
#include <crypto/aead.h>
#include <net/net_namespace.h>
#include "../../../net/xfrm/xfrm_hash.h"

__rust_helper void rust_helper_spin_lock_init(spinlock_t *lock)
{
	spin_lock_init(lock);
}

__rust_helper void rust_helper_hrtimer_start(struct hrtimer *timer, ktime_t tim,
					     const enum hrtimer_mode mode)
{
	hrtimer_start(timer, tim, mode);
}

__rust_helper void rust_helper_timer_setup(struct timer_list *timer,
					   void (*fn)(struct timer_list *),
					   unsigned int flags)
{
	timer_setup(timer, fn, flags);
}

__rust_helper unsigned int rust_helper_crypto_aead_blocksize(struct crypto_aead *tfm)
{
	return crypto_aead_blocksize(tfm);
}

__rust_helper unsigned int rust_helper_crypto_aead_authsize(struct crypto_aead *tfm)
{
	return crypto_aead_authsize(tfm);
}

__rust_helper struct hlist_head *rust_helper_xfrm_hash_alloc(unsigned int sz)
{
	return xfrm_hash_alloc(sz);
}

__rust_helper void rust_helper_xfrm_hash_free(struct hlist_head *n, unsigned int sz)
{
	xfrm_hash_free(n, sz);
}

__rust_helper int rust_helper_security_xfrm_state_delete(struct xfrm_state *x)
{
	return security_xfrm_state_delete(x);
}

__rust_helper ktime_t rust_helper_ktime_set(const long secs, const unsigned long nsecs)
{
	return ktime_set(secs, nsecs);
}

__rust_helper void rust_helper_list_del_init(struct list_head *entry)
{
	list_del_init(entry);
}

__rust_helper int rust_helper_hlist_unhashed(struct hlist_node *h)
{
	return hlist_unhashed(h);
}

__rust_helper int rust_helper_net_eq(const struct net *net1, const struct net *net2)
{
	return net_eq(net1, net2);
}

__rust_helper void rust_helper_write_pnet(possible_net_t *pnet, struct net *net)
{
	write_pnet(pnet, net);
}

__rust_helper void *rust_helper_alloc_percpu(size_t size, size_t align)
{
	return __alloc_percpu(size, align);
}

__rust_helper u32 rust_helper_get_random_u32_inclusive(u32 floor, u32 ceiling)
{
	return get_random_u32_inclusive(floor, ceiling);
}




#include <linux/slab.h>
#include <linux/sockptr.h>
#include <net/sock.h>

__rust_helper struct kmem_cache *rust_helper_kmem_cache_create_args(
	const char *name, unsigned int size, unsigned int align, slab_flags_t flags)
{
	return __kmem_cache_create_args(name, size,
					&(struct kmem_cache_args) { .align = align },
					flags);
}

__rust_helper void *rust_helper_memdup_sockptr(sockptr_t osrc, int len)
{
	return memdup_sockptr(osrc, len);
}

__rust_helper void rust_helper_sk_dst_reset(struct sock *sk)
{
	sk_dst_reset(sk);
}

__rust_helper void rust_helper_xfrm_pol_put(struct xfrm_policy *policy)
{
	xfrm_pol_put(policy);
}

__rust_helper int rust_helper_in_compat_syscall(void)
{
	return in_compat_syscall();
}

__rust_helper int rust_helper_sockptr_is_null(sockptr_t optval)
{
	return sockptr_is_null(optval);
}

__rust_helper struct hlist_head *rust_helper_raw_cpu_ptr_hlist(struct hlist_head *p)
{
	return raw_cpu_ptr(p);
}

#include <net/ip.h>
#include <net/ipv6.h>

__rust_helper const struct iphdr *rust_helper_ip_hdr(const struct sk_buff *skb)
{
	return ip_hdr(skb);
}

__rust_helper const struct ipv6hdr *rust_helper_ipv6_hdr(const struct sk_buff *skb)
{
	return ipv6_hdr(skb);
}

__rust_helper void *rust_helper_kmem_cache_alloc(struct kmem_cache *s, gfp_t flags)
{
	return kmem_cache_alloc(s, flags);
}

__rust_helper void rust_helper_init_work(struct work_struct *work,
					 void (*fn)(struct work_struct *))
{
	INIT_WORK(work, fn);
}

__rust_helper u64 rust_helper_hrtimer_forward_now(struct hrtimer *timer, ktime_t interval)
{
	return hrtimer_forward_now(timer, interval);
}

__rust_helper void rust_helper_put_page(struct page *page)
{
	put_page(page);
}

__rust_helper int rust_helper_xfrm_aevent_is_on(struct net *net)
{
	return xfrm_aevent_is_on(net);
}

__rust_helper void rust_helper_seqcount_spinlock_init(seqcount_spinlock_t *s,
						     spinlock_t *lock)
{
	seqcount_spinlock_init(s, lock);
}

__rust_helper struct kmem_cache *rust_helper_xfrm_state_cache_create(void)
{
	return KMEM_CACHE(xfrm_state, SLAB_HWCACHE_ALIGN | SLAB_PANIC);
}

__rust_helper __be16 rust_helper_xfrm_flowi_dport(const struct flowi *fl,
						 const union flowi_uli *uli)
{
	return xfrm_flowi_dport(fl, uli);
}

__rust_helper __be16 rust_helper_xfrm_flowi_sport(const struct flowi *fl,
						 const union flowi_uli *uli)
{
	return xfrm_flowi_sport(fl, uli);
}
