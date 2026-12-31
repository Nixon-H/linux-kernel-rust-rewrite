// SPDX-License-Identifier: GPL-2.0-only
/*
 * Host-only iov_iter differential harness.  This file is validation evidence
 * only: it is not part of the kernel build.  One implementation object
 * (oracle or Rust) is linked with this harness in a ring-3 executable.  The
 * harness models only the small external kernel surface needed by iov_iter,
 * drives deterministic iterator scenarios, and prints canonical logical
 * state/hashes so the two executables can be diffed byte-for-byte.
 */
#define _GNU_SOURCE
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>
#include <sys/syscall.h>
#include <unistd.h>

#ifndef ARCH_GET_GS
#define ARCH_GET_GS 0x1004
#endif

#define PAGE_SIZE_H 4096UL
#define PAGE_MASK_H (~(PAGE_SIZE_H - 1))
#define N_PAGES 80
#define PAGE_STRUCT_SIZE 64
#define REFCOUNT_OFF 52
#define FOLIOQ_SIZE 328
#define XA_CHUNK_SIZE 64
#define READ_DIR 0
#define WRITE_DIR 1
#define GFP_KERNEL_H 3264UL
#define FOLL_WRITE_H 1U

/* ---- exact ABI representations used by lib/iov_iter.o ------------------ */

struct iovec_h {
	void *iov_base;
	size_t iov_len;
};
struct kvec_h {
	void *iov_base;
	size_t iov_len;
};
struct bio_vec_h {
	void *bv_page;
	unsigned int bv_len;
	unsigned int bv_offset;
};

/*
 * iov_iter is represented by its fixed storage slots rather than by the C
 * union spellings: byte type fields at 0..2, iov_offset at 8, the segment
 * pointer at 16, count at 24, and the nr_segs/folioq_slot/xarray_start union
 * at 32.
 */
struct iov_iter_h {
	uint8_t iter_type;
	uint8_t nofault;
	uint8_t data_source;
	uint8_t pad0[5];
	size_t iov_offset;
	void *seg;
	size_t count;
	uint64_t aux;
};
struct iov_iter_state_h {
	size_t iov_offset;
	size_t count;
	unsigned long nr_segs;
};

struct xarray_h {
	unsigned int xa_lock;
	unsigned int xa_flags;
	void *xa_head;
};
struct xa_node_h {
	unsigned char shift;
	unsigned char offset;
	unsigned char count;
	unsigned char nr_values;
	struct xa_node_h *parent;
	struct xarray_h *array;
	void *private_or_rcu[2];
	void *slots[XA_CHUNK_SIZE];
	unsigned long tags[3][1];
};
struct xa_state_h {
	struct xarray_h *xa;
	unsigned long xa_index;
	unsigned char xa_shift;
	unsigned char xa_sibs;
	unsigned char xa_offset;
	unsigned char xa_pad;
	struct xa_node_h *xa_node;
	struct xa_node_h *xa_alloc;
	void *xa_update;
	void *xa_lru;
};

struct folio_queue_h {
	uint8_t nr;
	uint8_t i;
	uint8_t drained;
	uint8_t pad0[5];
	void *folios[31];
	uint8_t orders[31];
	uint8_t pad1;
	struct folio_queue_h *next;
	struct folio_queue_h *prev;
	unsigned long marks;
	unsigned long marks2;
	unsigned int rreq_id;
	unsigned int debug_id;
};

_Static_assert(sizeof(struct iovec_h) == 16, "iovec size");
_Static_assert(sizeof(struct kvec_h) == 16, "kvec size");
_Static_assert(sizeof(struct bio_vec_h) == 16, "bvec size");
_Static_assert(sizeof(struct iov_iter_h) == 40, "iov_iter size");
_Static_assert(offsetof(struct iov_iter_h, iov_offset) == 8, "iov_offset off");
_Static_assert(offsetof(struct iov_iter_h, seg) == 16, "segment off");
_Static_assert(offsetof(struct iov_iter_h, count) == 24, "count off");
_Static_assert(offsetof(struct iov_iter_h, aux) == 32, "aux off");
_Static_assert(sizeof(struct iov_iter_state_h) == 24, "iter state size");
_Static_assert(sizeof(struct xarray_h) == 16, "xarray size");
_Static_assert(offsetof(struct xa_node_h, slots) == 40, "xa slots off");
_Static_assert(sizeof(struct xa_state_h) == 56, "xa_state size");
_Static_assert(sizeof(struct folio_queue_h) == FOLIOQ_SIZE, "folioq size");
_Static_assert(offsetof(struct folio_queue_h, orders) == 256, "folioq orders off");
_Static_assert(offsetof(struct folio_queue_h, next) == 288, "folioq next off");

/* ---- implementation interface: one object linked per executable -------- */

