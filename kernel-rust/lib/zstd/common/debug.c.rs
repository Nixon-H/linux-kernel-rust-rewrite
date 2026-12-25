// SPDX-License-Identifier: GPL-2.0+ OR BSD-3-Clause
//! Object-verified transcription of Linux 7.3.7 `lib/zstd/common/debug.c` (batch C).
//!
//! The kernel compile does not define `DEBUGLEVEL`, so `DEBUGLEVEL` is zero and the upstream
//! translation unit is intentionally empty.  In particular `g_debuglevel` exists only for
//! `DEBUGLEVEL >= 2` and is compile-time absent in the verified object.
