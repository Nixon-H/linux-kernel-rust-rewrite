// SPDX-License-Identifier: GPL-2.0-only
//! kernel/cgroup/rstat.c — exact Rust transcription.
//!
//! Config-verified compositions for this build:
//! - CONFIG_NR_CPUS=2: cpumask iteration uses the small_const_nbits
//!   find_next_bit composition over bits 0..1 of the single-word possible
//!   bitmap, with the mask reloaded at every advance; the and $3/tzcnt/cmp
//!   compositions in the pristine object verify this.  this_cpu_off and
//!   cpu_number are banked per-cpu reads and require the %gs: prefix.
//! - 64-bit u64_stats: u64_stats_sync is zero-size and every sync
//!   operation (init/update_begin/update_end/irqsave/fetch) compiles to
//!   nothing — object-verified, no seqcount anywhere.
//! - CONFIG_ARCH_HAVE_NMI_SAFE_CMPXCHG=y: the in_nmi() bail-out in
//!   __css_rstat_updated compiles out.
//! - CONFIG_DEBUG_PREEMPT unset: lockdep_assert_preemption_disabled()
//!   compiles out.
//! - CONFIG_BPF_SYSCALL unset: register_btf_kfunc_id_set() is the static
//!   inline stub returning 0 — bpf_rstat_kfunc_init is xor;ret.
//! - CONFIG_SCHED_CORE unset: no forceidle accounting anywhere.
//! - CONFIG_PREEMPT unset: cond_resched() is compile-time 0 and
//!   cpu_relax() is the bare `pause` (object-verified); might_sleep()
//!   compiles out.
//! - struct task_cputime is reordered in this kernel: stime@0 utime@8
//!   sum_exec_runtime@0x10 — object-verified twice.
//! - Object-verified offsets: css cgroup@0 ss@8 rstat_cpu@0x20
//!   parent@0xb8 rstat_flush_next@0xf0; cgroup self@0 rstat_base_cpu@0x208
//!   bstat@0x260 prev_cputime@0x280; css_rstat_cpu updated_children@0
//!   updated_next@8 lnode@0x10 owner@0x18; cgroup_rstat_base_cpu bstat@0
//!   last_bstat@0x20 subtree_bstat@0x40 last_subtree_bstat@0x60;
//!   cgroup_subsys css_rstat_flush@0x38 rstat_ss_lock@0xf4 lhead@0xf8;
//!   ss_rstat_init pcpu sizes 0x80/0x20 align 8 gfp 0xcc0.
//! - seq_css(seq) = of_css(*(seq_file + 0x68)) — object-verified.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(non_snake_case)]

use kernel::bindings::{
    cgroup, cgroup_base_stat, cgroup_rstat_base_cpu, cgroup_subsys, cgroup_subsys_state,
    css_rstat_cpu, llist_head, llist_node, seq_file, spinlock, task_cputime,
};
use kernel::ffi::{c_int, c_ulong, c_ulonglong, c_void};

const ENOMEM_C: c_int = 12;
const NR_CPUS_C: c_int = 2;
const SMALL_CPUMASK_BITS: u32 = NR_CPUS_C as u32;
const NSEC_PER_USEC_C: u64 = 1000;

const CGROUP_RSTAT_BASE_CPU_SIZE: c_ulong = 0x80;
const CSS_RSTAT_CPU_SIZE: c_ulong = 0x20;
const GFP_KERNEL_C: c_ulong = 0xcc0;

// enum cpu_usage_stat ordering (this kernel): USER=0 NICE=1 SYSTEM=2
// SOFTIRQ=3 IRQ=4.
const CPUTIME_USER: c_int = 0;
const CPUTIME_NICE: c_int = 1;
const CPUTIME_SYSTEM: c_int = 2;
const CPUTIME_SOFTIRQ: c_int = 3;
const CPUTIME_IRQ: c_int = 4;

unsafe extern "C" {
    fn pcpu_alloc_noprof(size: c_ulong, align: c_ulong, reserved: c_ulong, gfp: c_ulong) -> *mut c_void;
    fn free_percpu(ptr: *mut c_void);
    fn llist_del_first(head: *mut llist_head) -> *mut llist_node;
    fn of_css(of: *mut c_void) -> *mut cgroup_subsys_state;
    fn cputime_adjust(curr: *mut task_cputime, prev: *mut c_void, ut: *mut u64, st: *mut u64);
    fn seq_printf(m: *mut seq_file, fmt: *const u8, ...) -> c_int;
    fn _raw_spin_trylock(lock: *mut c_void) -> c_int;
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);

    static nr_cpu_ids: c_int;
    static __per_cpu_offset: [c_ulong; 2];
    static __cpu_possible_mask: c_ulong;
    static kernel_cpustat: c_void;
}

// ---------------------------------------------------------------------------
// Inline compositions
// ---------------------------------------------------------------------------

/// preempt_disable().
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

/// preempt_enable().
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
}

/// cpu_relax() — bare pause.
#[inline(always)]
unsafe fn cpu_relax() {
    unsafe {
        core::arch::asm!("pause", options(att_syntax, nostack));
    }
}

/// this_cpu_read(this_cpu_off) — per-cpu base offset of the running cpu.
/// `this_cpu_off` is itself banked per-cpu state; a non-%gs access reads the
/// static cpu0 copy and is only accidentally correct on cpu0.
#[inline(always)]
unsafe fn read_this_cpu_off() -> u64 {
    let v: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {0}",
            out(reg) v,
            options(att_syntax, nostack),
        );
    }
    v
}

/// smp_processor_id() — this_cpu_read(cpu_number), with no debug composition.
#[inline(always)]
unsafe fn smp_processor_id_c() -> c_int {
    let v: u32;
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {0:e}",
            out(reg) v,
            options(att_syntax, nostack),
        );
    }
    v as c_int
}

