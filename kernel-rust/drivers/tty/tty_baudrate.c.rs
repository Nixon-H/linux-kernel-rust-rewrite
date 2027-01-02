// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 drivers/tty/tty_baudrate.c.
//!
//! The port preserves the upstream termios baud-rate tables, C integer
//! conversion and wrapping rules, exact input/output bit-encoding order, and
//! export licensing for the x86-64 validation target. `ARRAY_SIZE` is a
//! compile-time array-length composition exactly as upstream; no extern helper
//! implementation is substituted for any part of this unit.

use kernel::bindings;
use kernel::ffi::c_int;
use kernel::prelude::*;

/// Upstream file-local speed table, non-Sparc ordering (the x86-64 target).
///
/// Rust has no source-level translation-unit linkage spelling for an exact
/// unmangled object symbol, so this private item carries `#[no_mangle]` for
/// oracle parity. It is not exported through the kernel symbol table.
#[allow(non_upper_case_globals)]
#[no_mangle]
static baud_table: [bindings::speed_t; 31] = [
    0, 50, 75, 110, 134, 150, 200, 300, 600, 1200, 1800, 2400, 4800, 9600,
    19200, 38400, 57600, 115200, 230400, 460800, 500000, 576000, 921600,
    1000000, 1152000, 1500000, 2000000, 2500000, 3000000, 3500000, 4000000,
];

/// Upstream file-local termios bit table, non-Sparc ordering.
#[allow(non_upper_case_globals)]
#[no_mangle]
static baud_bits: [bindings::tcflag_t; 31] = [
    bindings::B0,
    bindings::B50,
    bindings::B75,
    bindings::B110,
    bindings::B134,
    bindings::B150,
    bindings::B200,
    bindings::B300,
    bindings::B600,
    bindings::B1200,
    bindings::B1800,
    bindings::B2400,
    bindings::B4800,
    bindings::B9600,
    bindings::B19200,
    bindings::B38400,
    bindings::B57600,
    bindings::B115200,
    bindings::B230400,
    bindings::B460800,
    bindings::B500000,
    bindings::B576000,
    bindings::B921600,
    bindings::B1000000,
    bindings::B1152000,
    bindings::B1500000,
    bindings::B2000000,
    bindings::B2500000,
    bindings::B3000000,
    bindings::B3500000,
    bindings::B4000000,
];

#[allow(non_upper_case_globals)]
const n_baud_table: c_int = baud_table.len() as c_int;

/// Table access after the exact upstream bounds guard or bounded table loop.
///
/// C performs no redundant runtime bounds check here. Encapsulating the access
/// keeps unreachable Rust panic machinery out of these kernel-fast paths while
/// retaining the upstream guard itself.
#[inline(always)]
fn baud_table_entry(index: u32) -> bindings::speed_t {
    // SAFETY: every caller reproduces the upstream bounds discipline. The two
    // decoder callers first test `index < n_baud_table`; encoder callers pass a
    // loop index in `0..n_baud_table`.
    unsafe { *baud_table.get_unchecked(index as usize) }
}

/// Bit-table access from the upstream bounded encoder loop.
#[inline(always)]
fn baud_bits_entry(index: c_int) -> bindings::tcflag_t {
    // SAFETY: the sole caller is the upstream do/while composition in which
    // `index` is nonnegative and strictly less than `n_baud_table`.
    unsafe { *baud_bits.get_unchecked(index as usize) }
}

/// Convert termios output baud-rate data into a speed.
///
/// This should be called with the termios lock held if this termios is a
/// terminal termios structure. Device drivers can call this function but
/// should use `c_[io]speed` directly as they are updated.
///
/// Locking: none.
///
/// # Safety
///
/// Upstream contract: `termios` must be a valid readable `struct ktermios`.
#[export]
pub unsafe extern "C" fn tty_termios_baud_rate(
    termios: *const bindings::ktermios,
) -> bindings::speed_t {
    // SAFETY: the caller upholds the upstream valid-termios pointer contract.
    unsafe {
        let mut cbaud = (*termios).c_cflag & bindings::CBAUD;

        /* Magic token for arbitrary speed via c_ispeed/c_ospeed */
        if cbaud == bindings::BOTHER {
            return (*termios).c_ospeed;
        }

        if cbaud & bindings::CBAUDEX != 0 {
            cbaud &= !bindings::CBAUDEX;
            cbaud = cbaud.wrapping_add(15);
        }
        if cbaud >= n_baud_table as u32 {
            0
        } else {
            baud_table_entry(cbaud)
        }
    }
}
kernel::export_c_symbol!(tty_termios_baud_rate);