extern void iov_iter_init(struct iov_iter_h *, unsigned int, const struct iovec_h *, unsigned long, size_t);
extern void iov_iter_kvec(struct iov_iter_h *, unsigned int, const struct kvec_h *, unsigned long, size_t);
extern void iov_iter_bvec(struct iov_iter_h *, unsigned int, const struct bio_vec_h *, unsigned long, size_t);
extern void iov_iter_folio_queue(struct iov_iter_h *, unsigned int, const struct folio_queue_h *, unsigned int, unsigned int, size_t);
extern void iov_iter_xarray(struct iov_iter_h *, unsigned int, struct xarray_h *, int64_t, size_t);
extern void iov_iter_discard(struct iov_iter_h *, unsigned int, size_t);
extern size_t _copy_to_iter(const void *, size_t, struct iov_iter_h *);
extern size_t _copy_mc_to_iter(const void *, size_t, struct iov_iter_h *);
extern size_t _copy_from_iter(void *, size_t, struct iov_iter_h *);
extern size_t _copy_from_iter_nocache(void *, size_t, struct iov_iter_h *);
extern size_t _copy_from_iter_flushcache(void *, size_t, struct iov_iter_h *);
extern size_t iov_iter_zero(size_t, struct iov_iter_h *);
extern size_t copy_page_to_iter(void *, size_t, size_t, struct iov_iter_h *);
extern size_t copy_page_to_iter_nofault(void *, unsigned int, size_t, struct iov_iter_h *);
extern size_t copy_page_from_iter(void *, size_t, size_t, struct iov_iter_h *);
extern size_t copy_folio_from_iter_atomic(void *, size_t, size_t, struct iov_iter_h *);
extern void iov_iter_advance(struct iov_iter_h *, size_t);
extern void iov_iter_revert(struct iov_iter_h *, size_t);
extern size_t iov_iter_single_seg_count(const struct iov_iter_h *);
extern unsigned long iov_iter_alignment(const struct iov_iter_h *);
extern unsigned long iov_iter_gap_alignment(const struct iov_iter_h *);
extern int iov_iter_npages(const struct iov_iter_h *, int);
extern const void *dup_iter(struct iov_iter_h *, struct iov_iter_h *, unsigned long);
extern void iov_iter_restore(struct iov_iter_h *, struct iov_iter_state_h *);
extern ssize_t import_iovec(int, const struct iovec_h *, unsigned long, unsigned int, struct iovec_h **, struct iov_iter_h *);
extern int import_ubuf(int, void *, size_t, struct iov_iter_h *);
extern ssize_t iov_iter_get_pages2(struct iov_iter_h *, void **, size_t, unsigned int, size_t *);
extern ssize_t iov_iter_get_pages_alloc2(struct iov_iter_h *, void ***, size_t, size_t *);
extern ssize_t iov_iter_extract_pages(struct iov_iter_h *, void ***, size_t, unsigned int, unsigned int, size_t *);
extern ssize_t iov_iter_extract_bvecs(struct iov_iter_h *, struct bio_vec_h *, size_t, unsigned short *, unsigned short, unsigned int, unsigned int);
extern size_t fault_in_iov_iter_readable(const struct iov_iter_h *, size_t);
extern size_t fault_in_iov_iter_writeable(const struct iov_iter_h *, size_t);

/* ---- external kernel surface model -------------------------------------- */

static unsigned long ctr_fault_readable;
static unsigned long ctr_fault_writeable;
static unsigned long ctr_mc_kernel;
static unsigned long ctr_mc_user;
static unsigned long ctr_nofault;
static unsigned long ctr_nontemporal;
static unsigned long ctr_user_flushcache;
static unsigned long ctr_memcpy_flushcache;
static unsigned long ctr_gup;
static unsigned long ctr_pup;
static unsigned long ctr_unpin;
static unsigned long ctr_kmalloc;
static unsigned long ctr_kmalloc_bytes;
static unsigned long ctr_kvmalloc;
static unsigned long ctr_kvmalloc_bytes;
static unsigned long ctr_kmemdup;
static unsigned long ctr_kmemdup_bytes;
static unsigned long ctr_kfree;
static unsigned long ctr_kvfree;
static unsigned long ctr_vmalloc_to_page;

size_t fault_in_readable(const void *uaddr, size_t size)
{
	(void)uaddr;
	(void)size;
	ctr_fault_readable++;
	return 0;
}

size_t fault_in_safe_writeable(const void *uaddr, size_t size)
{
	(void)uaddr;
	(void)size;
	ctr_fault_writeable++;
	return 0;
}

unsigned long copy_mc_to_kernel(void *to, const void *from, unsigned int len)
{
	ctr_mc_kernel++;
	memcpy(to, from, len);
	return 0;
}

unsigned long copy_mc_to_user(void *to, const void *from, unsigned int len)
{
	ctr_mc_user++;
	memcpy(to, from, len);
	return 0;
}

long copy_to_user_nofault(void *dst, const void *src, size_t size)
{
	ctr_nofault++;
	memcpy(dst, src, size);
	return 0;
}

size_t copy_to_nontemporal(void *dst, const void *src, size_t size)
{
	ctr_nontemporal++;
	memcpy(dst, src, size);
	return 0;
}

size_t copy_user_flushcache(void *dst, const void *src, size_t size)
{
	ctr_user_flushcache++;
	memcpy(dst, src, size);
	return 0;
}

void __memcpy_flushcache(void *dst, const void *src, size_t size)
{
	ctr_memcpy_flushcache++;
	memcpy(dst, src, size);
}

/* Referenced only from unpatched alternative records in this harness. */
unsigned long rep_movs_alternative(void *to, const void *from, unsigned int len)
{
	memcpy(to, from, len);
	return 0;
}
unsigned long rep_stos_alternative(void *addr, unsigned long len)
{
	memset(addr, 0, len);
	return 0;
}

void preempt_schedule_thunk(void)
{
}

/* Raw page storage and backing memory.  page i logically maps to direct_map
 * page i.  kvec_area is treated as vmalloc memory and logically maps to
 * pages 70..77 for extraction/page-identification purposes.
 */
static unsigned char page_mem[N_PAGES * PAGE_STRUCT_SIZE] __attribute__((aligned(64)));
static unsigned char direct_map[N_PAGES * PAGE_SIZE_H] __attribute__((aligned(4096)));
static unsigned char kvec_area[8 * PAGE_SIZE_H] __attribute__((aligned(4096)));
unsigned long vmemmap_base;
unsigned long page_offset_base;
unsigned long phys_base;

/* x86 kernel objects use %gs with a zero userspace GS base.  Keep the two
 * cells as ordinary low-memory storage.  Bit 63 in the count means the RCU
 * decrement never reaches zero, so preempt_schedule_thunk is never needed.
 */
unsigned long __preempt_count = 1UL << 63;
unsigned long const_current_task;
static unsigned char fake_task[2048] __attribute__((aligned(64)));

static void *page_ptr(unsigned int idx)
{
	return page_mem + (size_t)idx * PAGE_STRUCT_SIZE;
}
static unsigned char *page_data(unsigned int idx)
{
	return direct_map + (size_t)idx * PAGE_SIZE_H;
}
static long page_index(const void *page)
{
	ptrdiff_t d = (const unsigned char *)page - page_mem;
	if (d < 0 || d % PAGE_STRUCT_SIZE || d >= N_PAGES * PAGE_STRUCT_SIZE)
		return -1;
	return d / PAGE_STRUCT_SIZE;
}
static int *page_refcount(void *page)
{
	return (int *)((unsigned char *)page + REFCOUNT_OFF);
}
static void reset_pages(void)
{
	memset(page_mem, 0, sizeof(page_mem));
	for (unsigned int i = 0; i < N_PAGES; i++)
		*page_refcount(page_ptr(i)) = 1;
}