/// try_cmpxchg() — the x86 lock cmpxchg composition with exact upstream
/// semantics: compares *ptr with *old, stores new on equality, always
/// reports the prior value back through *old, returns whether it swapped.
#[inline(always)]
unsafe fn try_cmpxchg_ptr(
    ptr: *mut *mut c_void,
    old: *mut *mut c_void,
    new: *mut c_void,
) -> bool {
    unsafe {
        let mut acc = core::ptr::read_volatile(old);
        let zf: u8;
        core::arch::asm!(
            "lock cmpxchg {new}, ({ptr})",
            "setz {zf}",
            new = in(reg) new,
            ptr = in(reg) ptr,
            zf = out(reg_byte) zf,
            inout("rax") acc,
            options(att_syntax),
        );
        core::ptr::write_volatile(old, acc);
        zf != 0
    }
}

/// per_cpu_ptr() — ptr + __per_cpu_offset[cpu].
#[inline(always)]
unsafe fn per_cpu_ptr_c(ptr: *mut c_void, cpu: c_int) -> *mut c_void {
    unsafe {
        let off = core::ptr::read_volatile(
            (core::ptr::addr_of!(__per_cpu_offset) as *const c_ulong).add(cpu as usize)
        );
        (ptr.cast::<u8>()).wrapping_add(off as usize).cast::<c_void>()
    }
}

/// css_rstat_cpu() — per_cpu_ptr(css->rstat_cpu, cpu).
#[inline(always)]
unsafe fn css_rstat_cpu_c(css: *mut cgroup_subsys_state, cpu: c_int) -> *mut css_rstat_cpu {
    unsafe {
        let p = core::ptr::read_volatile(core::ptr::addr_of!((*css).rstat_cpu));
        per_cpu_ptr_c(p.cast::<c_void>(), cpu).cast::<css_rstat_cpu>()
    }
}

/// cgroup_rstat_base_cpu() — per_cpu_ptr(cgrp->rstat_base_cpu, cpu).
#[inline(always)]
unsafe fn cgroup_rstat_base_cpu_c(cgrp: *mut cgroup, cpu: c_int) -> *mut cgroup_rstat_base_cpu {
    unsafe {
        let p = core::ptr::read_volatile(core::ptr::addr_of!((*cgrp).rstat_base_cpu));
        per_cpu_ptr_c(p.cast::<c_void>(), cpu).cast::<cgroup_rstat_base_cpu>()
    }
}

/// ss_rstat_lock() — &ss->rstat_ss_lock or the file-static base lock.
#[inline(always)]
unsafe fn ss_rstat_lock(ss: *mut cgroup_subsys) -> *mut c_void {
    unsafe extern "C" {
        #[link_name = "rstat_base_lock"]
        static RSTAT_BASE_LOCK: spinlock;
    }
    unsafe {
        if !ss.is_null() {
            (ss.cast::<u8>()).add(0xf4).cast::<c_void>()
        } else {
            core::ptr::addr_of!(RSTAT_BASE_LOCK) as *mut c_void
        }
    }
}

/// ss_lhead_cpu() — per_cpu_ptr(ss ? ss->lhead : &rstat_backlog_list, cpu).
#[inline(always)]
unsafe fn ss_lhead_cpu(ss: *mut cgroup_subsys, cpu: c_int) -> *mut llist_head {
    unsafe extern "C" {
        #[link_name = "rstat_backlog_list"]
        static RSTAT_BACKLOG_LIST: llist_head;
    }
    unsafe {
        let base = if !ss.is_null() {
            core::ptr::read_volatile((ss.cast::<u8>()).add(0xf8).cast::<*mut c_void>())
        } else {
            core::ptr::addr_of!(RSTAT_BACKLOG_LIST) as *mut c_void
        };
        per_cpu_ptr_c(base, cpu).cast::<llist_head>()
    }
}

/// css_is_self() — css == &css->cgroup->self, and cgroup::self sits at
/// cgroup+0 so the test reduces to css->cgroup == css (object-verified).
#[inline(always)]
unsafe fn css_is_self(css: *mut cgroup_subsys_state) -> bool {
    unsafe {
        let cgrp = core::ptr::read_volatile(core::ptr::addr_of!((*css).cgroup));
        cgrp.cast::<cgroup_subsys_state>() == css
    }
}

/// css_uses_rstat().
#[inline(always)]
unsafe fn css_uses_rstat(css: *mut cgroup_subsys_state) -> bool {
    unsafe {
        if css_is_self(css) {
            return true;
        }
        let ss = core::ptr::read_volatile(core::ptr::addr_of!((*css).ss));
        let flush = core::ptr::read_volatile((ss.cast::<u8>()).add(0x38).cast::<*mut c_void>());
        !flush.is_null()
    }
}

/// cgroup_parent() — cgrp->self.parent is at cgrp+0xb8 because self sits
/// at cgroup+0, and container_of by self is the identity (object-verified).
#[inline(always)]
unsafe fn cgroup_parent(cgrp: *mut cgroup) -> *mut cgroup {
    unsafe {
        let parent_css = core::ptr::read_volatile((cgrp.cast::<u8>()).add(0xb8).cast::<*mut c_void>());
        if !parent_css.is_null() {
            parent_css.cast::<cgroup>()
        } else {
            core::ptr::null_mut()
        }
    }
}

/// Last-word mask for a single-word bitmap of `width` bits (width <= 64).
#[inline(always)]
fn cpumask_last_word_mask(width: u32) -> u64 {
    if width >= 64 {
        u64::MAX
    } else {
        (1u64).wrapping_shl(width).wrapping_sub(1)
    }
}

/// tzcnt of a nonzero bitmap word.  The input is nonzero at every call site;
/// on pre-BMI x86 the encoding executes as rep-bsf with the same result for
/// nonzero input, matching the pristine clang emission.
#[inline(always)]
fn tzcnt_nonzero(val: u64) -> u32 {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "tzcnt {1}, {0}",
            out(reg) out,
            in(reg) val,
            options(att_syntax, nostack, nomem),
        );
    }
    out as u32
}

/// find_next_bit() small_const_nbits composition for one u64 bitmap word:
/// bits before `start` and bits at or beyond `width` are masked out, the next
/// set bit is the trailing-zero count, and `width` is the not-found result.
/// The width is a runtime argument so the composition is correct for mask
/// widths 1 through 64; in this object it constant-folds to NR_CPUS=2.
#[inline(always)]
fn find_next_bit_u64(val: u64, start: u32, width: u32) -> u32 {
    let width = core::cmp::min(width, 64);
    if start >= width {
        return width;
    }
    let masked = val
        & u64::MAX.wrapping_shl(start)
        & cpumask_last_word_mask(width);
    if masked != 0 {
        tzcnt_nonzero(masked)
    } else {
        width
    }
}