/// Convert termios input baud-rate data into a speed.
///
/// This should be called with the termios lock held if this termios is a
/// terminal termios structure. Device drivers can call this function but
/// should use `c_[io]speed` directly as they are updated.
///
/// Locking: none.
///
/// # Safety
///
/// Upstream contract: `termios` must be a valid readable `struct ktermios`.
///
/// NOTE: `#[no_mangle]` rather than `#[export]` — this prototype is private
/// to `drivers/tty/tty.h` upstream and is absent from the generated bindgen
/// surface. That header allowlist repair is tracked as binding debt.
#[no_mangle]
pub unsafe extern "C" fn tty_termios_input_baud_rate(
    termios: *const bindings::ktermios,
) -> bindings::speed_t {
    // SAFETY: the caller upholds the upstream valid-termios pointer contract.
    unsafe {
        let mut cbaud = ((*termios).c_cflag >> bindings::IBSHIFT) & bindings::CBAUD;

        if cbaud == bindings::B0 {
            return tty_termios_baud_rate(termios);
        }

        /* Magic token for arbitrary speed via c_ispeed */
        if cbaud == bindings::BOTHER {
            return (*termios).c_ispeed;
        }

        if cbaud & bindings::CBAUDEX != 0 {
            cbaud &= !bindings::CBAUDEX;
            cbaud = cbaud.wrapping_add(15);
        }
        if cbaud >= n_baud_table as u32 {
            0
        } else {
            baud_table_entry(cbaud)
        }
    }
}
kernel::export_c_symbol!(tty_termios_input_baud_rate);

/// Encode the input and output speeds into a termios structure.
///
/// This is a library helper for drivers so that they can report back the
/// actual speed selected when it differs from the speed requested. For maximal
/// back compatibility with legacy SYS5/POSIX *nix behaviour, small margins are
/// permitted for ordinary `Bfoo` requests while `BOTHER` requests require an
/// exact table match.
///
/// Locking: the caller should hold the termios lock. This is already held
/// when calling this function from the driver termios handler.
///
/// # Safety
///
/// Upstream contract: `termios` must be a valid writable `struct ktermios`.
#[export]
pub unsafe extern "C" fn tty_termios_encode_baud_rate(
    termios: *mut bindings::ktermios,
    ibaud: bindings::speed_t,
    obaud: bindings::speed_t,
) {
    // SAFETY: the caller upholds the upstream valid-termios pointer contract.
    unsafe {
        let mut ibaud = ibaud;
        let mut i: c_int = 0;
        let mut ifound: c_int = -1;
        let mut ofound: c_int = -1;
        // `speed_t` is unsigned int upstream, so these divisions are unsigned
        // before their assignment to C int. The quotient cannot reach INT_MAX
        // for a u32 dividend, making the conversion exact on x86-64.
        let mut iclose = (ibaud / 50) as c_int;
        let mut oclose = (obaud / 50) as c_int;
        let mut ibinput: c_int = 0;

        if obaud == 0 {
            /* CD dropped */
            ibaud = 0; /* Clear ibaud to be sure */
        }

        (*termios).c_ispeed = ibaud;
        (*termios).c_ospeed = obaud;

        if ((*termios).c_cflag >> bindings::IBSHIFT) & bindings::CBAUD != bindings::B0 {
            ibinput = 1; /* An input speed was specified */
        }

        /*
         * If the user asked for a precise weird speed give a precise weird
         * answer. If they asked for a Bfoo speed they may have problems
         * digesting non-exact replies so fuzz a bit.
         */
        if (*termios).c_cflag & bindings::CBAUD == bindings::BOTHER {
            oclose = 0;
            if ibinput == 0 {
                iclose = 0;
            }
        }
        if ((*termios).c_cflag >> bindings::IBSHIFT) & bindings::CBAUD == bindings::BOTHER {
            iclose = 0;
        }

        (*termios).c_cflag &= !bindings::CBAUD;
        (*termios).c_cflag &= !(bindings::CBAUD << bindings::IBSHIFT);

        /*
         * Our goal is to find a close match to the standard baud rate
         * returned. Walk the baud rate table and if we get a very close
         * match then report back the speed as a POSIX Bxxxx value by
         * preference.
         */
        loop {
            let speed = baud_table_entry(i as u32);
            let bits = baud_bits_entry(i);

            // In upstream C the signed positive margin is converted to
            // unsigned int for both arithmetic operations; wrapping is the
            // exact modulo-2^32 result, not a Rust saturating or checked op.
            if obaud.wrapping_sub(oclose as u32) <= speed
                && obaud.wrapping_add(oclose as u32) >= speed
            {
                (*termios).c_cflag |= bits;
                ofound = i;
            }
            if ibaud.wrapping_sub(iclose as u32) <= speed
                && ibaud.wrapping_add(iclose as u32) >= speed
            {
                /* For the case input == output don't set IBAUD bits
                 * if the user didn't do so.
                 */
                if ofound == i && ibinput == 0 {
                    ifound = i;
                } else {
                    ifound = i;
                    (*termios).c_cflag |= bits << bindings::IBSHIFT;
                }
            }

            i = i.wrapping_add(1);
            if i >= n_baud_table {
                break;
            }
        }

        /* If we found no match then use BOTHER. */
        if ofound == -1 {
            (*termios).c_cflag |= bindings::BOTHER;
        }
        /* Set exact input bits only if the input and output differ or the
         * user already did.
         */
        if ifound == -1 && (ibaud != obaud || ibinput != 0) {
            (*termios).c_cflag |= bindings::BOTHER << bindings::IBSHIFT;
        }
    }
}
kernel::export_c_symbol_gpl!(tty_termios_encode_baud_rate);

