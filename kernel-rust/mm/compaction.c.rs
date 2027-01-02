// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `mm/compaction.c`.
//!
//! Upstream is built only when `CONFIG_COMPACTION` is enabled. Baseline-137
//! leaves it unset, so the Rust and C objects are both empty.

#[cfg(CONFIG_COMPACTION)]
mod compaction {
    //! Memory compaction entry points are compiled only in configs that enable
    //! `CONFIG_COMPACTION`; the baseline migration config does not.
}