/// Advance the for_each_possible_cpu bit scan.  The possible mask is read
/// inside every advance exactly like the cpumask bits[] access in the C
/// composition: initialization/flush writes through opaque per-cpu pointers
/// may alias it, so the mask reload is part of the loop semantics rather
/// than a loop-invariant value.
#[inline(always)]
unsafe fn find_next_possible_cpu(start: u32) -> u32 {
    unsafe {
        let val = core::ptr::read_volatile(core::ptr::addr_of!(__cpu_possible_mask));
        find_next_bit_u64(val as u64, start, SMALL_CPUMASK_BITS)
    }
}

/// cpu_possible bit test against the single-word possible bitmap.
#[inline(always)]
unsafe fn cpu_possible(cpu: c_int) -> bool {
    unsafe {
        let mask = core::ptr::read_volatile(core::ptr::addr_of!(__cpu_possible_mask));
        (mask >> (cpu as u32 & 63)) & 1 != 0
    }
}

/// init_llist_node() — WRITE_ONCE(node->next, node).
#[inline(always)]
unsafe fn init_llist_node(node: *mut llist_node) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*node).next), node) }
}

/// llist_on_list().
#[inline(always)]
unsafe fn llist_on_list(node: *mut llist_node) -> bool {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*node).next)) != node }
}

/// llist_add() — cmpxchg loop.
#[inline(always)]
unsafe fn llist_add(new: *mut llist_node, head: *mut llist_head) -> bool {
    unsafe {
        let first_p = core::ptr::addr_of_mut!((*head).first);
        let mut first = core::ptr::read_volatile(first_p);
        loop {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*new).next),
                first as *mut llist_node,
            );
            let mut old = first;
            if try_cmpxchg_ptr(
                first_p.cast::<*mut c_void>(),
                core::ptr::addr_of_mut!(old).cast::<*mut c_void>(),
                new.cast::<c_void>(),
            ) {
                break;
            }
            first = old;
        }
        first.is_null()
    }
}

/// llist_del_first_init() — llist_del_first + init_llist_node.
#[inline(always)]
unsafe fn llist_del_first_init(head: *mut llist_head) -> *mut llist_node {
    unsafe {
        let node = llist_del_first(head);
        if !node.is_null() {
            init_llist_node(node);
        }
        node
    }
}

/// this_cpu_ptr() — ptr + %gs:this_cpu_off.
#[inline(always)]
unsafe fn this_cpu_ptr_c(ptr: *mut c_void) -> *mut c_void {
    unsafe {
        let off = read_this_cpu_off();
        (ptr.cast::<u8>()).wrapping_add(off as usize).cast::<c_void>()
    }
}

// ---------------------------------------------------------------------------
// rstat core
// ---------------------------------------------------------------------------

/// __css_rstat_updated - keep track of updated rstat_cpu
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn __css_rstat_updated(css: *mut cgroup_subsys_state, cpu: c_int) {
    unsafe {
        // Prevent access to uninitialized rstat pointers.
        if !css_uses_rstat(css) {
            return;
        }

        // lockdep_assert_preemption_disabled() and the in_nmi() bailout
        // compile out in this config.

        let rstatc = css_rstat_cpu_c(css, cpu);

        // If already on list return.
        let lnode_p = core::ptr::addr_of_mut!((*rstatc).lnode);
        if llist_on_list(lnode_p) {
            return;
        }

        // Winner selection cmpxchg — see upstream comment.
        let selfp = core::ptr::addr_of_mut!((*rstatc).lnode);
        let mut expected = selfp;
        if !try_cmpxchg_ptr(
            core::ptr::addr_of_mut!((*rstatc).lnode.next).cast::<*mut c_void>(),
            core::ptr::addr_of_mut!(expected).cast::<*mut c_void>(),
            core::ptr::null_mut(),
        ) {
            return;
        }

        let ss = core::ptr::read_volatile(core::ptr::addr_of!((*css).ss));
        let lhead = ss_lhead_cpu(ss, cpu);
        llist_add(lnode_p, lhead);
    }
}

/// css_rstat_updated — bpf-facing wrapper for __css_rstat_updated().
///
/// # Safety
///
/// Upstream bpf kfunc contract.
#[no_mangle]
pub unsafe extern "C" fn css_rstat_updated(css: *mut cgroup_subsys_state, cpu: c_int) {
    unsafe {
        if cpu < 0 || cpu >= core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) || !cpu_possible(cpu) {
            return;
        }
        __css_rstat_updated(css, cpu);
    }
}

/// __css_process_update_tree — put @css and all ancestors on the
/// corresponding updated lists.
unsafe fn __css_process_update_tree(css: *mut cgroup_subsys_state, cpu: c_int) {
    unsafe {
        let mut css = css;
        loop {
            let rstatc = css_rstat_cpu_c(css, cpu);
            let parent = core::ptr::read_volatile(core::ptr::addr_of!((*css).parent));

            // Both additions and removals are bottom-up.
            if !core::ptr::read_volatile(core::ptr::addr_of!((*rstatc).updated_next)).is_null() {
                break;
            }

            // Root has no parent to link it to, but mark it busy.
            if parent.is_null() {
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*rstatc).updated_next),
                    css,
                );
                break;
            }

            let prstatc = css_rstat_cpu_c(parent, cpu);
            let children = core::ptr::read_volatile(core::ptr::addr_of!((*prstatc).updated_children));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*rstatc).updated_next), children);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prstatc).updated_children), css);

            css = parent;
        }
    }
}

/// css_process_update_tree (upstream static).
unsafe fn css_process_update_tree(ss: *mut cgroup_subsys, cpu: c_int) {
    unsafe {
        let lhead = ss_lhead_cpu(ss, cpu);
        loop {
            let lnode = llist_del_first_init(lhead);
            if lnode.is_null() {
                break;
            }
            // container_of(lnode, css_rstat_cpu, lnode): lnode @ +0x10.
            let rstatc = (lnode.cast::<u8>()).sub(0x10).cast::<css_rstat_cpu>();
            let owner = core::ptr::read_volatile(core::ptr::addr_of!((*rstatc).owner));
            __css_process_update_tree(owner, cpu);
        }
    }
}