static void make_order1_folio(unsigned int idx)
{
	unsigned char *head = page_mem + (size_t)idx * PAGE_STRUCT_SIZE;
	*(unsigned long *)(head) = 1UL << 6;
	*(unsigned long *)(head + 8) = 0;
	/* The second page's first qword is folio->_flags_1; its low byte is
	 * the large-folio order.  The tail compound_info word points back to the
	 * head with the low-bit marker, as in the real compound-page layout.
	 */
	*(unsigned long *)(head + PAGE_STRUCT_SIZE) = 1;
	*(unsigned long *)(head + PAGE_STRUCT_SIZE + 8) =
		(unsigned long)(uintptr_t)head | 1UL;
	*page_refcount(head) = 1;
	*page_refcount(head + PAGE_STRUCT_SIZE) = 1;
}

int get_user_pages_fast(unsigned long start, int nr_pages, unsigned int flags, void **pages)
{
	(void)flags;
	ctr_gup++;
	if (start < (unsigned long)(uintptr_t)direct_map ||
	    start >= (unsigned long)(uintptr_t)(direct_map + sizeof(direct_map)))
		return 0;
	unsigned long first = (start - (unsigned long)(uintptr_t)direct_map) / PAGE_SIZE_H;
	for (int i = 0; i < nr_pages; i++) {
		if (first + (unsigned int)i >= N_PAGES)
			return i;
		pages[i] = page_ptr(first + (unsigned int)i);
		(*page_refcount(pages[i]))++;
	}
	return nr_pages;
}

int pin_user_pages_fast(unsigned long start, int nr_pages, unsigned int flags, void **pages)
{
	ctr_pup++;
	return get_user_pages_fast(start, nr_pages, flags, pages);
}

void unpin_user_page(void *page)
{
	ctr_unpin++;
	(*page_refcount(page))--;
}

int is_vmalloc_or_module_addr(const void *addr)
{
	return addr >= (void *)kvec_area && addr < (void *)(kvec_area + sizeof(kvec_area));
}

void *vmalloc_to_page(const void *addr)
{
	ctr_vmalloc_to_page++;
	if (!is_vmalloc_or_module_addr(addr))
		return NULL;
	unsigned long n = ((const unsigned char *)addr - kvec_area) / PAGE_SIZE_H;
	return page_ptr(70 + n);
}

void kfree(const void *p)
{
	if (p)
		ctr_kfree++;
	free((void *)p);
}
void kvfree(const void *p)
{
	if (p)
		ctr_kvfree++;
	free((void *)p);
}
void *__kmalloc_noprof(size_t size, unsigned long flags)
{
	(void)flags;
	ctr_kmalloc++;
	ctr_kmalloc_bytes += size;
	return malloc(size ? size : 1);
}
void *__kvmalloc_node_noprof(size_t size, unsigned long align, unsigned long flags, int node)
{
	(void)align;
	(void)flags;
	(void)node;
	ctr_kvmalloc++;
	ctr_kvmalloc_bytes += size;
	return malloc(size ? size : 1);
}
void *kmemdup_array(const void *src, size_t count, size_t element_size, unsigned long gfp)
{
	(void)gfp;
	size_t bytes = count * element_size;
	void *p = malloc(bytes ? bytes : 1);
	ctr_kmemdup++;
	ctr_kmemdup_bytes += bytes;
	if (p)
		memcpy(p, src, bytes);
	return p;
}

/* ---- tiny deterministic xarray model ------------------------------------ */

static void *xas_scan(struct xa_state_h *xas, unsigned long first, unsigned long max)
{
	struct xa_node_h *node = (struct xa_node_h *)xas->xa->xa_head;
	if (!node || (uintptr_t)node & 1)
		return NULL;
	if (first > max)
		return NULL;
	for (unsigned long n = first; n <= max && n < XA_CHUNK_SIZE; n++) {
		void *e = node->slots[n];
		if (e) {
			xas->xa_node = node;
			xas->xa_offset = n & 63;
			xas->xa_shift = 0;
			xas->xa_index = n;
			return e;
		}
		if (n == XA_CHUNK_SIZE - 1)
			break;
	}
	return NULL;
}

void *xas_load(struct xa_state_h *xas)
{
	return xas_scan(xas, xas->xa_index, xas->xa_index);
}
void *xas_find(struct xa_state_h *xas, unsigned long max)
{
	return xas_scan(xas, xas->xa_index, max);
}
void *__xas_next(struct xa_state_h *xas)
{
	return xas_scan(xas, xas->xa_index + 1, XA_CHUNK_SIZE - 1);
}

/* ---- canonical output helpers ------------------------------------------- */

static uint64_t fnv1a(const void *data, size_t len)
{
	const unsigned char *p = data;
	uint64_t h = 1469598103934665603ULL;
	for (size_t i = 0; i < len; i++) {
		h ^= p[i];
		h *= 1099511628211ULL;
	}
	return h;
}
static void fill_pattern(unsigned char *p, size_t len, unsigned int seed)
{
	for (size_t i = 0; i < len; i++)
		p[i] = (unsigned char)(i + (i >> 8) + seed * 37U);
}
static long canonical_addr(const void *p)
{
	uintptr_t x = (uintptr_t)p;
	uintptr_t d = (uintptr_t)direct_map;
	uintptr_t k = (uintptr_t)kvec_area;
	if (x >= d && x < d + sizeof(direct_map))
		return (long)(x - d);
	if (x >= k && x < k + sizeof(kvec_area))
		return (long)(0x1000000 + x - k);
	return -1;
}
static void print_iovec_like(const char *tag, const void *mem, unsigned int n)
{
	const struct iovec_h *v = mem;
	printf("%s n=%u", tag, n);
	for (unsigned int i = 0; i < n; i++)
		printf(" [%lx,%zx]", (unsigned long)canonical_addr(v[i].iov_base), v[i].iov_len);
	printf("\n");
}