/// Set the baud rate of a tty.
///
/// Update the current termios data for the tty with the new speed settings.
/// The caller must hold the `termios_rwsem` for the tty in question.
///
/// # Safety
///
/// Upstream contract: `tty` must be a valid writable `struct tty_struct` and
/// the caller must hold its termios semaphore.
#[export]
pub unsafe extern "C" fn tty_encode_baud_rate(
    tty: *mut bindings::tty_struct,
    ibaud: bindings::speed_t,
    obaud: bindings::speed_t,
) {
    // SAFETY: the caller upholds the upstream valid-tty and locking contract.
    unsafe {
        tty_termios_encode_baud_rate(core::ptr::addr_of_mut!((*tty).termios), ibaud, obaud);
    }
}
kernel::export_c_symbol_gpl!(tty_encode_baud_rate);


core::arch::global_asm!(
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_tty_termios_baud_rate_336,@object",
    "__UNIQUE_ID_addressable_tty_termios_baud_rate_336:",
    ".size __UNIQUE_ID_addressable_tty_termios_baud_rate_336,0x8",
    ".quad tty_termios_baud_rate",
    ".type __UNIQUE_ID_addressable_tty_termios_input_baud_rate_337,@object",
    "__UNIQUE_ID_addressable_tty_termios_input_baud_rate_337:",
    ".size __UNIQUE_ID_addressable_tty_termios_input_baud_rate_337,0x8",
    ".quad tty_termios_input_baud_rate",
    ".type __UNIQUE_ID_addressable_tty_termios_encode_baud_rate_338,@object",
    "__UNIQUE_ID_addressable_tty_termios_encode_baud_rate_338:",
    ".size __UNIQUE_ID_addressable_tty_termios_encode_baud_rate_338,0x8",
    ".quad tty_termios_encode_baud_rate",
    ".type __UNIQUE_ID_addressable_tty_encode_baud_rate_339,@object",
    "__UNIQUE_ID_addressable_tty_encode_baud_rate_339:",
    ".size __UNIQUE_ID_addressable_tty_encode_baud_rate_339,0x8",
    ".quad tty_encode_baud_rate",
    ".popsection",
);