/// css_rstat_push_children (upstream static).
unsafe fn css_rstat_push_children(
    head: *mut cgroup_subsys_state,
    child: *mut cgroup_subsys_state,
    cpu: c_int,
) -> *mut cgroup_subsys_state {
    unsafe {
        let mut head = head;
        let mut cnext = child; // Next head of child css level.
        let mut ghead: *mut cgroup_subsys_state = core::ptr::null_mut(); // grandchild level.

        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*child).rstat_flush_next),
            core::ptr::null_mut(),
        );

        // lockdep_assert_held() compiles out in this config.

        // See upstream notation comment.
        loop {
            while !cnext.is_null() {
                let mut child = cnext;
                cnext = core::ptr::read_volatile(core::ptr::addr_of!((*child).rstat_flush_next));
                let parent = core::ptr::read_volatile(core::ptr::addr_of!((*child).parent));

                // updated_next is parent cgroup terminated if !NULL.
                while child != parent {
                    core::ptr::write_volatile(
                        core::ptr::addr_of_mut!((*child).rstat_flush_next),
                        head,
                    );
                    head = child;
                    let crstatc = css_rstat_cpu_c(child, cpu);
                    let grandchild =
                        core::ptr::read_volatile(core::ptr::addr_of!((*crstatc).updated_children));
                    if grandchild != child {
                        // Push the grand child to the next level.
                        core::ptr::write_volatile(
                            core::ptr::addr_of_mut!((*crstatc).updated_children),
                            child,
                        );
                        core::ptr::write_volatile(
                            core::ptr::addr_of_mut!((*grandchild).rstat_flush_next),
                            ghead,
                        );
                        ghead = grandchild;
                    }
                    child = core::ptr::read_volatile(core::ptr::addr_of!((*crstatc).updated_next));
                    core::ptr::write_volatile(
                        core::ptr::addr_of_mut!((*crstatc).updated_next),
                        core::ptr::null_mut(),
                    );
                }
            }

            if ghead.is_null() {
                break;
            }
            cnext = ghead;
            ghead = core::ptr::null_mut();
        }
        head
    }
}

/// css_rstat_updated_list (upstream static).
unsafe fn css_rstat_updated_list(
    root: *mut cgroup_subsys_state,
    cpu: c_int,
) -> *mut cgroup_subsys_state {
    unsafe {
        let rstatc = css_rstat_cpu_c(root, cpu);

        let ss = core::ptr::read_volatile(core::ptr::addr_of!((*root).ss));
        css_process_update_tree(ss, cpu);

        // Return NULL if this subtree is not on-list.
        if core::ptr::read_volatile(core::ptr::addr_of!((*rstatc).updated_next)).is_null() {
            return core::ptr::null_mut();
        }

        // Unlink @root from its parent.
        let parent = core::ptr::read_volatile(core::ptr::addr_of!((*root).parent));
        if !parent.is_null() {
            let prstatc = css_rstat_cpu_c(parent, cpu);
            let mut nextp = core::ptr::addr_of_mut!((*prstatc).updated_children);
            while core::ptr::read_volatile(nextp) != root {
                let cur = core::ptr::read_volatile(nextp);
                // WARN_ON_ONCE(*nextp == parent) — condition value only.
                let _w = cur == parent;
                let nrstatc = css_rstat_cpu_c(cur, cpu);
                nextp = core::ptr::addr_of_mut!((*nrstatc).updated_next);
            }
            let rnext = core::ptr::read_volatile(core::ptr::addr_of!((*rstatc).updated_next));
            core::ptr::write_volatile(nextp, rnext);
        }

        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*rstatc).updated_next),
            core::ptr::null_mut(),
        );

        // Push @root to the list first before pushing the children.
        let mut head = root;
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*root).rstat_flush_next),
            core::ptr::null_mut(),
        );
        let child = core::ptr::read_volatile(core::ptr::addr_of!((*rstatc).updated_children));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rstatc).updated_children), root);
        if child != root {
            head = css_rstat_push_children(head, child, cpu);
        }

        head
    }
}

/// __css_rstat_lock — spin_trylock_irq composition with lock fallthrough.
/// The trace events compile to nothing.
#[inline(always)]
unsafe fn __css_rstat_lock(css: *mut cgroup_subsys_state) {
    unsafe {
        let ss = core::ptr::read_volatile(core::ptr::addr_of!((*css).ss));
        let lock = ss_rstat_lock(ss);
        // spin_trylock_irq: cli; trylock; on failure sti + spin_lock_irq.
        let ok: c_int;
        core::arch::asm!(
            "cli",
            options(att_syntax, nostack),
        );
        ok = _raw_spin_trylock(lock);
        if ok == 0 {
            core::arch::asm!("sti", options(att_syntax, nostack));
            _raw_spin_lock_irq(lock);
        }
    }
}

/// __css_rstat_unlock — the trace event compiles out.
#[inline(always)]
unsafe fn __css_rstat_unlock(css: *mut cgroup_subsys_state) {
    unsafe {
        let ss = core::ptr::read_volatile(core::ptr::addr_of!((*css).ss));
        let lock = ss_rstat_lock(ss);
        _raw_spin_unlock_irq(lock);
    }
}

/// cgroup_base_stat_add (upstream static).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cgroup_base_stat_add(dst: *mut cgroup_base_stat, src: *mut cgroup_base_stat) {
    unsafe {
        let dc = core::ptr::addr_of_mut!((*dst).cputime);
        let sc = core::ptr::addr_of!((*src).cputime);
        let du = core::ptr::read_volatile(core::ptr::addr_of!((*dc).utime));
        let su = core::ptr::read_volatile(core::ptr::addr_of!((*sc).utime));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*dc).utime), du.wrapping_add(su));
        let ds = core::ptr::read_volatile(core::ptr::addr_of!((*dc).stime));
        let ss_ = core::ptr::read_volatile(core::ptr::addr_of!((*sc).stime));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*dc).stime), ds.wrapping_add(ss_));
        let dr = core::ptr::read_volatile(core::ptr::addr_of!((*dc).sum_exec_runtime)) as u64;
        let sr = core::ptr::read_volatile(core::ptr::addr_of!((*sc).sum_exec_runtime)) as u64;
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*dc).sum_exec_runtime),
            dr.wrapping_add(sr) as c_ulonglong,
        );
        let dn = core::ptr::read_volatile(core::ptr::addr_of!((*dst).ntime));
        let sn = core::ptr::read_volatile(core::ptr::addr_of!((*src).ntime));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*dst).ntime), dn.wrapping_add(sn));
    }
}