static void print_iter(const char *tag, const struct iov_iter_h *it)
{
	printf("%s type=%u nf=%u ds=%u off=%zx count=%zx aux=%llx\n",
	       tag, it->iter_type, it->nofault, it->data_source,
	       it->iov_offset, it->count, (unsigned long long)it->aux);
}
static void print_hash(const char *tag, const void *p, size_t len)
{
	printf("%s len=%zx hash=%016llx\n", tag, len,
	       (unsigned long long)fnv1a(p, len));
}
static void print_counters(const char *tag)
{
	printf("%s fr=%lx fw=%lx mck=%lx mcu=%lx nofault=%lx nt=%lx ufc=%lx mfc=%lx gup=%lx pup=%lx unpin=%lx km=%lx/%lx kvm=%lx/%lx kd=%lx/%lx kfree=%lx kvfree=%lx vmap=%lx\n",
	       tag, ctr_fault_readable, ctr_fault_writeable, ctr_mc_kernel,
	       ctr_mc_user, ctr_nofault, ctr_nontemporal, ctr_user_flushcache,
	       ctr_memcpy_flushcache, ctr_gup, ctr_pup, ctr_unpin,
	       ctr_kmalloc, ctr_kmalloc_bytes, ctr_kvmalloc, ctr_kvmalloc_bytes,
	       ctr_kmemdup, ctr_kmemdup_bytes, ctr_kfree, ctr_kvfree,
	       ctr_vmalloc_to_page);
}

/* ---- fixture construction ------------------------------------------------ */

static void setup_folioq(struct folio_queue_h *fq1, struct folio_queue_h *fq2)
{
	memset(fq1, 0, sizeof(*fq1));
	memset(fq2, 0, sizeof(*fq2));
	/* folioq iteration uses the fixed 31-slot capacity, not the occupancy
	 * count, when deciding when a following queue segment is reachable.  A
	 * chain-crossing fixture therefore has to populate the whole first
	 * segment exactly as the kernel users do.
	 */
	fq1->nr = 31;
	for (unsigned int i = 0; i < 31; i++)
		fq1->folios[i] = page_ptr(32 + i);
	fq1->next = fq2;
	fq2->nr = 2;
	fq2->folios[0] = page_ptr(63);
	fq2->folios[1] = page_ptr(64);
	fq2->prev = fq1;
}

static struct xa_node_h xa_node;
static struct xarray_h xa;
static void setup_xarray(void)
{
	memset(&xa, 0, sizeof(xa));
	memset(&xa_node, 0, sizeof(xa_node));
	xa_node.shift = 0;
	xa_node.count = 4;
	xa_node.array = &xa;
	xa_node.slots[0] = page_ptr(24);
	xa_node.slots[1] = page_ptr(25);
	xa_node.slots[3] = page_ptr(27);
	xa_node.slots[5] = page_ptr(29);
	xa.xa_head = &xa_node;
}

/* ---- deterministic test battery ----------------------------------------- */

static void test_constructors_and_queries(void)
{
	struct iovec_h iov[4];
	struct kvec_h kv[4];
	struct bio_vec_h bv[4];
	struct iov_iter_h it;
	struct folio_queue_h fq1, fq2;
	setup_xarray();
	setup_folioq(&fq1, &fq2);

	iov[0] = (struct iovec_h){ direct_map + 3, 17 };
	iov[1] = (struct iovec_h){ direct_map + 4096 + 7, 0 };
	iov[2] = (struct iovec_h){ direct_map + 8192 + 31, 991 };
	iov[3] = (struct iovec_h){ direct_map + 12288 + 1, 33 };
	iov_iter_init(&it, READ_DIR, iov, 4, 1041);
	print_iter("ctor_iovec", &it);
	printf("query_iovec align=%lx gap=%lx single=%zx np=%x\n",
	       (iov_iter_alignment(&it) & 0xfff), (iov_iter_gap_alignment(&it) & 0xfff),
	       iov_iter_single_seg_count(&it), iov_iter_npages(&it, 9));

	kv[0] = (struct kvec_h){ kvec_area + 5, 27 };
	kv[1] = (struct kvec_h){ kvec_area + 4096 + 13, 513 };
	kv[2] = (struct kvec_h){ kvec_area + 8192, 0 };
	kv[3] = (struct kvec_h){ kvec_area + 8192 + 3, 129 };
	iov_iter_kvec(&it, WRITE_DIR, kv, 4, 669);
	print_iter("ctor_kvec", &it);
	printf("query_kvec align=%lx gap=%lx single=%zx np=%x\n",
	       (iov_iter_alignment(&it) & 0xfff), (iov_iter_gap_alignment(&it) & 0xfff),
	       iov_iter_single_seg_count(&it), iov_iter_npages(&it, 9));

	bv[0] = (struct bio_vec_h){ page_ptr(1), 37, 11 };
	bv[1] = (struct bio_vec_h){ page_ptr(2), 4096, 0 };
	bv[2] = (struct bio_vec_h){ page_ptr(3), 91, 4095 };
	bv[3] = (struct bio_vec_h){ page_ptr(4), 0, 0 };
	iov_iter_bvec(&it, READ_DIR, bv, 4, 4224);
	print_iter("ctor_bvec", &it);
	printf("query_bvec align=%lx gap=%lx single=%zx np=%x\n",
	       (iov_iter_alignment(&it) & 0xfff), (iov_iter_gap_alignment(&it) & 0xfff),
	       iov_iter_single_seg_count(&it), iov_iter_npages(&it, 9));

	iov_iter_folio_queue(&it, WRITE_DIR, &fq1, 1, 23, 5000);
	print_iter("ctor_folioq", &it);
	printf("query_folioq align=%lx gap=%lx single=%zx np=%x\n",
	       (iov_iter_alignment(&it) & 0xfff), (iov_iter_gap_alignment(&it) & 0xfff),
	       iov_iter_single_seg_count(&it), iov_iter_npages(&it, 9));

	iov_iter_xarray(&it, READ_DIR, &xa, 0x1023, 7000);
	print_iter("ctor_xarray", &it);
	printf("query_xarray align=%lx gap=%lx single=%zx np=%x\n",
	       (iov_iter_alignment(&it) & 0xfff), (iov_iter_gap_alignment(&it) & 0xfff),
	       iov_iter_single_seg_count(&it), iov_iter_npages(&it, 9));

	iov_iter_discard(&it, READ_DIR, 3333);
	print_iter("ctor_discard", &it);
	printf("query_discard align=%lx gap=%lx single=%zx np=%x\n",
	       (iov_iter_alignment(&it) & 0xfff), (iov_iter_gap_alignment(&it) & 0xfff),
	       iov_iter_single_seg_count(&it), iov_iter_npages(&it, 9));
}

