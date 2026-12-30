#!/usr/bin/env python3
"""Reconstruct and audit the current verified Linux 7.3.7 Rust baseline.

The historical patch series is evidence-bearing but not a clean quilt series:
eight patches have overlapping insertion anchors.  This tool makes that reality
explicit instead of hiding it.  It applies the series, preserves every reject
per patch, copies the canonical artifacts and any declared artifact component
files recorded in the manifest over their integrated paths, applies the small
deterministic integration repairs required by the rejected anchors, and then
verifies the resulting tree byte-for-byte against the validated manifest.

It is intentionally a reconstruction auditor, not a migration generator.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
from typing import Any

EXPECTED_PATCH_FAILURES = [
    "0107-min-heap-rust.patch",
    "0109-int-log-int-pow-memregion-rust.patch",
    "0110-nh-chacha-block-rust.patch",
    "0111-crypto-utils-memneq-chacha-rust.patch",
    "0114-polynomial-kunit-rust.patch",
    "0123-ts-bm-rust.patch",
    "0124-ts-fsm-rust.patch",
    "0132-bindings-foundation-surface.patch",
]

REQUIRED_BINDING_INCLUDES = [
    "#include <crypto/utils.h>",
    "#include <crypto/nh.h>",
    "#include <crypto/chacha.h>",
    "#include <linux/min_heap.h>",
    "#include <linux/timecounter.h>",
    "#include <linux/regset.h>",
    "#include <linux/kobj_map.h>",
    "#include <linux/rtc.h>",
    "#include <linux/perf_event.h>",
    "#include <linux/tty.h>",
    "#include <linux/input.h>",
    "#include <linux/hid.h>",
    "#include <linux/fs_dirent.h>",
    "#include <linux/kdev_t.h>",
    "#include <linux/bug.h>",
]

EXPLICIT_C_BOUNDARY = ["lib/ctype.c", "lib/cmdline.c"]


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def load_json(path: Path) -> dict[str, Any]:
    with path.open("r", encoding="utf-8") as f:
        return json.load(f)


def read_tar_member(tarball: Path, suffix: str) -> bytes:
    """Read the root-relative member for suffix, not a same-named arch file."""
    with tarfile.open(tarball, "r:*") as tf:
        matches = [
            member
            for member in tf.getmembers()
            if member.name == suffix or member.name.endswith("/" + suffix)
        ]
    if not matches:
        raise RuntimeError(f"tarball member not found: {suffix}")
    shallowest_depth = min(member.name.count("/") for member in matches)
    matches = [member for member in matches if member.name.count("/") == shallowest_depth]
    if len(matches) != 1:
        names = ", ".join(member.name for member in matches)
        raise RuntimeError(f"ambiguous tarball member for {suffix}: {names}")
    with tarfile.open(tarball, "r:*") as tf:
        f = tf.extractfile(matches[0])
        if f is None:
            raise RuntimeError(f"tarball member is not a regular file: {suffix}")
        return f.read()


def run_patch(tree: Path, patch_path: Path, log) -> int:
    with patch_path.open("rb") as inp:
        proc = subprocess.run(
            ["patch", "-p1", "-f", "--no-backup-if-mismatch"],
            cwd=tree,
            stdin=inp,
            stdout=log,
            stderr=subprocess.STDOUT,
            check=False,
        )
    return proc.returncode


def harvest_rejects(tree: Path, rejects_root: Path, patch_name: str) -> list[str]:
    found = sorted(tree.rglob("*.rej"))
    harvested: list[str] = []
    if not found:
        return harvested
    dest_dir = rejects_root / patch_name
    dest_dir.mkdir(parents=True, exist_ok=True)
    for src in found:
        rel = src.relative_to(tree)
        dest = dest_dir / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.move(str(src), str(dest))
        harvested.append(str(rel))
    return harvested


def apply_integration_repairs(tree: Path, tarball: Path) -> list[str]:
    """Apply deterministic repairs necessitated by the eight anchor collisions."""
    actions: list[str] = []

    bindings = tree / "rust/bindings/bindings_helper.h"
    text = bindings.read_text(encoding="utf-8")
    for include in REQUIRED_BINDING_INCLUDES:
        if include not in text:
            text = text.rstrip("\n") + "\n" + include + "\n"
            actions.append(f"bindings:add:{include}")
    bindings.write_text(text, encoding="utf-8")

    lib_makefile = tree / "lib/Makefile"
    text = lib_makefile.read_text(encoding="utf-8")
    replacements = {
        "obj-$(CONFIG_TEXTSEARCH_BM) += ts_bm.o": "obj-$(CONFIG_TEXTSEARCH_BM) += ts_bm_rust.o",
        "obj-$(CONFIG_TEXTSEARCH_FSM) += ts_fsm.o": "obj-$(CONFIG_TEXTSEARCH_FSM) += ts_fsm_rust.o",
    }
    for old, new in replacements.items():
        if old in text:
            text = text.replace(old, new, 1)
            actions.append(f"lib/Makefile:{old}->{new}")
    lib_makefile.write_text(text, encoding="utf-8")

    math_makefile = tree / "lib/math/tests/Makefile"
    text = math_makefile.read_text(encoding="utf-8")
    replacements = {
        "+= int_log_kunit.o": "+= int_log_kunit_rust.o",
        "+= int_pow_kunit.o": "+= int_pow_kunit_rust.o",
        "+= polynomial_kunit.o": "+= polynomial_kunit_rust.o",
    }
    for old, new in replacements.items():
        if old in text:
            text = text.replace(old, new, 1)
            actions.append(f"lib/math/tests/Makefile:{old}->{new}")
    math_makefile.write_text(text, encoding="utf-8")

    # These two upstream C files are not a kernel-proper fallback.  They are
    # textually included by arch/x86/boot/compressed/kaslr.c into the separate
    # pre-boot decompressor compilation unit.  Restore those exact upstream
    # bytes and audit this boundary explicitly.
    for rel in EXPLICIT_C_BOUNDARY:
        data = read_tar_member(tarball, rel)
        dest = tree / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
        actions.append(f"decompressor-boundary:restore:{rel}")

    return actions


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tarball", required=True, type=Path)
    parser.add_argument("--repo", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--manifest", type=Path, default=None)
    parser.add_argument("--rejects-dir", type=Path, default=None)
    parser.add_argument("--summary", type=Path, default=None)
    parser.add_argument("--force", action="store_true", help="replace an existing output tree")
    args = parser.parse_args(argv)

    repo = args.repo.resolve()
    manifest_path = args.manifest or repo / "data/current-verified-manifest.json"
    manifest = load_json(manifest_path)
    patch_dir = repo / "kernel-integration/linux-7.3.7"
    output = args.output.resolve()
    rejects_dir = (args.rejects_dir or output.parent / (output.name + ".rejects")).resolve()
    summary_path = (args.summary or output.parent / (output.name + ".summary.json")).resolve()

    errors: list[str] = []
    if not args.tarball.is_file():
        raise SystemExit(f"tarball does not exist: {args.tarball}")
    tarball = args.tarball.resolve()
    tarball_sha = sha256_file(tarball)
    if tarball_sha != manifest["tarball_sha256"]:
        errors.append(f"tarball sha256 mismatch: got {tarball_sha}")

    if output.exists():
        if not args.force:
            raise SystemExit(f"output exists; pass --force to replace it: {output}")
        if output == Path("/") or len(output.parts) < 3:
            raise SystemExit(f"refusing unsafe output path: {output}")
        shutil.rmtree(output)
    output.mkdir(parents=True)

    if rejects_dir.exists():
        if not args.force:
            raise SystemExit(f"rejects directory exists; pass --force to replace it: {rejects_dir}")
        shutil.rmtree(rejects_dir)
    rejects_dir.mkdir(parents=True)

    if output in rejects_dir.parents or rejects_dir in output.parents:
        raise SystemExit("rejects directory must be outside the reconstructed tree")

    subprocess.run(
        ["tar", "-xJf", str(tarball), "-C", str(output), "--strip-components=1"],
        check=True,
    )

    patch_log_path = output.parent / (output.name + ".patch.log")
    nonzero_patches: list[str] = []
    reject_map: dict[str, list[str]] = {}
    with patch_log_path.open("w", encoding="utf-8") as log:
        for patch_name in manifest["patch_series"]:
            patch_path = patch_dir / patch_name
            log.write(f"=== {patch_name} ===\n")
            if not patch_path.is_file():
                errors.append(f"missing patch: {patch_name}")
                nonzero_patches.append(patch_name)
                continue
            rc = run_patch(output, patch_path, log)
            log.write(f"PATCH_RC={rc}\n")
            if rc != 0:
                nonzero_patches.append(patch_name)
            harvested = harvest_rejects(output, rejects_dir, patch_name)
            if harvested:
                reject_map[patch_name] = harvested

    repairs = apply_integration_repairs(output, tarball)

    # Copy canonical artifacts after patching.  This is what makes artifact
    # content independent of overlapping textsearch/source insertion anchors.
    artifact_rows = manifest["artifacts"]
    copied = 0
    seen_integrated: set[str] = set()
    coverage_only_rows = 0
    for row in artifact_rows:
        integrated_path = row.get("integrated_path")
        if integrated_path is None:
            # Coverage-only transcription artifacts are never integrated into
            # the migration tree; they are oracle/inventory material and take
            # no part in the reconstructed tree state.
            coverage_only_rows += 1
            continue
        if integrated_path in seen_integrated:
            continue
        seen_integrated.add(integrated_path)
        artifact = repo / row["artifact_path"]
        if not artifact.is_file():
            errors.append(f"missing canonical artifact: {row['artifact_path']}")
            continue
        data = artifact.read_bytes()
        if sha256_bytes(data) != row["sha256"]:
            errors.append(f"canonical artifact hash mismatch: {row['artifact_path']}")
            continue
        dest = output / integrated_path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
        copied += 1

    # Some genuine artifacts are deliberately modular.  Their crate root remains
    # the single upstream-source artifact row, while component_files records the
    # sibling canonical files that belong to the same integrated object.  Copy
    # them with the same canonical-byte discipline as the crate root; the patch
    # series may contain their historical migration-era contents.
    component_rows = [
        (row, component)
        for row in artifact_rows
        for component in row.get("component_files", [])
    ]
    components_copied = 0
    seen_component_integrated: set[str] = set()
    for row, component in component_rows:
        if not isinstance(component, dict):
            errors.append(f"malformed component file row: {row['artifact_path']}")
            continue
        component_artifact_path = component.get("artifact_path")
        component_integrated_path = component.get("integrated_path")
        component_sha256 = component.get("sha256")
        if (
            not component_artifact_path
            or not component_integrated_path
            or not component_sha256
        ):
            errors.append(f"incomplete component file row: {row['artifact_path']}")
            continue
        if component_integrated_path in seen_component_integrated:
            errors.append(f"duplicate component integrated path: {component_integrated_path}")
            continue
        seen_component_integrated.add(component_integrated_path)
        artifact = repo / component_artifact_path
        if not artifact.is_file():
            errors.append(f"missing canonical component file: {component_artifact_path}")
            continue
        data = artifact.read_bytes()
        if sha256_bytes(data) != component_sha256:
            errors.append(f"canonical component hash mismatch: {component_artifact_path}")
            continue
        dest = output / component_integrated_path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
        components_copied += 1

    # Verification stage: exact artifact bytes, exact integration-control bytes,
    # exact deletion state, exact patch-failure list, and no in-tree rejects.
    artifact_hash_failures: list[str] = []
    verified_artifacts = 0
    for row in artifact_rows:
        if row.get("integrated_path") is None:
            continue
        dest = output / row["integrated_path"]
        if dest.is_file() and sha256_file(dest) == row["sha256"]:
            verified_artifacts += 1
        else:
            artifact_hash_failures.append(row["source_path"])
    if artifact_hash_failures:
        errors.append("integrated artifact hash failures: " + ",".join(artifact_hash_failures))

    component_hash_failures: list[str] = []
    verified_components = 0
    for row, component in component_rows:
        if not isinstance(component, dict):
            continue
        component_integrated_path = component.get("integrated_path")
        component_sha256 = component.get("sha256")
        if not component_integrated_path or not component_sha256:
            continue
        dest = output / component_integrated_path
        if dest.is_file() and sha256_file(dest) == component_sha256:
            verified_components += 1
        else:
            component_hash_failures.append(component.get("artifact_path", row["artifact_path"]))
    if component_hash_failures:
        errors.append("integrated component hash failures: " + ",".join(component_hash_failures))

    control_failures: list[str] = []
    verified_controls = 0
    for rel, expected in manifest["control_files"].items():
        path = output / rel
        if path.is_file() and path.stat().st_size == expected["bytes"] and sha256_file(path) == expected["sha256"]:
            verified_controls += 1
        else:
            control_failures.append(rel)
    if control_failures:
        errors.append("integration-control hash failures: " + ",".join(control_failures))

    undeleted = [rel for rel in manifest["deleted_c_sources"] if (output / rel).exists()]
    if undeleted:
        errors.append("migrated C sources still present outside explicit boundary: " + ",".join(undeleted))

    boundary_failures: list[str] = []
    verified_boundary_files = 0
    boundary_manifest = manifest.get("explicit_c_boundary_files", {})
    for rel in EXPLICIT_C_BOUNDARY:
        path = output / rel
        expected = boundary_manifest.get(rel)
        if not path.is_file():
            boundary_failures.append(rel + ":missing")
        elif not expected:
            boundary_failures.append(rel + ":missing-manifest-entry")
        elif path.stat().st_size == expected["bytes"] and sha256_file(path) == expected["sha256"]:
            verified_boundary_files += 1
        else:
            boundary_failures.append(rel + ":hash-mismatch")
    if boundary_failures:
        errors.append("explicit decompressor boundary failures: " + ",".join(boundary_failures))

    if nonzero_patches != EXPECTED_PATCH_FAILURES:
        errors.append(
            "patch failure list mismatch: got "
            + json.dumps(nonzero_patches)
            + " expected "
            + json.dumps(EXPECTED_PATCH_FAILURES)
        )

    in_tree_rejects = [str(p.relative_to(output)) for p in output.rglob("*.rej")]
    if in_tree_rejects:
        errors.append("unharvested in-tree reject files: " + ",".join(in_tree_rejects))

    unique_hashes = {row["sha256"] for row in artifact_rows if row.get("sha256")}
    summary = {
        "status": "PASS" if not errors else "FAIL",
        "errors": errors,
        "tarball_sha256": tarball_sha,
        "patches": len(manifest["patch_series"]),
        "expected_patch_failures": EXPECTED_PATCH_FAILURES,
        "observed_patch_failures": nonzero_patches,
        "harvested_rejects": reject_map,
        "integration_repairs": repairs,
        "inventory_rows": len(artifact_rows),
        "coverage_only_rows_skipped": coverage_only_rows,
        "unique_canonical_artifacts": len(unique_hashes),
        "canonical_artifacts_copied": copied,
        "artifact_rows_verified": verified_artifacts,
        "canonical_component_files_copied": components_copied,
        "component_files_verified": verified_components,
        "component_files_total": len(component_rows),
        "control_files_verified": verified_controls,
        "control_files_total": len(manifest["control_files"]),
        "deleted_c_sources_verified": len(manifest["deleted_c_sources"]) - len(undeleted),
        "deleted_c_sources_total": len(manifest["deleted_c_sources"]),
        "explicit_c_boundary": EXPLICIT_C_BOUNDARY,
        "explicit_c_boundary_verified": verified_boundary_files,
        "explicit_c_boundary_total": len(EXPLICIT_C_BOUNDARY),
        "patch_log": str(patch_log_path),
        "rejects_dir": str(rejects_dir),
    }
    summary_path.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=2, sort_keys=True))
    return 0 if not errors else 1


if __name__ == "__main__":
    raise SystemExit(main())