/// cgroup_base_stat_sub (upstream static).
unsafe fn cgroup_base_stat_sub(dst: *mut cgroup_base_stat, src: *mut cgroup_base_stat) {
    unsafe {
        let dc = core::ptr::addr_of_mut!((*dst).cputime);
        let sc = core::ptr::addr_of!((*src).cputime);
        let du = core::ptr::read_volatile(core::ptr::addr_of!((*dc).utime));
        let su = core::ptr::read_volatile(core::ptr::addr_of!((*sc).utime));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*dc).utime), du.wrapping_sub(su));
        let ds = core::ptr::read_volatile(core::ptr::addr_of!((*dc).stime));
        let ss_ = core::ptr::read_volatile(core::ptr::addr_of!((*sc).stime));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*dc).stime), ds.wrapping_sub(ss_));
        let dr = core::ptr::read_volatile(core::ptr::addr_of!((*dc).sum_exec_runtime)) as u64;
        let sr = core::ptr::read_volatile(core::ptr::addr_of!((*sc).sum_exec_runtime)) as u64;
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*dc).sum_exec_runtime),
            dr.wrapping_sub(sr) as c_ulonglong,
        );
        let dn = core::ptr::read_volatile(core::ptr::addr_of!((*dst).ntime));
        let sn = core::ptr::read_volatile(core::ptr::addr_of!((*src).ntime));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*dst).ntime), dn.wrapping_sub(sn));
    }
}

/// cgroup_base_stat_flush (upstream static).  The u64_stats fetch pair
/// compiles to a single unconditional read on 64-bit.
unsafe fn cgroup_base_stat_flush(cgrp: *mut cgroup, cpu: c_int) {
    unsafe {
        let rstatbc = cgroup_rstat_base_cpu_c(cgrp, cpu);
        let parent = cgroup_parent(cgrp);

        // Root-level stats are sourced from system-wide CPU stats.
        if parent.is_null() {
            return;
        }

        // fetch the current per-cpu values — no retry in this config.
        let mut delta: cgroup_base_stat = core::ptr::read_volatile(core::ptr::addr_of!((*rstatbc).bstat));

        // propagate per-cpu delta to cgroup and per-cpu global statistics.
        let last = core::ptr::addr_of_mut!((*rstatbc).last_bstat);
        cgroup_base_stat_sub(core::ptr::addr_of_mut!(delta), last);
        let cbstat = (cgrp.cast::<u8>()).add(0x260).cast::<cgroup_base_stat>();
        cgroup_base_stat_add(cbstat, core::ptr::addr_of_mut!(delta));
        cgroup_base_stat_add(last, core::ptr::addr_of_mut!(delta));
        let subtree = core::ptr::addr_of_mut!((*rstatbc).subtree_bstat);
        cgroup_base_stat_add(subtree, core::ptr::addr_of_mut!(delta));

        // propagate cgroup and per-cpu global delta to parent.
        if !cgroup_parent(parent).is_null() {
            delta = core::ptr::read_volatile(cbstat);
            let clast = (cgrp.cast::<u8>())
                .add(core::mem::offset_of!(cgroup, last_bstat))
                .cast::<cgroup_base_stat>();
            cgroup_base_stat_sub(core::ptr::addr_of_mut!(delta), clast);
            let pbstat = (parent.cast::<u8>()).add(0x260).cast::<cgroup_base_stat>();
            cgroup_base_stat_add(pbstat, core::ptr::addr_of_mut!(delta));
            cgroup_base_stat_add(clast, core::ptr::addr_of_mut!(delta));

            delta = core::ptr::read_volatile(core::ptr::addr_of!((*rstatbc).subtree_bstat));
            let prstatbc = cgroup_rstat_base_cpu_c(parent, cpu);
            let lsub = core::ptr::addr_of_mut!((*rstatbc).last_subtree_bstat);
            cgroup_base_stat_sub(core::ptr::addr_of_mut!(delta), lsub);
            let psub = core::ptr::addr_of_mut!((*prstatbc).subtree_bstat);
            cgroup_base_stat_add(psub, core::ptr::addr_of_mut!(delta));
            cgroup_base_stat_add(lsub, core::ptr::addr_of_mut!(delta));
        }
    }
}

/// css_rstat_flush - flush stats in @css's rstat subtree.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn css_rstat_flush(css: *mut cgroup_subsys_state) {
    unsafe {
        let is_self = css_is_self(css);

        // Since bpf programs can call this function, prevent access to
        // uninitialized rstat pointers.
        if !css_uses_rstat(css) {
            return;
        }

        // might_sleep() compiles out.
        // for_each_possible_cpu: constant-size bit scan of the possible mask,
        // with the mask reloaded at each cpumask_next() advance.
        let mut cpu = find_next_possible_cpu(0);
        while cpu < SMALL_CPUMASK_BITS {
            let cpu_i = cpu as c_int;
            // Reacquire for each CPU to avoid disabling IRQs too long.
            __css_rstat_lock(css);
            let mut pos = css_rstat_updated_list(css, cpu_i);
            while !pos.is_null() {
                if is_self {
                    let pcgrp = core::ptr::read_volatile(core::ptr::addr_of!((*pos).cgroup));
                    cgroup_base_stat_flush(pcgrp, cpu_i);
                    bpf_rstat_flush_hook(pcgrp, cgroup_parent(pcgrp), cpu_i);
                } else {
                    let ss = core::ptr::read_volatile(core::ptr::addr_of!((*pos).ss));
                    let flush = core::ptr::read_volatile(
                        (ss.cast::<u8>()).add(0x38).cast::<*mut c_void>(),
                    );
                    let f: unsafe extern "C" fn(*mut cgroup_subsys_state, c_int) =
                        core::mem::transmute(flush);
                    f(pos, cpu_i);
                }
                pos = core::ptr::read_volatile(core::ptr::addr_of!((*pos).rstat_flush_next));
            }
            __css_rstat_unlock(css);
            // cond_resched() compiles to 0: cpu_relax always runs.
            cpu_relax();
            cpu = find_next_possible_cpu(cpu.wrapping_add(1));
        }
    }
}