static void test_copy_kvec(void)
{
	struct kvec_h kv[4];
	struct iov_iter_h it;
	static unsigned char scratch[16384];
	static unsigned char out[16384];
	size_t total = 17 + 991 + 1500;
	kv[0] = (struct kvec_h){ kvec_area + 3, 17 };
	kv[1] = (struct kvec_h){ kvec_area + 4096 + 29, 991 };
	kv[2] = (struct kvec_h){ kvec_area + 8192, 0 };
	kv[3] = (struct kvec_h){ kvec_area + 8192 + 7, 1500 };

	memset(kvec_area, 0, 10240);
	fill_pattern(scratch, sizeof(scratch), 1);
	iov_iter_kvec(&it, READ_DIR, kv, 4, total);
	printf("copy_to_kvec ret=%zx\n", _copy_to_iter(scratch, total, &it));
	print_iter("copy_to_kvec_iter", &it);
	print_hash("copy_to_kvec_dst", kvec_area, 10240);

	iov_iter_kvec(&it, WRITE_DIR, kv, 4, total);
	memset(out, 0, sizeof(out));
	printf("copy_from_kvec ret=%zx\n", _copy_from_iter(out, total, &it));
	print_iter("copy_from_kvec_iter", &it);
	print_hash("copy_from_kvec_out", out, 2048);

	iov_iter_kvec(&it, WRITE_DIR, kv, 4, total);
	memset(out, 0, sizeof(out));
	printf("copy_from_kvec_nt ret=%zx\n", _copy_from_iter_nocache(out, total, &it));
	print_hash("copy_from_kvec_nt_out", out, 2048);

	iov_iter_kvec(&it, WRITE_DIR, kv, 4, total);
	memset(out, 0, sizeof(out));
	printf("copy_from_kvec_fc ret=%zx\n", _copy_from_iter_flushcache(out, total, &it));
	print_hash("copy_from_kvec_fc_out", out, 2048);

	memset(kvec_area, 0, 10240);
	iov_iter_kvec(&it, READ_DIR, kv, 4, total);
	printf("copy_mc_kvec ret=%zx\n", _copy_mc_to_iter(scratch, total, &it));
	print_hash("copy_mc_kvec_dst", kvec_area, 10240);

	memset(kvec_area, 0xa5, 10240);
	iov_iter_kvec(&it, READ_DIR, kv, 4, total);
	printf("zero_kvec ret=%zx\n", iov_iter_zero(733, &it));
	print_iter("zero_kvec_iter", &it);
	print_hash("zero_kvec_dst", kvec_area, 10240);
	print_counters("copy_kvec_counters");
}

static void test_copy_bvec_xarray_folioq(void)
{
	struct bio_vec_h bv[4];
	struct iov_iter_h it;
	struct folio_queue_h fq1, fq2;
	static unsigned char scratch[140000];
	static unsigned char out[140000];
	setup_xarray();
	setup_folioq(&fq1, &fq2);
	fill_pattern(scratch, sizeof(scratch), 2);

	bv[0] = (struct bio_vec_h){ page_ptr(1), 900, 100 };
	bv[1] = (struct bio_vec_h){ page_ptr(2), 4096, 0 };
	bv[2] = (struct bio_vec_h){ page_ptr(3), 700, 2000 };
	memset(direct_map, 0, 6 * PAGE_SIZE_H);
	size_t btotal = 900 + 4096 + 700;
	iov_iter_bvec(&it, READ_DIR, bv, 3, btotal);
	printf("copy_to_bvec ret=%zx\n", _copy_to_iter(scratch, btotal, &it));
	print_iter("copy_to_bvec_iter", &it);
	print_hash("copy_to_bvec_pages", direct_map, 6 * PAGE_SIZE_H);
	iov_iter_bvec(&it, WRITE_DIR, bv, 3, btotal);
	memset(out, 0, sizeof(out));
	printf("copy_from_bvec ret=%zx\n", _copy_from_iter(out, btotal, &it));
	print_hash("copy_from_bvec_out", out, 4096);

	memset(page_data(32), 0, 33 * PAGE_SIZE_H);
	size_t fqtotal = 31 * PAGE_SIZE_H + 900;
	iov_iter_folio_queue(&it, READ_DIR, &fq1, 0, 0, fqtotal);
	printf("copy_to_folioq ret=%zx\n", _copy_to_iter(scratch, fqtotal, &it));
	print_iter("copy_to_folioq_iter", &it);
	print_hash("copy_to_folioq_pages", page_data(32), 33 * PAGE_SIZE_H);
	iov_iter_folio_queue(&it, WRITE_DIR, &fq1, 0, 0, fqtotal);
	memset(out, 0, sizeof(out));
	printf("copy_from_folioq ret=%zx\n", _copy_from_iter(out, fqtotal, &it));
	print_hash("copy_from_folioq_out", out, 8192);

	memset(page_data(24), 0, 8 * PAGE_SIZE_H);
	size_t xtotal = 5000;
	iov_iter_xarray(&it, READ_DIR, &xa, 0, xtotal);
	printf("copy_to_xarray ret=%zx\n", _copy_to_iter(scratch, xtotal, &it));
	print_iter("copy_to_xarray_iter", &it);
	print_hash("copy_to_xarray_pages", page_data(24), 8 * PAGE_SIZE_H);
	iov_iter_xarray(&it, WRITE_DIR, &xa, 0, xtotal);
	memset(out, 0, sizeof(out));
	printf("copy_from_xarray ret=%zx\n", _copy_from_iter(out, xtotal, &it));
	print_hash("copy_from_xarray_out", out, 4096);
	print_counters("copy_kernel_counters");
}

