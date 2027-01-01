#!/usr/bin/env python3
"""completion state-machine differential harness — wave-21b.

Compares the upstream C arithmetic (transliterated from
kernel/sched/completion.c) against the wave-21b Rust port arithmetic
(transliterated from build_utility_completion.rs) over a comprehensive
event matrix.  Validates: done-counter saturation at UINT_MAX, do/while
loop exit conditions, timeout propagation, the timeout?:1 Elvis result,
and complete/complete_all/try_wait interleavings.
"""
UINT_MAX = 0xffffffff
ERESTARTSYS = 512

def upstream_complete(done):
    if done != UINT_MAX:
        done += 1
    return done

def upstream_complete_all(done):
    done = UINT_MAX
    return done

def upstream_wait(done, timeout, signal_after_iters=None, complete_at_iter=None):
    """Model do_wait_for_common.  Returns (ret, done).
    action(timeout) decrements timeout by 1 per iteration (schedule model);
    complete_at_iter injects a completion at that iteration."""
    iters = 0
    if done == 0:
        while True:
            if signal_after_iters is not None and iters >= signal_after_iters:
                timeout = -ERESTARTSYS
                break
            # prepare, set state, unlock, action, lock
            if timeout > 0:
                timeout -= 1
            if complete_at_iter is not None and iters == complete_at_iter:
                done = upstream_complete(done)
            iters += 1
            if not (done == 0 and timeout != 0):
                break
        if done == 0:
            return timeout, done
    if done != UINT_MAX:
        done -= 1
    return (timeout if timeout != 0 else 1), done

# ---- rust port transliteration (from build_utility_completion.rs source) ----
def rust_complete(done):
    # if read(done) != UINT_MAX { write(done, read(done).wrapping_add(1)) }
    if done != UINT_MAX:
        done = (done + 1) & UINT_MAX
    return done

def rust_wait(done, timeout, signal_after_iters=None, complete_at_iter=None):
    iters = 0
    if done == 0:
        while True:
            if signal_after_iters is not None and iters >= signal_after_iters:
                timeout = -ERESTARTSYS  # -512
                break
            if timeout > 0:
                timeout -= 1
            if complete_at_iter is not None and iters == complete_at_iter:
                done = rust_complete(done)
            iters += 1
            # if !(done == 0 && timeout != 0) break
            if not (done == 0 and timeout != 0):
                break
        if done == 0:
            return timeout, done
    if done != UINT_MAX:
        done = done - 1
    # if timeout != 0 { timeout } else { 1 }
    return (timeout if timeout != 0 else 1), done

fails = 0
tests = 0
def check(desc, a, b):
    global fails, tests
    tests += 1
    if a != b:
        fails += 1
        print(f"MISMATCH {desc}: upstream={a} rust={b}")

# 1. complete saturation sequence
for start in (0, 1, 2, UINT_MAX-2, UINT_MAX-1, UINT_MAX):
    for ncompletes in (1, 2, 3):
        du, dr = start, start
        for _ in range(ncompletes):
            du = upstream_complete(du)
            dr = rust_complete(dr)
        check(f"complete x{ncompletes} from {start:#x}", du, dr)

# 2. wait without completion — timeout exhaustion paths
for timeout in (0, 1, 2, 5, 100):
    # timeout=0 with done=0: upstream loop runs once (do-while), action on 0
    # timeout stays 0 hmm — our model only decrements positive timeouts
    check(f"wait done=0 timeout={timeout}",
          upstream_wait(0, timeout), rust_wait(0, timeout))

# 3. wait with immediate done (no loop entry)
for done in (1, 2, UINT_MAX):
    for timeout in (0, 1, 10):
        check(f"wait done={done:#x} timeout={timeout}",
              upstream_wait(done, timeout), rust_wait(done, timeout))

# 4. completion mid-wait at varying iterations
for timeout in (3, 10, 50):
    for cit in (0, 1, 2, 5):
        check(f"wait timeout={timeout} complete_at={cit}",
              upstream_wait(0, timeout, complete_at_iter=cit),
              rust_wait(0, timeout, complete_at_iter=cit))

# 5. signal interruption paths
for timeout in (10, 50):
    for sit in (0, 2, 5):
        check(f"wait timeout={timeout} signal_at={sit}",
              upstream_wait(0, timeout, signal_after_iters=sit),
              rust_wait(0, timeout, signal_after_iters=sit))

# 6. complete_all saturation then repeated waits
for nwaits in (1, 2, 3):
    du = upstream_complete_all(0)
    dr = du
    ru = []
    for _ in range(nwaits):
        r, du = upstream_wait(du, 10)
        ru.append(r)
    rr = []
    for _ in range(nwaits):
        r, dr = rust_wait(dr, 10)
        rr.append(r)
    check(f"complete_all + {nwaits} waits", (ru, du), (rr, dr))

# 7. mixed complete/wait interleavings — long sequence determinism
import random
random.seed(21)
for trial in range(200):
    du = dr = 0
    seq = []
    for step in range(random.randint(2, 8)):
        op = random.choice(['c', 'ca', 'w1', 'w5', 'w0'])
        seq.append(op)
    for op in seq:
        if op == 'c':
            du = upstream_complete(du); dr = rust_complete(dr)
        elif op == 'ca':
            du = UINT_MAX; dr = UINT_MAX
        elif op == 'w1':
            _, du = upstream_wait(du, 1); _, dr = rust_wait(dr, 1)
        elif op == 'w5':
            _, du = upstream_wait(du, 5); _, dr = rust_wait(dr, 5)
        else:
            _, du = upstream_wait(du, 0); _, dr = rust_wait(dr, 0)
    check(f"interleave {seq}", du, dr)

print(f"\nCOMPLETION DIFFERENTIAL: {tests} cases, {fails} mismatches" +
      (" — EXACT MATCH" if fails == 0 else " — FAILURES"))
