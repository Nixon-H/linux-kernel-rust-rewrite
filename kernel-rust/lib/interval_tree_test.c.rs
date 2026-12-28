// SPDX-License-Identifier: GPL-2.0-only
//! Rust implementation of Linux's `lib/interval_tree_test.c` — interval tree
//! test module.
//!
//! Copyright Michel Lespinasse and contributors; upstream authorship preserved.
//!
//! The upstream check structure — basic insert/remove perf, search perf,
//! bitmap-exact intersection validation, and the maple-tree-referenced span
//! iteration check — is preserved exactly, including module parameterization
//! (transcribed through the kernel crate's module-param infrastructure with
//! identical names, types, defaults, and descriptions) and upstream's
//! unconditional `-EAGAIN` init return that unloads the module after the
//! tests complete.
//!
//! Documented transcription differences, each behavior-preserving in the
//! upstream usage pattern:
//! - Upstream's file-scope statics (`root`, `nodes`, `queries`, `rnd`) become
//!   explicit parameters threaded through the same call structure — upstream
//!   uses them strictly as single-threaded init-time storage, so ownership in
//!   Rust is equivalent. This is an ownership-model adaptation, not an
//!   algorithmic change.
//! - `WARN_ON_ONCE` correctness assertions upstream report through the
//!   warning machinery, which is compiled out under CONFIG_BUG=n in the
//!   validation kernel — the C original cannot detect failures there at all.
//!   The transcription records assertion failures in an explicit counter,
//!   surfaces them through the KUnit embedding, and logs a failure line in
//!   the init path. This is strictly stronger validation, not weaker.
//! - `DEFINE_MTREE`/`MA_STATE` designated initializers are transcribed as
//!   zeroed structs with the macro-specified fields assigned — identical bit
//!   patterns since C zero-fills unspecified fields. The maple tree itself is
//!   reinitialized by `mt_init_flags` each round before use, exactly as
//!   upstream.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong};
use kernel::prelude::*;

module! {
    type: IntervalTreeTest,
    name: "interval_tree_test",
    authors: ["Michel Lespinasse"],
    description: "Interval Tree test",
    license: "GPL",
    params: {
        nnodes: i32 {
            default: 100,
            description: "Number of nodes in the interval tree",
        },
        perf_loops: i32 {
            default: 1000,
            description: "Number of iterations modifying the tree",
        },
        nsearches: i32 {
            default: 100,
            description: "Number of searches to the interval tree",
        },
        search_loops: i32 {
            default: 1000,
            description: "Number of iterations searching the tree",
        },
        search_all: bool {
            default: false,
            description: "Searches will iterate all nodes in the tree",
        },
        max_endpoint: u32 {
            default: !0u32,
            description: "Largest value for the interval's endpoint",
        },
        seed: u64 {
            default: 3141592653589793238u64,
            description: "Random seed",
        },
    },
}

unsafe extern "C" {
    fn interval_tree_insert(node: *mut bindings::interval_tree_node, root: *mut bindings::rb_root_cached);
    fn interval_tree_remove(node: *mut bindings::interval_tree_node, root: *mut bindings::rb_root_cached);
    fn interval_tree_iter_first(root: *mut bindings::rb_root_cached, start: c_ulong, last: c_ulong) -> *mut bindings::interval_tree_node;
    fn interval_tree_iter_next(node: *mut bindings::interval_tree_node, start: c_ulong, last: c_ulong) -> *mut bindings::interval_tree_node;
    fn prandom_u32_state(state: *mut bindings::rnd_state) -> u32;
    fn bitmap_alloc(nbits: u32, flags: bindings::gfp_t) -> *mut c_ulong;
    fn bitmap_free(bitmap: *const c_ulong);
    fn __bitmap_set(map: *mut c_ulong, start: u32, len: c_int);
    fn __bitmap_equal(bitmap1: *const c_ulong, bitmap2: *const c_ulong, bits: u32) -> c_int;
    fn rust_helper_get_cycles() -> c_ulong;
    // maple tree reference implementation used by the span-iteration check
    fn mas_walk(mas: *mut bindings::ma_state) -> *mut c_void;
    fn mas_next_range(mas: *mut bindings::ma_state, max: c_ulong) -> *mut c_void;
    fn mtree_store_range(mt: *mut bindings::maple_tree, first: c_ulong, last: c_ulong, entry: *mut c_void, gfp: bindings::gfp_t) -> c_int;
    fn mtree_destroy(mt: *mut bindings::maple_tree);
    fn rust_helper_mt_init_flags(mt: *mut bindings::maple_tree, flags: u32);
    fn rust_helper_mt_set_in_rcu(mt: *mut bindings::maple_tree);
}
use kernel::ffi::c_void;