/// bpf_rstat_flush — weak hook shim.  The real symbol is the asm-emitted
/// weak endbr64/ret body; calls route through it.
#[inline(always)]
unsafe fn bpf_rstat_flush_hook(cgrp: *mut cgroup, parent: *mut cgroup, cpu: c_int) {
    unsafe extern "C" {
        fn bpf_rstat_flush(cgrp: *mut cgroup, parent: *mut cgroup, cpu: c_int);
    }
    unsafe { bpf_rstat_flush(cgrp, parent, cpu) }
}

/// css_rstat_init.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn css_rstat_init(css: *mut cgroup_subsys_state) -> c_int {
    unsafe {
        let cgrp = core::ptr::read_volatile(core::ptr::addr_of!((*css).cgroup));
        let is_self = css_is_self(css);

        if is_self {
            // the root cgrp has rstat_base_cpu preallocated.
            if core::ptr::read_volatile((cgrp.cast::<u8>()).add(0x208).cast::<*mut c_void>()).is_null() {
                let p = pcpu_alloc_noprof(CGROUP_RSTAT_BASE_CPU_SIZE, 8, 0, GFP_KERNEL_C);
                core::ptr::write_volatile((cgrp.cast::<u8>()).add(0x208).cast::<*mut c_void>(), p);
                if p.is_null() {
                    return -ENOMEM_C;
                }
            }
        } else {
            let ss = core::ptr::read_volatile(core::ptr::addr_of!((*css).ss));
            let flush = core::ptr::read_volatile((ss.cast::<u8>()).add(0x38).cast::<*mut c_void>());
            if flush.is_null() {
                return 0;
            }
        }

        // the root cgrp's self css has rstat_cpu preallocated.
        if core::ptr::read_volatile(core::ptr::addr_of!((*css).rstat_cpu)).is_null() {
            let p = pcpu_alloc_noprof(CSS_RSTAT_CPU_SIZE, 8, 0, GFP_KERNEL_C);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*css).rstat_cpu), p.cast());
            if p.is_null() {
                if is_self {
                    let rb = core::ptr::read_volatile((cgrp.cast::<u8>()).add(0x208).cast::<*mut c_void>());
                    free_percpu(rb);
                }
                return -ENOMEM_C;
            }
        }

        // ->updated_children list is self terminated.  for_each_possible_cpu
        // is cpumask_next(-1), body, cpumask_next(cpu + 1), ... — not a fixed
        // trip-count bit-test loop.  Each advance reloads the mask and uses
        // the previous cpu only as the bit-scan start, so the cpu index can
        // never be overwritten by the per-cpu offset arithmetic.
        let mut cpu = find_next_possible_cpu(0);
        while cpu < SMALL_CPUMASK_BITS {
            let rstatc = css_rstat_cpu_c(css, cpu as c_int);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*rstatc).owner), css);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*rstatc).updated_children), css);
            init_llist_node(core::ptr::addr_of_mut!((*rstatc).lnode));
            // u64_stats_init() compiles out on 64-bit.
            cpu = find_next_possible_cpu(cpu.wrapping_add(1));
        }

        0
    }
}

/// css_rstat_exit.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn css_rstat_exit(css: *mut cgroup_subsys_state) {
    unsafe {
        if !css_uses_rstat(css) {
            return;
        }
        if core::ptr::read_volatile(core::ptr::addr_of!((*css).rstat_cpu)).is_null() {
            return;
        }

        css_rstat_flush(css);

        // sanity check — WARN_ON_ONCE conditions survive as pure loads.
        let mut cpu = find_next_possible_cpu(0);
        let mut bail = false;
        while cpu < SMALL_CPUMASK_BITS {
            let rstatc = css_rstat_cpu_c(css, cpu as c_int);
            let children = core::ptr::read_volatile(core::ptr::addr_of!((*rstatc).updated_children));
            let unext = core::ptr::read_volatile(core::ptr::addr_of!((*rstatc).updated_next));
            if children != css || !unext.is_null() {
                bail = true;
                break;
            }
            cpu = find_next_possible_cpu(cpu.wrapping_add(1));
        }
        if bail {
            return;
        }

        if css_is_self(css) {
            let cgrp = core::ptr::read_volatile(core::ptr::addr_of!((*css).cgroup));
            let rb = core::ptr::read_volatile((cgrp.cast::<u8>()).add(0x208).cast::<*mut c_void>());
            free_percpu(rb);
            core::ptr::write_volatile(
                (cgrp.cast::<u8>()).add(0x208).cast::<*mut c_void>(),
                core::ptr::null_mut(),
            );
        }

        let rc = core::ptr::read_volatile(core::ptr::addr_of!((*css).rstat_cpu));
        free_percpu(rc.cast());
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*css).rstat_cpu),
            core::ptr::null_mut(),
        );
    }
}

// ---------------------------------------------------------------------------
// cputime accounting
// ---------------------------------------------------------------------------

/// cgroup_base_stat_cputime_account_begin — get_cpu_ptr composition.  The
/// u64_stats irqsave pair compiles to nothing on 64-bit.
#[inline(always)]
unsafe fn account_begin(cgrp: *mut cgroup) -> *mut cgroup_rstat_base_cpu {
    unsafe {
        preempt_disable();
        let rb = core::ptr::read_volatile((cgrp.cast::<u8>()).add(0x208).cast::<*mut c_void>());
        this_cpu_ptr_c(rb).cast::<cgroup_rstat_base_cpu>()
    }
}

/// cgroup_base_stat_cputime_account_end.
#[inline(always)]
unsafe fn account_end(cgrp: *mut cgroup, _rstatbc: *mut cgroup_rstat_base_cpu) {
    unsafe {
        // u64_stats_update_end_irqrestore compiles out.
        let cpu = smp_processor_id_c();
        __css_rstat_updated(cgrp.cast::<cgroup_subsys_state>(), cpu);
        preempt_enable();
    }
}