static void test_user_and_import(void)
{
	struct iov_iter_h it;
	struct iovec_h iov[3];
	struct iovec_h fast[4];
	struct iovec_h *iovp;
	static unsigned char scratch[12288];
	static unsigned char out[12288];
	unsigned char *ubuf = page_data(16) + 123;
	fill_pattern(page_data(16), 5 * PAGE_SIZE_H, 3);
	fill_pattern(scratch, sizeof(scratch), 4);

	int rc = import_ubuf(WRITE_DIR, ubuf, 6000, &it);
	printf("import_ubuf rc=%d\n", rc);
	print_iter("import_ubuf_iter", &it);
	memset(out, 0, sizeof(out));
	printf("copy_from_ubuf ret=%zx\n", _copy_from_iter(out, 6000, &it));
	print_iter("copy_from_ubuf_iter", &it);
	print_hash("copy_from_ubuf_out", out, 6000);

	rc = import_ubuf(READ_DIR, ubuf, 5000, &it);
	memset(ubuf, 0, 5000);
	printf("copy_to_ubuf ret=%zx rc=%d\n", _copy_to_iter(scratch, 5000, &it), rc);
	print_hash("copy_to_ubuf_dst", ubuf, 5000);

	import_ubuf(WRITE_DIR, ubuf, 1800, &it);
	memset(out, 0, sizeof(out));
	printf("copy_from_ubuf_nt ret=%zx\n", _copy_from_iter_nocache(out, 1800, &it));
	print_hash("copy_from_ubuf_nt_out", out, 1800);
	import_ubuf(WRITE_DIR, ubuf, 1800, &it);
	memset(out, 0, sizeof(out));
	printf("copy_from_ubuf_fc ret=%zx\n", _copy_from_iter_flushcache(out, 1800, &it));
	print_hash("copy_from_ubuf_fc_out", out, 1800);
	import_ubuf(READ_DIR, ubuf, 1800, &it);
	memset(ubuf, 0, 1800);
	printf("copy_mc_ubuf ret=%zx\n", _copy_mc_to_iter(scratch, 1800, &it));
	print_hash("copy_mc_ubuf_dst", ubuf, 1800);
	import_ubuf(READ_DIR, ubuf, 1800, &it);
	memset(ubuf, 0xa5, 1800);
	printf("zero_ubuf ret=%zx\n", iov_iter_zero(700, &it));
	print_iter("zero_ubuf_iter", &it);
	print_hash("zero_ubuf_dst", ubuf, 1800);

	iov[0] = (struct iovec_h){ ubuf, 700 };
	iov[1] = (struct iovec_h){ ubuf + 4096, 1200 };
	iov[2] = (struct iovec_h){ ubuf + 7000, 0 };
	iov_iter_init(&it, WRITE_DIR, iov, 3, 1900);
	printf("fault_readable_pre=%zx\n", fault_in_iov_iter_readable(&it, 1000));
	printf("fault_writeable_pre=%zx\n", fault_in_iov_iter_writeable(&it, 1000));
	memset(out, 0, sizeof(out));
	printf("copy_from_iovec ret=%zx\n", _copy_from_iter(out, 1900, &it));
	print_hash("copy_from_iovec_out", out, 2048);
	printf("fault_readable=%zx\n", fault_in_iov_iter_readable(&it, 1000));
	printf("fault_writeable=%zx\n", fault_in_iov_iter_writeable(&it, 1000));

	struct iovec_h *uvec = (struct iovec_h *)(page_data(20));
	uvec[0] = (struct iovec_h){ ubuf, 111 };
	uvec[1] = (struct iovec_h){ ubuf + 1000, 222 };
	uvec[2] = (struct iovec_h){ ubuf + 2000, 333 };
	iovp = fast;
	ssize_t ret = import_iovec(WRITE_DIR, uvec, 3, 3, &iovp, &it);
	printf("import_iovec_small ret=%zx iovp_null=%u\n", (size_t)ret, iovp == NULL);
	print_iter("import_iovec_small_iter", &it);
	if (iovp)
		kfree(iovp);

	uvec[3] = (struct iovec_h){ ubuf + 3000, 444 };
	uvec[4] = (struct iovec_h){ ubuf + 4000, 555 };
	uvec[5] = (struct iovec_h){ ubuf + 5000, 666 };
	iovp = fast;
	ret = import_iovec(WRITE_DIR, uvec, 6, 2, &iovp, &it);
	printf("import_iovec_large ret=%zx iovp_null=%u\n", (size_t)ret, iovp == NULL);
	print_iter("import_iovec_large_iter", &it);
	if (iovp) {
		print_iovec_like("import_iovec_large_mem", iovp, 6);
		kfree(iovp);
	}
	print_counters("user_import_counters");
}

static void test_access_rejection(void)
{
	struct iov_iter_h it;
	struct iovec_h iov[2];
	struct iovec_h fast[2];
	struct iovec_h *iovp;
	void *bad = (void *)(uintptr_t)0x0000800000000000ULL;
	void *wrap = (void *)(uintptr_t)0xfffffffffffff000ULL;
	static unsigned char scratch[512];
	fill_pattern(scratch, sizeof(scratch), 9);

	memset(&it, 0, sizeof(it));
	int rc = import_ubuf(WRITE_DIR, bad, 100, &it);
	printf("reject_import_ubuf_high rc=%d\n", rc);
	rc = import_ubuf(WRITE_DIR, wrap, 100, &it);
	printf("reject_import_ubuf_wrap rc=%d\n", rc);

	iovp = fast;
	ssize_t ret = import_iovec(WRITE_DIR, (const struct iovec_h *)bad, 2, 2, &iovp, &it);
	printf("reject_import_uvector ret=%zd iovp_null=%u\n", ret, iovp == NULL);

	struct iovec_h *uvec = (struct iovec_h *)(page_data(21));
	uvec[0] = (struct iovec_h){ bad, 100 };
	uvec[1] = (struct iovec_h){ page_data(16), 100 };
	iovp = fast;
	ret = import_iovec(WRITE_DIR, uvec, 2, 2, &iovp, &it);
	printf("reject_import_segment ret=%zd iovp_null=%u\n", ret, iovp == NULL);
	if (iovp)
		kfree(iovp);

	iov[0] = (struct iovec_h){ bad, 100 };
	iov[1] = (struct iovec_h){ wrap, 100 };
	iov_iter_init(&it, READ_DIR, iov, 2, 200);
	printf("reject_copy_to_user ret=%zx\n", _copy_to_iter(scratch, 200, &it));
	print_iter("reject_copy_to_user_iter", &it);
	iov_iter_init(&it, READ_DIR, iov, 2, 200);
	printf("reject_zero_user ret=%zx\n", iov_iter_zero(200, &it));
	print_iter("reject_zero_user_iter", &it);
}