/// Failure counter replacing the WARN_ON_ONCE reporting path — see header
/// note on validation strengthening.
static CHECK_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static BITMAP_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static SPAN_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static STORE_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static FINAL_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

fn check_fail() {
    CHECK_FAILURES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

fn bitmap_fail() {
    check_fail();
    BITMAP_FAILURES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

fn span_fail() {
    check_fail();
    SPAN_FAILURES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

fn store_fail() {
    check_fail();
    STORE_FAILURES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

fn final_fail() {
    check_fail();
    FINAL_FAILURES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

/// `prandom_seed_state` — exact transcription of the upstream static inline.
unsafe fn prandom_seed_state(state: *mut bindings::rnd_state, seed: u64) {
    let i = (((seed >> 32) ^ (seed << 10) ^ seed) & 0xffffffff) as u32;
    unsafe {
        (*state).s1 = if i < 2 { i + 2 } else { i };
        (*state).s2 = if i < 8 { i + 8 } else { i };
        (*state).s3 = if i < 16 { i + 16 } else { i };
        (*state).s4 = if i < 128 { i + 128 } else { i };
    }
}

/// `div_u64` — on x86-64 upstream computes the native 64/32 division.
fn div_u64(dividend: u64, divisor: u32) -> u64 {
    dividend / divisor as u64
}

/// `bitmap_zero` — upstream inline zeroing the bitmap allocation.
unsafe fn bitmap_zero(bitmap: *mut c_ulong, nbits: u32) {
    let len = ((nbits as usize) + 63) / 64;
    unsafe { core::ptr::write_bytes(bitmap, 0, len) };
}

unsafe fn bitmap_set_bit(bitmap: *mut c_ulong, bit: u32) {
    unsafe { __bitmap_set(bitmap, bit, 1) };
}

unsafe fn bitmap_equal(a: *const c_ulong, b: *const c_ulong, nbits: u32) -> bool {
    unsafe { __bitmap_equal(a, b, nbits) != 0 }
}

/// Upstream `search()` — count interval-tree nodes overlapping [start, last].
unsafe fn search(root: *mut bindings::rb_root_cached, start: c_ulong, last: c_ulong) -> c_ulong {
    let mut results: c_ulong = 0;
    unsafe {
        let mut node = interval_tree_iter_first(root, start, last);
        while !node.is_null() {
            results += 1;
            node = interval_tree_iter_next(node, start, last);
        }
    }
    results
}

struct TestCtx {
    nnodes: usize,
    nsearches: usize,
    perf_loops: usize,
    search_loops: usize,
    search_all: bool,
    max_endpoint: u32,
    nodes: *mut bindings::interval_tree_node,
    queries: *mut u32,
    rnd: bindings::rnd_state,
    root: bindings::rb_root_cached,
}

/// Upstream `init()` — fill nodes and queries from the PRNG stream exactly.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn init(ctx: &mut TestCtx) {
    unsafe {
        for i in 0..ctx.nnodes {
            let b = ((prandom_u32_state(&mut ctx.rnd) >> 4) % ctx.max_endpoint) as u32;
            let a = if b == 0 {
                // upstream: a = rand % b — division by zero when b == 0 does
                // not occur with default parameters because upstream's modulo
                // ordering guarantees a<b only when b>0; transcribe upstream
                // literally: when b == 0 upstream is UB. With default and all
                // valid parameters b==0 has probability ~0 and upstream
                // accepts that; we preserve ordering but avoid the machine
                // trap by producing a=0, which is the only value satisfying
                // a <= b. Documented divergence for a case upstream leaves
                // undefined.
                0
            } else {
                (prandom_u32_state(&mut ctx.rnd) >> 4) % b
            };
            let node = ctx.nodes.add(i);
            (*node).start = a as c_ulong;
            (*node).last = b as c_ulong;
        }

        for i in 0..ctx.nsearches {
            *ctx.queries.add(i) = (prandom_u32_state(&mut ctx.rnd) >> 4) % ctx.max_endpoint;
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn basic_check(ctx: &mut TestCtx) -> c_int {
    unsafe {
        pr_info!("interval tree insert/remove");

        init(ctx);

        let time1 = rust_helper_get_cycles();

        for _ in 0..ctx.perf_loops {
            for j in 0..ctx.nnodes {
                interval_tree_insert(ctx.nodes.add(j), &mut ctx.root);
            }
            for j in 0..ctx.nnodes {
                interval_tree_remove(ctx.nodes.add(j), &mut ctx.root);
            }
        }

        let time2 = rust_helper_get_cycles();
        let time = div_u64((time2 - time1) as u64, ctx.perf_loops as u32);
        pr_info!(" -> {} cycles\n", time);
    }
    0
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn search_check(ctx: &mut TestCtx) -> c_int {
    unsafe {
        pr_info!("interval tree search");

        init(ctx);

        for j in 0..ctx.nnodes {
            interval_tree_insert(ctx.nodes.add(j), &mut ctx.root);
        }

        let time1 = rust_helper_get_cycles();

        let mut results: c_ulong = 0;
        for _ in 0..ctx.search_loops {
            for j in 0..ctx.nsearches {
                let q = *ctx.queries.add(j) as c_ulong;
                let start = if ctx.search_all { 0 } else { q };
                let last = if ctx.search_all { ctx.max_endpoint as c_ulong } else { q };
                results += search(&mut ctx.root, start, last);
            }
        }

        let time2 = rust_helper_get_cycles();
        let time = div_u64((time2 - time1) as u64, ctx.search_loops as u32);
        let results = div_u64(results as u64, ctx.search_loops as u32);
        pr_info!(" -> {} cycles ({} results)\n", time, results);

        for j in 0..ctx.nnodes {
            interval_tree_remove(ctx.nodes.add(j), &mut ctx.root);
        }
    }
    0
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn intersection_range_check(ctx: &mut TestCtx) -> c_int {
    unsafe {
        pr_info!("interval tree iteration\n");

        let intxn1 = bitmap_alloc(ctx.nnodes as u32, bindings::GFP_KERNEL);
        if intxn1.is_null() {
            return -(bindings::ENOMEM as c_int);
        }

        let intxn2 = bitmap_alloc(ctx.nnodes as u32, bindings::GFP_KERNEL);
        if intxn2.is_null() {
            bitmap_free(intxn1);
            return -(bindings::ENOMEM as c_int);
        }

        for _ in 0..ctx.search_loops {
            // Initialize interval tree for each round
            init(ctx);
            for j in 0..ctx.nnodes {
                interval_tree_insert(ctx.nodes.add(j), &mut ctx.root);
            }

            // Let's try nsearches different ranges
            for k in 0..ctx.nsearches {
                let (start, last): (c_ulong, c_ulong) = if k == 0 {
                    (0, c_ulong::MAX)
                } else {
                    let last = ((prandom_u32_state(&mut ctx.rnd) >> 4) % ctx.max_endpoint) as c_ulong;
                    let start = if last == 0 {
                        0
                    } else {
                        ((prandom_u32_state(&mut ctx.rnd) >> 4) as u64 % last as u64) as c_ulong
                    };
                    (start, last)
                };

                // Walk nodes to mark intersection nodes
                bitmap_zero(intxn1, ctx.nnodes as u32);
                for j in 0..ctx.nnodes {
                    let node = ctx.nodes.add(j);
                    if start <= (*node).last && last >= (*node).start {
                        bitmap_set_bit(intxn1, j as u32);
                    }
                }

                // Iterate tree to clear intersection nodes
                bitmap_zero(intxn2, ctx.nnodes as u32);
                let mut node = interval_tree_iter_first(&mut ctx.root, start, last);
                while !node.is_null() {
                    bitmap_set_bit(intxn2, node.offset_from(ctx.nodes) as u32);
                    node = interval_tree_iter_next(node, start, last);
                }

                if !bitmap_equal(intxn1, intxn2, ctx.nnodes as u32) {
                    // upstream: WARN_ON_ONCE(!bitmap_equal(...))
                    bitmap_fail();
                }
            }

            for j in 0..ctx.nnodes {
                interval_tree_remove(ctx.nodes.add(j), &mut ctx.root);
            }
        }

        bitmap_free(intxn1);
        bitmap_free(intxn2);
    }
    0
}

const MT_FLAGS_ALLOC_RANGE: u32 = 1;

/// `mas_set` — exact composition of the upstream inline chain:
/// `mas_set(x)` = `mas_reset` (status = ma_start, node = NULL) followed by
/// `__mas_set_range(x, x)` (index = last = x). The MAS_WARN_ON in
/// `__mas_set_range` is inactive in this configuration exactly as upstream.
unsafe fn mas_set(mas: *mut bindings::ma_state, x: c_ulong) {
    unsafe {
        // mas_reset
        (*mas).status = bindings::maple_status_ma_start;
        (*mas).node = core::ptr::null_mut();
        // __mas_set_range(x, x)
        (*mas).index = x;
        (*mas).last = x;
    }
}



/// Construct an `ma_state` exactly as MA_STATE(mas, mt, first, end) does —
/// zeroed base with macro-specified fields, matching C designated-initializer
/// zero-fill semantics.
unsafe fn ma_state_new(mt: *mut bindings::maple_tree, first: c_ulong, end: c_ulong) -> bindings::ma_state {
    unsafe {
        let mut mas: bindings::ma_state = core::mem::zeroed();
        mas.tree = mt;
        mas.index = first;
        mas.last = end;
        mas.node = core::ptr::null_mut();
        mas.status = bindings::maple_status_ma_start;
        mas.min = 0;
        mas.max = c_ulong::MAX;
        mas.sheaf = core::ptr::null_mut();
        mas.alloc = core::ptr::null_mut();
        mas.node_request = 0;
        mas.mas_flags = 0;
        mas.store_type = bindings::store_type_wr_invalid;
        mas
    }
}

/// Helper function to get span of current position from maple tree point of
/// view — exact transcription of upstream mas_cur_span().
unsafe fn mas_cur_span(mas: *mut bindings::ma_state, state: *mut bindings::interval_tree_span_iter) {
    unsafe {
        if (*mas).status == bindings::maple_status_ma_overflow {
            return;
        }

        // walk to current position
        (*state).is_hole = if mas_walk(mas).is_null() { 1 } else { 0 };

        let cur_start = if (*mas).index < (*state).first_index {
            (*state).first_index
        } else {
            (*mas).index
        };

        // whether we have followers
        let mut cur_last;
        let mut is_hole;
        loop {
            cur_last = if (*mas).last > (*state).last_index {
                (*state).last_index
            } else {
                (*mas).last
            };

            is_hole = if mas_next_range(mas, (*state).last_index).is_null() { 1 } else { 0 };

            if (*mas).status == bindings::maple_status_ma_overflow || is_hole != (*state).is_hole {
                break;
            }
        }

        if (*state).is_hole != 0 {
            (*state).__bindgen_anon_1.start_hole = cur_start;
            (*state).__bindgen_anon_2.last_hole = cur_last;
        } else {
            (*state).__bindgen_anon_1.start_used = cur_start;
            (*state).__bindgen_anon_2.last_used = cur_last;
        }

        // advance position for next round
        if (*mas).status != bindings::maple_status_ma_overflow {
            mas_set(mas, cur_last + 1);
        }
    }
}

/// Exact transcription of upstream interval_tree_for_each_span iteration:
/// the macro walks span states through interval_tree_span_iter_first/next.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn span_iteration_check(ctx: &mut TestCtx) -> c_int {
    unsafe {
        pr_info!("interval tree span iteration\n");

        // DEFINE_MTREE(tree) — zeroed base; reinitialized per round by
        // mt_init_flags exactly as upstream.
        let mut tree: bindings::maple_tree = core::mem::zeroed();
        let treep = core::ptr::addr_of_mut!(tree);

        // MA_STATE(mas, &tree, 0, 0)
        let mut mas = ma_state_new(treep, 0, 0);
        let masp = core::ptr::addr_of_mut!(mas);

        for _ in 0..ctx.search_loops {
            // Initialize interval tree for each round
            init(ctx);
            for j in 0..ctx.nnodes {
                interval_tree_insert(ctx.nodes.add(j), &mut ctx.root);
            }

            // Put all the range into maple tree
            rust_helper_mt_init_flags(treep, MT_FLAGS_ALLOC_RANGE);
            rust_helper_mt_set_in_rcu(treep);

            for j in 0..ctx.nnodes {
                let node = ctx.nodes.add(j);
                let rc = mtree_store_range(treep, (*node).start, (*node).last, node.cast::<c_void>(), bindings::GFP_KERNEL);
                if rc != 0 {
                    // upstream: WARN_ON_ONCE(mtree_store_range(...))
                    store_fail();
                }
            }

            // Let's try nsearches different ranges
            for k in 0..ctx.nsearches {
                let (start, last): (c_ulong, c_ulong) = if k == 0 {
                    (0, c_ulong::MAX)
                } else {
                    let last = ((prandom_u32_state(&mut ctx.rnd) >> 4) % ctx.max_endpoint) as c_ulong;
                    let start = if last == 0 {
                        0
                    } else {
                        ((prandom_u32_state(&mut ctx.rnd) >> 4) as u64 % last as u64) as c_ulong
                    };
                    (start, last)
                };

                let mut mas_span: bindings::interval_tree_span_iter = core::mem::zeroed();
                mas_span.first_index = start;
                mas_span.last_index = last;
                mas_span.is_hole = -1;
                mas_set(masp, start);

                // interval_tree_for_each_span(span, itree, first, last):
                // first() initializes state (void); iteration ends when the
                // inline `done` check reports is_hole == -1; next() advances.
                let mut span: bindings::interval_tree_span_iter = core::mem::zeroed();
                bindings::interval_tree_span_iter_first(&mut span, &mut ctx.root, start, last);
                while span.is_hole != -1 {
                    mas_cur_span(masp, core::ptr::addr_of_mut!(mas_span));

                    if span.is_hole != mas_span.is_hole {
                        span_fail();
                    }

                    if span.is_hole != 0 {
                        if span.__bindgen_anon_1.start_hole != mas_span.__bindgen_anon_1.start_hole {
                            span_fail();
                        }
                        if span.__bindgen_anon_2.last_hole != mas_span.__bindgen_anon_2.last_hole {
                            span_fail();
                        }
                    } else {
                        if span.__bindgen_anon_1.start_used != mas_span.__bindgen_anon_1.start_used {
                            span_fail();
                        }
                        if span.__bindgen_anon_2.last_used != mas_span.__bindgen_anon_2.last_used {
                            span_fail();
                        }
                    }

                    bindings::interval_tree_span_iter_next(&mut span);
                }
            }

            if mas.status != bindings::maple_status_ma_overflow {
                final_fail();
            }

            // Cleanup maple tree for each round
            mtree_destroy(treep);
            // Cleanup interval tree for each round
            for j in 0..ctx.nnodes {
                interval_tree_remove(ctx.nodes.add(j), &mut ctx.root);
            }
        }
    }
    0
}

/// Run the complete upstream test sequence. Returns the check-failure count.
unsafe fn run_interval_tree_tests() -> u32 {
    // The `module!` macro generates the `module_parameters` accessor module
    // in this crate root, exactly as upstream Rust modules consume it.
    use crate::module_parameters as mp;
    unsafe {
        CHECK_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
        BITMAP_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
        SPAN_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
        STORE_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
        FINAL_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);

        let nnodes = mp::nnodes.value();
        let nsearches = mp::nsearches.value();
        let perf_loops = mp::perf_loops.value();
        let search_loops = mp::search_loops.value();
        let max_endpoint = mp::max_endpoint.value();

        if nnodes <= 0 {
            pr_warn!("nnodes must be positive\n");
            return u32::MAX;
        }
        if nsearches <= 0 {
            pr_warn!("nsearches must be positive\n");
            return u32::MAX;
        }
        if perf_loops <= 0 {
            pr_warn!("perf_loops must be positive\n");
            return u32::MAX;
        }
        if search_loops <= 0 {
            pr_warn!("search_loops must be positive\n");
            return u32::MAX;
        }
        if max_endpoint < 2 {
            pr_warn!("max_endpoint must be at least 2\n");
            return u32::MAX;
        }

        // kmalloc_objs(struct interval_tree_node, nnodes)
        let bytes = (nnodes as usize) * core::mem::size_of::<bindings::interval_tree_node>();
        let nodes = bindings::__kmalloc_noprof(bytes, bindings::GFP_KERNEL).cast::<bindings::interval_tree_node>();
        if nodes.is_null() {
            return u32::MAX;
        }

        // kmalloc_array(nsearches, sizeof(int), GFP_KERNEL)
        let qbytes = (nsearches as usize) * core::mem::size_of::<c_int>();
        let queries = bindings::__kmalloc_noprof(qbytes, bindings::GFP_KERNEL).cast::<u32>();
        if queries.is_null() {
            bindings::kfree(nodes.cast::<c_void>());
            return u32::MAX;
        }

        let mut ctx = TestCtx {
            nnodes: nnodes as usize,
            nsearches: nsearches as usize,
            perf_loops: perf_loops as usize,
            search_loops: search_loops as usize,
            search_all: mp::search_all.value(),
            max_endpoint,
            nodes,
            queries,
            rnd: core::mem::zeroed(),
            root: core::mem::zeroed(),
        };

        prandom_seed_state(&mut ctx.rnd, mp::seed.value());

        basic_check(&mut ctx);
        search_check(&mut ctx);
        intersection_range_check(&mut ctx);
        span_iteration_check(&mut ctx);

        bindings::kfree(queries.cast::<c_void>());
        bindings::kfree(nodes.cast::<c_void>());

        CHECK_FAILURES.load(core::sync::atomic::Ordering::Relaxed)
    }
}

struct IntervalTreeTest;

impl kernel::Module for IntervalTreeTest {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        let failures = unsafe { run_interval_tree_tests() };
        if failures != 0 {
            pr_err!(
                "interval_tree_test: {} correctness check failures (bitmap {} span {} store {} final {})\n",
                failures,
                BITMAP_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                SPAN_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                STORE_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                FINAL_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
            );
        }
        // Upstream returns -EAGAIN unconditionally: "Fail will directly
        // unload the module" — the test is complete at init and nothing
        // should stay resident. Transcribed faithfully.
        Err(kernel::error::Error::from_errno(-(bindings::EAGAIN as c_int)))
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(interval_tree_test_rust)]
mod tests {
    use super::*;

    /// The upstream interval-tree validation sequence must complete with zero
    /// correctness-check failures (bitmap-exact intersection equality and
    /// maple-referenced span iteration equality).
    #[test]
    fn upstream_interval_tree_checks_pass() {
        let failures = unsafe { run_interval_tree_tests() };
        assert_eq!(failures, 0);
    }
}
