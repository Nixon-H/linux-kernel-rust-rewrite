#!/usr/bin/env python3
"""Audit handwritten x86-64 syscall pt_regs argument decode order.

The migration contains a small number of genuine-source syscall wrappers that
manually decode `struct pt_regs`.  Byte-exact transcription artifacts are out
of scope here: they carry upstream object behavior rather than handwritten
register-selection logic.  This audit is intentionally fail-closed for any new
native wrapper absent from the upstream-prototype table below, so adding a
wrapper requires an explicit audit-table entry rather than silent acceptance.

The check is lexical but effective for the defect class found on 2026-12-29:
syscall arguments must first be decoded in x86-64 order di,si,dx,r10,r8,r9.
It catches swaps such as clock_nanosleep's former dx/si reversal.  It is not a
proof of full syscall semantics; runtime syscall tests remain necessary.
"""

from __future__ import annotations

import os
import re
import sys
from pathlib import Path

# Upstream SYSCALL_DEFINE argument order for every currently handwritten
# native x86-64 wrapper.  Zero-argument syscalls use an empty tuple.  Keep this
# table synchronized with upstream prototypes when adding coverage.
EXPECTED = {
    "setns": ("di", "si"),
    "personality": ("di",),
    "time": ("di",),
    "stime": ("di",),
    "gettimeofday": ("di", "si"),
    "settimeofday": ("di", "si"),
    "adjtimex": ("di",),
    "clock_settime": ("di", "si"),
    "clock_gettime": ("di", "si"),
    "clock_getres": ("di", "si"),
    "clock_nanosleep": ("di", "si", "dx", "r10"),
    "listns": ("di", "si", "dx", "r10"),
    "mseal": ("di", "si", "dx"),
    "mlock": ("di", "si"),
    "mlock2": ("di", "si", "dx"),
    "munlock": ("di", "si"),
    "mlockall": ("di",),
    "munlockall": (),
    "msync": ("di", "si", "dx"),
}

FIELD_RE = re.compile(r"\(\s*\*\s*regs\s*\)\s*\.\s*(di|si|dx|r10|r8|r9)\b")
ADD_RE = re.compile(
    r"\(\s*regs\.cast::<u8>\s*\(\s*\)\s*\)\s*\.\s*add"
    r"\(\s*(0x[0-9a-fA-F]+|[0-9]+)\s*\)"
)
FN_RE = re.compile(r"\bfn\s+(__x64_sys_[A-Za-z0-9_]+)\s*\(")

# x86-64 struct pt_regs byte offsets, from arch/x86/include/asm/ptrace.h.
OFFSET_FIELD = {
    0x38: "r10",
    0x40: "r9",
    0x48: "r8",
    0x50: "ax",
    0x58: "cx",
    0x60: "dx",
    0x68: "si",
    0x70: "di",
}


def iter_rust_files(root: Path):
    base = root / "kernel-rust"
    for dirpath, dirnames, filenames in os.walk(base):
        # Keep the scan deterministic and avoid generated/hidden directories if
        # any appear locally.
        dirnames.sort()
        for filename in sorted(filenames):
            if filename.endswith(".rs"):
                yield Path(dirpath) / filename


def syscall_key(symbol: str) -> str:
    return symbol.removeprefix("__x64_sys_")


def observed_order(snippet: str) -> list[str]:
    """Return distinct argument-register references in lexical order.

    Two source forms exist in the handwritten population: typed pt_regs field
    reads (`(*regs).di`) and raw byte-offset transcriptions rooted at regs
    (`.add(0x70)`).
    Only the six syscall argument registers are reported.  The first occurrence
    order is the decode order for the current wrapper style.
    """
    events: list[tuple[int, str]] = []
    for match in FIELD_RE.finditer(snippet):
        events.append((match.start(), match.group(1)))
    for match in ADD_RE.finditer(snippet):
        token = match.group(1)
        offset = int(token, 16) if token.lower().startswith("0x") else int(token)
        field = OFFSET_FIELD.get(offset)
        if field in {"di", "si", "dx", "r10", "r8", "r9"}:
            events.append((match.start(), field))
    events.sort()

    result: list[str] = []
    for _pos, field in events:
        if field not in result:
            result.append(field)
    return result


def audit_file(path: Path, root: Path, text: str) -> tuple[list[str], list[str]]:
    lines: list[str] = []
    failures: list[str] = []
    rel = path.relative_to(root)

    for match in FN_RE.finditer(text):
        symbol = match.group(1)
        name = syscall_key(symbol)
        # Use the function body rather than a fixed byte window so short
        # wrappers do not bleed into the following function.  These artifacts
        # consistently close top-level functions with a brace in column zero;
        # nested blocks are indented.
        after = text[match.end() :]
        end_match = re.search(r"\n\}", after)
        snippet = after[: end_match.start()] if end_match else after[:1600]
        expected = EXPECTED.get(name)
        observed = observed_order(snippet)
        observed_text = ",".join(observed) if observed else "none"

        if expected is None:
            status = "UNKNOWN"
            failures.append(f"{rel}:{symbol}: no upstream audit-table entry")
        else:
            expected_text = ",".join(expected) if expected else "none"
            prefix = tuple(observed[: len(expected)])
            if prefix == expected:
                status = "PASS"
            else:
                status = "FAIL"
                failures.append(
                    f"{rel}:{symbol}: expected first decode order "
                    f"{expected_text}, observed {observed_text}"
                )
            lines.append(
                "SYSCALL_REG_AUDIT "
                f"file={rel} symbol={symbol} expected={expected_text} "
                f"observed={observed_text} status={status}"
            )
            continue

        expected_text = "unaudited"
        lines.append(
            "SYSCALL_REG_AUDIT "
            f"file={rel} symbol={symbol} expected={expected_text} "
            f"observed={observed_text} status={status}"
        )

    return lines, failures


def main() -> int:
    root = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parents[1]
    all_lines: list[str] = []
    failures: list[str] = []
    files_with_wrappers = 0
    symbols = 0

    for path in iter_rust_files(root):
        try:
            text_start = path.read_text(errors="replace")
        except OSError as exc:
            failures.append(f"{path}: read error: {exc}")
            continue
        if "__x64_sys_" not in text_start:
            continue
        lines, file_failures = audit_file(path, root, text_start)
        if lines:
            files_with_wrappers += 1
            symbols += len(lines)
            all_lines.extend(lines)
        failures.extend(file_failures)

    if not (root / "kernel-rust").is_dir():
        failures.append(f"{root}: kernel-rust directory is missing")
    if symbols == 0:
        failures.append(f"{root}: no handwritten __x64_sys_* definitions found; audit would be vacuous")

    for line in sorted(all_lines):
        print(line)
    failed = len(failures)
    passed = sum(" status=PASS" in line for line in all_lines)
    unknown = sum(" status=UNKNOWN" in line for line in all_lines)
    print(
        "SYSCALL_REG_AUDIT_SUMMARY "
        f"files={files_with_wrappers} symbols={symbols} pass={passed} "
        f"fail={failed - unknown} unknown={unknown} status={'PASS' if not failures else 'FAIL'}"
    )
    for failure in failures:
        print(f"SYSCALL_REG_AUDIT_FAILURE {failure}", file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
