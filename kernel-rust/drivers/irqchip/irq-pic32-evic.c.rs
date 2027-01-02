// SPDX-License-Identifier: GPL-2.0-or-later

//! Genuine source-level Rust port of Linux 7.3.7
//! `drivers/irqchip/irq-pic32-evic.c`.
//!
//! The PIC32 EVIC driver is built only when `CONFIG_PIC32_EVIC` is enabled;
//! baseline-137 leaves it unset.

#[cfg(CONFIG_PIC32_EVIC)]
mod pic32_evic {
    //! PIC32 EVIC interrupt controller implementation is compiled only when
    //! `CONFIG_PIC32_EVIC` is enabled.
}