static void test_page_copy_and_dup(void)
{
	struct kvec_h kv[2];
	struct iov_iter_h it, dup;
	static unsigned char scratch[8192];
	fill_pattern(scratch, sizeof(scratch), 5);
	memset(page_data(5), 0, 3 * PAGE_SIZE_H);
	kv[0] = (struct kvec_h){ scratch, 2500 };
	kv[1] = (struct kvec_h){ scratch + 2500, 2500 };

	iov_iter_kvec(&it, READ_DIR, kv, 2, 5000);
	printf("copy_page_to ret=%zx\n", copy_page_to_iter(page_ptr(5), 37, 3000, &it));
	print_iter("copy_page_to_iter", &it);
	print_hash("copy_page_to_data", page_data(5), 3 * PAGE_SIZE_H);

	import_ubuf(READ_DIR, page_data(16) + 33, 2000, &it);
	memset(page_data(7), 0, PAGE_SIZE_H);
	printf("copy_page_nofault ret=%zx\n",
	       copy_page_to_iter_nofault(page_ptr(7), 11, 2000, &it));
	print_iter("copy_page_nofault_iter", &it);
	print_hash("copy_page_nofault_data", page_data(7), PAGE_SIZE_H);

	memset(scratch, 0, sizeof(scratch));
	iov_iter_kvec(&it, WRITE_DIR, kv, 2, 5000);
	printf("copy_page_from ret=%zx\n", copy_page_from_iter(page_ptr(5), 37, 3000, &it));
	print_hash("copy_page_from_out", scratch, 5000);

	memset(scratch, 0, sizeof(scratch));
	fill_pattern(page_data(6), PAGE_SIZE_H, 6);
	iov_iter_kvec(&it, WRITE_DIR, kv, 2, 1200);
	printf("copy_folio_atomic ret=%zx\n", copy_folio_from_iter_atomic(page_ptr(6), 25, 1200, &it));
	print_hash("copy_folio_atomic_dst", page_data(6), PAGE_SIZE_H);

	make_order1_folio(8);
	memset(page_data(8), 0, 2 * PAGE_SIZE_H);
	fill_pattern(scratch, sizeof(scratch), 7);
	iov_iter_kvec(&it, WRITE_DIR, kv, 2, 5000);
	printf("copy_folio_atomic_order1 ret=%zx\n",
	       copy_folio_from_iter_atomic(page_ptr(8), 37, 5000, &it));
	print_hash("copy_folio_atomic_order1_dst", page_data(8), 2 * PAGE_SIZE_H);

	iov_iter_kvec(&it, READ_DIR, kv, 2, 5000);
	const void *dupmem = dup_iter(&dup, &it, GFP_KERNEL_H);
	printf("dup_kvec nonnull=%u\n", dupmem != NULL);
	print_iter("dup_kvec_iter", &dup);
	if (dupmem) {
		const struct kvec_h *dv = dupmem;
		printf("dup_kvec_mem n=2");
		for (unsigned int i = 0; i < 2; i++) {
			long rel = -1;
			if ((unsigned char *)dv[i].iov_base >= scratch &&
			    (unsigned char *)dv[i].iov_base < scratch + sizeof(scratch))
				rel = (long)((unsigned char *)dv[i].iov_base - scratch);
			printf(" [%lx,%zx]", (unsigned long)rel, dv[i].iov_len);
		}
		printf("\n");
		kfree(dupmem);
	}
	print_counters("page_dup_counters");
}

static unsigned int output_pages_for(ssize_t ret, size_t off, unsigned int maxpages)
{
	if (ret <= 0)
		return 0;
	unsigned long long n = ((unsigned long long)off + (unsigned long long)ret + PAGE_SIZE_H - 1) / PAGE_SIZE_H;
	if (n > maxpages)
		n = maxpages;
	return (unsigned int)n;
}

static void print_page_array(const char *tag, void **pages, unsigned int n)
{
	printf("%s n=%u", tag, n);
	for (unsigned int i = 0; i < n; i++)
		printf(" %ld:%d", page_index(pages[i]), pages[i] ? *page_refcount(pages[i]) : -1);
	printf("\n");
}