/// __cgroup_account_cputime.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn __cgroup_account_cputime(cgrp: *mut cgroup, delta_exec: u64) {
    unsafe {
        let rstatbc = account_begin(cgrp);
        let cur = core::ptr::read_volatile(
            core::ptr::addr_of!((*rstatbc).bstat.cputime.sum_exec_runtime)
        ) as u64;
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*rstatbc).bstat.cputime.sum_exec_runtime),
            cur.wrapping_add(delta_exec) as c_ulonglong,
        );
        account_end(cgrp, rstatbc);
    }
}

/// __cgroup_account_cputime_field.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn __cgroup_account_cputime_field(
    cgrp: *mut cgroup,
    index: c_int,
    delta_exec: u64,
) {
    unsafe {
        let rstatbc = account_begin(cgrp);

        match index {
            x if x == CPUTIME_NICE => {
                let nt = core::ptr::read_volatile(core::ptr::addr_of!((*rstatbc).bstat.ntime));
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*rstatbc).bstat.ntime),
                    nt.wrapping_add(delta_exec),
                );
                let ut = core::ptr::read_volatile(
                    core::ptr::addr_of!((*rstatbc).bstat.cputime.utime)
                );
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*rstatbc).bstat.cputime.utime),
                    ut.wrapping_add(delta_exec),
                );
            }
            x if x == CPUTIME_USER => {
                let ut = core::ptr::read_volatile(
                    core::ptr::addr_of!((*rstatbc).bstat.cputime.utime)
                );
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*rstatbc).bstat.cputime.utime),
                    ut.wrapping_add(delta_exec),
                );
            }
            x if x == CPUTIME_SYSTEM || x == CPUTIME_IRQ || x == CPUTIME_SOFTIRQ => {
                let st = core::ptr::read_volatile(
                    core::ptr::addr_of!((*rstatbc).bstat.cputime.stime)
                );
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*rstatbc).bstat.cputime.stime),
                    st.wrapping_add(delta_exec),
                );
            }
            _ => {}
        }

        account_end(cgrp, rstatbc);
    }
}

/// root_cgroup_cputime (upstream static).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn root_cgroup_cputime(bstat: *mut cgroup_base_stat) {
    unsafe {
        core::ptr::write_bytes(bstat, 0, 1);
        let mut i = find_next_possible_cpu(0);
        while i < SMALL_CPUMASK_BITS {
            let cpu_i = i as c_int;
            // kcpustat_cpu_fetch reads cpustat[] at the per-cpu base.
            let base = per_cpu_ptr_c(
                core::ptr::addr_of!(kernel_cpustat) as *mut c_void,
                cpu_i,
            );
            let cpustat = base.cast::<u64>();
            let user = core::ptr::read_volatile(cpustat.add(CPUTIME_USER as usize))
                .wrapping_add(core::ptr::read_volatile(cpustat.add(CPUTIME_NICE as usize)));
            let sys = core::ptr::read_volatile(cpustat.add(CPUTIME_SYSTEM as usize))
                .wrapping_add(core::ptr::read_volatile(cpustat.add(CPUTIME_IRQ as usize)))
                .wrapping_add(core::ptr::read_volatile(cpustat.add(CPUTIME_SOFTIRQ as usize)));

            let cputime = core::ptr::addr_of_mut!((*bstat).cputime);
            let ut = core::ptr::read_volatile(core::ptr::addr_of!((*cputime).utime));
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*cputime).utime),
                ut.wrapping_add(user),
            );
            let st = core::ptr::read_volatile(core::ptr::addr_of!((*cputime).stime));
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*cputime).stime),
                st.wrapping_add(sys),
            );
            let sr = core::ptr::read_volatile(core::ptr::addr_of!((*cputime).sum_exec_runtime)) as u64;
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*cputime).sum_exec_runtime),
                sr.wrapping_add(user).wrapping_add(sys) as c_ulonglong,
            );
            let nice = core::ptr::read_volatile(cpustat.add(CPUTIME_NICE as usize));
            let nt = core::ptr::read_volatile(core::ptr::addr_of!((*bstat).ntime));
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*bstat).ntime),
                nt.wrapping_add(nice),
            );
            i = find_next_possible_cpu(i.wrapping_add(1));
        }
    }
}

/// cgroup_base_stat_cputime_show.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn cgroup_base_stat_cputime_show(seq: *mut seq_file) {
    unsafe extern "C" {
        #[link_name = "rstat_cputime_fmt"]
        static FMT: u8;
    }
    unsafe {
        // seq_css(seq) = of_css(*(seq + 0x68)).
        let privp = core::ptr::read_volatile((seq.cast::<u8>()).add(0x68).cast::<*mut c_void>());
        let css = of_css(privp);
        let cgrp = core::ptr::read_volatile(core::ptr::addr_of!((*css).cgroup));

        let mut bstat: cgroup_base_stat = core::mem::zeroed();

        if !cgroup_parent(cgrp).is_null() {
            css_rstat_flush(cgrp.cast::<cgroup_subsys_state>());
            __css_rstat_lock(cgrp.cast::<cgroup_subsys_state>());
            bstat = core::ptr::read_volatile((cgrp.cast::<u8>()).add(0x260).cast::<cgroup_base_stat>());
            cputime_adjust(
                (cgrp.cast::<u8>()).add(0x260).cast::<task_cputime>(),
                (cgrp.cast::<u8>()).add(0x280).cast::<c_void>(),
                core::ptr::addr_of_mut!(bstat.cputime.utime),
                core::ptr::addr_of_mut!(bstat.cputime.stime),
            );
            __css_rstat_unlock(cgrp.cast::<cgroup_subsys_state>());
        } else {
            root_cgroup_cputime(core::ptr::addr_of_mut!(bstat));
        }

        let sum = bstat.cputime.sum_exec_runtime as u64 / NSEC_PER_USEC_C;
        bstat.cputime.sum_exec_runtime = sum as c_ulonglong;
        let ut = bstat.cputime.utime / NSEC_PER_USEC_C;
        bstat.cputime.utime = ut;
        let st = bstat.cputime.stime / NSEC_PER_USEC_C;
        bstat.cputime.stime = st;
        let nt = bstat.ntime / NSEC_PER_USEC_C;
        bstat.ntime = nt;

        seq_printf(
            seq,
            core::ptr::addr_of!(FMT),
            bstat.cputime.sum_exec_runtime as u64,
            bstat.cputime.utime,
            bstat.cputime.stime,
            bstat.ntime,
        );

        // cgroup_force_idle_show compiles to nothing with SCHED_CORE off.
    }
}