static void test_extraction(void)
{
	struct iov_iter_h it;
	struct kvec_h kv[2];
	struct bio_vec_h bv[2], outbv[6];
	struct folio_queue_h fq1, fq2;
	void *caller_pages[5];
	void **pages = NULL;
	size_t off = 999;
	ssize_t ret;
	unsigned char *ubuf = page_data(16) + 123;
	setup_xarray();
	setup_folioq(&fq1, &fq2);

	import_ubuf(WRITE_DIR, ubuf, 6000, &it);
	ret = iov_iter_extract_pages(&it, &pages, 6000, 4, 0, &off);
	printf("extract_ubuf ret=%zx off=%zx\n", (size_t)ret, off);
	print_iter("extract_ubuf_iter", &it);
	unsigned int np = output_pages_for(ret, off, 4);
	print_page_array("extract_ubuf_pages", pages, np);
	for (unsigned int i = 0; i < np; i++)
		unpin_user_page(pages[i]);
	kvfree(pages);

	import_ubuf(WRITE_DIR, ubuf, 6000, &it);
	ret = iov_iter_get_pages2(&it, caller_pages, 6000, 5, &off);
	printf("gup2_ubuf ret=%zx off=%zx\n", (size_t)ret, off);
	np = output_pages_for(ret, off, 5);
	print_page_array("gup2_ubuf_pages", caller_pages, np);
	for (unsigned int i = 0; i < np; i++)
		unpin_user_page(caller_pages[i]);

	import_ubuf(WRITE_DIR, ubuf, 6000, &it);
	pages = NULL;
	ret = iov_iter_get_pages_alloc2(&it, &pages, 6000, &off);
	printf("gupalloc_ubuf ret=%zx off=%zx\n", (size_t)ret, off);
	np = output_pages_for(ret, off, 5);
	print_page_array("gupalloc_ubuf_pages", pages, np);
	for (unsigned int i = 0; i < np; i++)
		unpin_user_page(pages[i]);
	kvfree(pages);

	kv[0] = (struct kvec_h){ kvec_area + 256, 3000 };
	kv[1] = (struct kvec_h){ kvec_area + 4096, 1000 };
	iov_iter_kvec(&it, WRITE_DIR, kv, 2, 4000);
	pages = NULL;
	ret = iov_iter_extract_pages(&it, &pages, 4000, 4, 0, &off);
	printf("extract_kvec ret=%zx off=%zx\n", (size_t)ret, off);
	print_iter("extract_kvec_iter", &it);
	np = output_pages_for(ret, off, 4);
	print_page_array("extract_kvec_pages", pages, np);
	kvfree(pages);

	bv[0] = (struct bio_vec_h){ page_ptr(2), 2000, 100 };
	bv[1] = (struct bio_vec_h){ page_ptr(3), 2000, 0 };
	iov_iter_bvec(&it, WRITE_DIR, bv, 2, 4000);
	void **bp = caller_pages;
	ret = iov_iter_extract_pages(&it, &bp, 4000, 4, 0, &off);
	printf("extract_bvec ret=%zx off=%zx\n", (size_t)ret, off);
	np = output_pages_for(ret, off, 4);
	print_page_array("extract_bvec_pages", caller_pages, np);

	/* Start one byte before the end of slot 30 in a fully populated
	 * 31-slot folioq segment; extraction must cross into the next segment.
	 */
	iov_iter_folio_queue(&it, WRITE_DIR, &fq1, 30, 4095, 8192);
	pages = NULL;
	ret = iov_iter_extract_pages(&it, &pages, 8192, 4, 0, &off);
	printf("extract_folioq ret=%zx off=%zx\n", (size_t)ret, off);
	print_iter("extract_folioq_iter", &it);
	np = output_pages_for(ret, off, 4);
	print_page_array("extract_folioq_pages", pages, np);
	kvfree(pages);

	iov_iter_xarray(&it, WRITE_DIR, &xa, 0x1000 + 100, 5000);
	pages = NULL;
	ret = iov_iter_extract_pages(&it, &pages, 5000, 4, 0, &off);
	printf("extract_xarray ret=%zx off=%zx\n", (size_t)ret, off);
	print_iter("extract_xarray_iter", &it);
	np = output_pages_for(ret, off, 4);
	print_page_array("extract_xarray_pages", pages, np);
	kvfree(pages);

	kv[0] = (struct kvec_h){ kvec_area + 512, 2048 };
	iov_iter_kvec(&it, WRITE_DIR, kv, 1, 2048);
	unsigned short nr = 0;
	memset(outbv, 0, sizeof(outbv));
	ret = iov_iter_extract_bvecs(&it, outbv, 2048, &nr, 6, 0xff, 0);
	printf("extract_bvecs ret=%zx nr=%u", (size_t)ret, nr);
	for (unsigned int i = 0; i < nr && i < 6; i++)
		printf(" [%ld,%x,%x]", page_index(outbv[i].bv_page), outbv[i].bv_len, outbv[i].bv_offset);
	printf("\n");
	print_iter("extract_bvecs_iter", &it);
	print_counters("extract_counters");
}

static void test_advance_revert_restore(void)
{
	struct bio_vec_h bv[4];
	struct iov_iter_h it;
	struct iov_iter_state_h st;
	struct folio_queue_h fq1, fq2;
	setup_xarray();
	setup_folioq(&fq1, &fq2);

	bv[0] = (struct bio_vec_h){ page_ptr(1), 100, 10 };
	bv[1] = (struct bio_vec_h){ page_ptr(2), 200, 20 };
	bv[2] = (struct bio_vec_h){ page_ptr(3), 300, 30 };
	iov_iter_bvec(&it, WRITE_DIR, bv, 3, 600);
	st = (struct iov_iter_state_h){ it.iov_offset, it.count, it.aux };
	iov_iter_advance(&it, 175);
	print_iter("adv_bvec_175", &it);
	iov_iter_advance(&it, 250);
	print_iter("adv_bvec_425", &it);
	iov_iter_revert(&it, 90);
	print_iter("rev_bvec_90", &it);
	iov_iter_restore(&it, &st);
	print_iter("restore_bvec", &it);

	iov_iter_folio_queue(&it, WRITE_DIR, &fq1, 0, 0, 32 * PAGE_SIZE_H);
	iov_iter_advance(&it, 31 * PAGE_SIZE_H - 1);
	print_iter("adv_folioq_edge", &it);
	iov_iter_advance(&it, 2);
	print_iter("adv_folioq_cross", &it);
	iov_iter_advance(&it, 4097);
	print_iter("adv_folioq_cross2", &it);
	iov_iter_revert(&it, 500);
	print_iter("rev_folioq_500", &it);

	iov_iter_xarray(&it, READ_DIR, &xa, 0x1023, 7000);
	iov_iter_advance(&it, 2500);
	print_iter("adv_xarray_2500", &it);
	iov_iter_revert(&it, 700);
	print_iter("rev_xarray_700", &it);

	iov_iter_discard(&it, READ_DIR, 1000);
	iov_iter_advance(&it, 600);
	print_iter("adv_discard", &it);
	iov_iter_revert(&it, 200);
	print_iter("rev_discard", &it);
}

int main(void)
{
	long gsbase = -1;
	syscall(SYS_arch_prctl, ARCH_GET_GS, &gsbase);
	vmemmap_base = (unsigned long)(uintptr_t)page_mem;
	page_offset_base = (unsigned long)(uintptr_t)direct_map;
	phys_base = 0;
	const_current_task = (unsigned long)(uintptr_t)fake_task;
	reset_pages();
	memset(direct_map, 0, sizeof(direct_map));
	memset(kvec_area, 0, sizeof(kvec_area));

	printf("IOV_ITER_DIFFERENTIAL v1 gsbase=%lx\n", (unsigned long)gsbase);
	test_constructors_and_queries();
	test_copy_kvec();
	test_copy_bvec_xarray_folioq();
	test_user_and_import();
	test_page_copy_and_dup();
	test_access_rejection();
	test_extraction();
	test_advance_revert_restore();
	printf("final preempt=%lx pf_disabled=%lx ref0=%d ref16=%d\n",
	       __preempt_count,
	       *(unsigned long *)(fake_task + 0x79c),
	       *page_refcount(page_ptr(0)), *page_refcount(page_ptr(16)));
	print_counters("final_counters");
	printf("IOV_ITER_DIFFERENTIAL_COMPLETE\n");
	return 0;
}