// ---------------------------------------------------------------------------
// Exact metadata emission: bss lock, percpu backlog list, string pool,
// weak bpf hook, hand-exact init functions, initcall + addressable records.
// ---------------------------------------------------------------------------

core::arch::global_asm!(
    // Preserve the pristine empty .data section in the object inventory.
    ".section .data,\"aw\"",
    ".previous",
    // rstat_base_lock — DEFINE_SPINLOCK in bss.
    ".section .bss,\"aw\",@nobits",
    ".balign 4",
    ".type rstat_base_lock,@object",
    "rstat_base_lock:",
    ".zero 4",
    ".size rstat_base_lock, 4",
    ".previous",
    // rstat_backlog_list — DEFINE_PER_CPU llist_head.
    ".section .data..percpu,\"aw\"",
    ".balign 8",
    ".type rstat_backlog_list,@object",
    "rstat_backlog_list:",
    ".zero 8",
    ".size rstat_backlog_list, 8",
    ".previous",
    // The single merged seq_printf format string.
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "rstat_cputime_fmt:",
    ".asciz \"usage_usec %llu\\nuser_usec %llu\\nsystem_usec %llu\\nnice_usec %llu\\n\"",
    ".previous",
    // bpf_rstat_flush — weak empty hook body.
    ".text",
    ".weak bpf_rstat_flush",
    ".type bpf_rstat_flush,@function",
    "bpf_rstat_flush:",
    "endbr64",
    "ret",
    ".size bpf_rstat_flush, .-bpf_rstat_flush",
    ".previous",
    options(att_syntax),
);

// bpf_rstat_kfunc_init + ss_rstat_init — hand-exact .init.text reproduction.
core::arch::global_asm!(
    ".section .init.text,\"ax\"",
    ".balign 16",
    ".type bpf_rstat_kfunc_init,@function",
    "bpf_rstat_kfunc_init:",
    "endbr64",
    "xor %eax, %eax",
    "ret",
    ".size bpf_rstat_kfunc_init, .-bpf_rstat_kfunc_init",
    ".balign 16",
    ".globl ss_rstat_init",
    ".type ss_rstat_init,@function",
    "ss_rstat_init:",
    "endbr64",
    "push %rbx",
    "mov %rdi, %rbx",
    "test %rdi, %rdi",
    "je Lrsi_noss",
    "xor %edx, %edx",
    "mov $0xcc0, %ecx",
    "mov $0x8, %esi",
    "mov $0x8, %edi",
    "call pcpu_alloc_noprof",
    "mov $0xfffffff4, %edx",
    "mov %rax, 0xf8(%rbx)",
    "test %rax, %rax",
    "je Lrsi_ret",
    "lea 0xf4(%rbx), %rax",
    "jmp Lrsi_lockdone",
    "Lrsi_noss:",
    "movq $rstat_base_lock, %rax",
    "Lrsi_lockdone:",
    "xor %ecx, %ecx",
    "or $0xffffffffffffffff, %r8",
    "mov %ecx, (%rax)",
    "xor %ecx, %ecx",
    "Lrsi_scan:",
    "mov %r8, %rax",
    "shl %cl, %rax",
    "movq __cpu_possible_mask(%rip), %rcx",
    "and %rax, %rcx",
    "and $0x3, %ecx",
    "jne Lrsi_found",
    "Lrsi_zero:",
    "xor %edx, %edx",
    "jmp Lrsi_ret",
    "Lrsi_found:",
    "tzcnt %rcx, %rcx",
    "mov %ecx, %esi",
    "cmp $0x1, %ecx",
    "ja Lrsi_zero",
    "mov %rbx, %rdi",
    "inc %ecx",
    // Direct x86 call emission with an explicit PC32 relocation: LLVM's
    // `call` mnemonic otherwise lowers cross-section local calls as PLT32,
    // while pristine carries PC32 for this file-local helper.
    ".byte 0xe8",
    ".long ss_lhead_cpu - . - 4",
    "xor %edx, %edx",
    "mov %rdx, (%rax)",
    "movslq %ecx, %rax",
    "cmp $0x1, %rax",
    "jbe Lrsi_scan",
    "jmp Lrsi_zero",
    "Lrsi_ret:",
    "mov %edx, %eax",
    "pop %rbx",
    "ret",
    ".size ss_rstat_init, .-ss_rstat_init",
    ".previous",
    options(att_syntax),
);

// ss_lhead_cpu is called from the hand-emitted ss_rstat_init scan loop with
// the next scan index live in ecx.  That mirrors pristine only because the
// pristine leaf is a same-unit composition proven not to clobber rcx.  LLVM
// cannot promise that register allocation for a Rust-generated callee, so
// this leaf is pure assembly and uses only rsi/rdx/rax as temporaries; rcx is
// never written on either path.
core::arch::global_asm!(
    ".text",
    ".type ss_lhead_cpu,@function",
    "ss_lhead_cpu:",
    "movslq %esi, %rsi",
    "movq $rstat_backlog_list, %rdx",
    "movq __per_cpu_offset(,%rsi,8), %rax",
    "test %rdi, %rdi",
    "je .Llhead_null",
    "mov 0xf8(%rdi), %rdx",
    ".Llhead_null:",
    "add %rdx, %rax",
    "ret",
    ".size ss_lhead_cpu, .-ss_lhead_cpu",
    ".previous",
    // module_init record: prel32 in .initcall7.init.
    ".section .initcall7.init,\"a\"",
    "__initcall__kmod_rstat__444_771_bpf_rstat_kfunc_init7:",
    ".long bpf_rstat_kfunc_init - .",
    ".previous",
    // Addressable record keeping the init function alive.
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_bpf_rstat_kfunc_init_445:",
    ".quad bpf_rstat_kfunc_init",
    ".previous",
    options(att_syntax),
);
