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

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(tty_baudrate_rust)]
mod tests {
    use super::*;

    const NON_BAUD_FLAGS: u32 = bindings::CS8 | bindings::CREAD | bindings::CRTSCTS;

    #[test]
    fn output_decoder_covers_every_table_entry_and_bother() {
        const EXPECTED: [(u32, u32); 31] = [
            (bindings::B0, 0),
            (bindings::B50, 50),
            (bindings::B75, 75),
            (bindings::B110, 110),
            (bindings::B134, 134),
            (bindings::B150, 150),
            (bindings::B200, 200),
            (bindings::B300, 300),
            (bindings::B600, 600),
            (bindings::B1200, 1200),
            (bindings::B1800, 1800),
            (bindings::B2400, 2400),
            (bindings::B4800, 4800),
            (bindings::B9600, 9600),
            (bindings::B19200, 19200),
            (bindings::B38400, 38400),
            (bindings::B57600, 57600),
            (bindings::B115200, 115200),
            (bindings::B230400, 230400),
            (bindings::B460800, 460800),
            (bindings::B500000, 500000),
            (bindings::B576000, 576000),
            (bindings::B921600, 921600),
            (bindings::B1000000, 1000000),
            (bindings::B1152000, 1152000),
            (bindings::B1500000, 1500000),
            (bindings::B2000000, 2000000),
            (bindings::B2500000, 2500000),
            (bindings::B3000000, 3000000),
            (bindings::B3500000, 3500000),
            (bindings::B4000000, 4000000),
        ];
        let mut termios = bindings::ktermios::default();

        // SAFETY: `termios` is a live, properly initialized plain-data fixture
        // for the duration of every call.
        unsafe {
            for &(bits, speed) in EXPECTED.iter() {
                termios.c_cflag = bits;
                assert_eq!(tty_termios_baud_rate(core::ptr::addr_of!(termios)), speed);
            }

            termios.c_cflag = bindings::BOTHER;
            termios.c_ospeed = 123456;
            assert_eq!(tty_termios_baud_rate(core::ptr::addr_of!(termios)), 123456);
        }
    }

    #[test]
    fn input_decoder_covers_fallback_bother_and_extended_rates() {
        let mut termios = bindings::ktermios::default();
        termios.c_ospeed = 9600;
        termios.c_ispeed = 123456;

        // SAFETY: `termios` is a live, properly initialized plain-data fixture
        // for the duration of every call.
        unsafe {
            termios.c_cflag = bindings::B9600;
            // Zero input baud bits must fall back to the output rate.
            assert_eq!(
                tty_termios_input_baud_rate(core::ptr::addr_of!(termios)),
                9600
            );

            termios.c_cflag = bindings::B9600 | (bindings::BOTHER << bindings::IBSHIFT);
            // Input BOTHER must select c_ispeed.
            assert_eq!(
                tty_termios_input_baud_rate(core::ptr::addr_of!(termios)),
                123456
            );

            termios.c_cflag = bindings::B9600 | (bindings::B115200 << bindings::IBSHIFT);
            // Extended input bits use the same table extension as output bits.
            assert_eq!(
                tty_termios_input_baud_rate(core::ptr::addr_of!(termios)),
                115200
            );
        }
    }

    #[test]
    fn encoder_exact_rates_and_ibaud_bit_policy() {
        let mut termios = bindings::ktermios::default();
        termios.c_cflag = NON_BAUD_FLAGS | bindings::B38400;

        // SAFETY: `termios` is a live writable plain-data fixture.
        unsafe {
            tty_termios_encode_baud_rate(core::ptr::addr_of_mut!(termios), 9600, 9600);
        }
        assert_eq!(termios.c_ispeed, 9600);
        assert_eq!(termios.c_ospeed, 9600);
        assert_eq!(termios.c_cflag & bindings::CBAUD, bindings::B9600);
        // Equal input/output rates must not synthesize input bits.
        assert_eq!(
            (termios.c_cflag >> bindings::IBSHIFT) & bindings::CBAUD,
            bindings::B0
        );
        assert_eq!(termios.c_cflag & NON_BAUD_FLAGS, NON_BAUD_FLAGS);

        let mut split = bindings::ktermios::default();
        split.c_cflag = NON_BAUD_FLAGS;

        // SAFETY: `split` is a live writable plain-data fixture.
        unsafe {
            tty_termios_encode_baud_rate(core::ptr::addr_of_mut!(split), 1200, 9600);
        }
        assert_eq!(split.c_cflag & bindings::CBAUD, bindings::B9600);
        // Different exact input and output rates both need their bits.
        assert_eq!(
            (split.c_cflag >> bindings::IBSHIFT) & bindings::CBAUD,
            bindings::B1200
        );
        assert_eq!(split.c_cflag & NON_BAUD_FLAGS, NON_BAUD_FLAGS);

        let mut explicit = bindings::ktermios::default();
        explicit.c_cflag = bindings::B9600 | (bindings::B1200 << bindings::IBSHIFT);

        // SAFETY: `explicit` is a live writable plain-data fixture.
        unsafe {
            tty_termios_encode_baud_rate(core::ptr::addr_of_mut!(explicit), 9600, 9600);
        }
        // A pre-existing explicit input speed preserves independent input bits.
        assert_eq!(
            (explicit.c_cflag >> bindings::IBSHIFT) & bindings::CBAUD,
            bindings::B9600
        );
    }

    #[test]
    fn encoder_compatibility_fuzz_exact_bother_and_unmatched_rates() {
        let mut fuzzy = bindings::ktermios::default();
        fuzzy.c_cflag = bindings::B9600;

        // SAFETY: `fuzzy` is a live writable plain-data fixture.
        unsafe {
            tty_termios_encode_baud_rate(core::ptr::addr_of_mut!(fuzzy), 9610, 9610);
        }
        assert_eq!(fuzzy.c_ispeed, 9610);
        assert_eq!(fuzzy.c_ospeed, 9610);
        // Ordinary Bfoo requests accept the upstream 2 percent compatibility margin.
        assert_eq!(
            fuzzy.c_cflag & bindings::CBAUD,
            bindings::B9600
        );

        let mut exact = bindings::ktermios::default();
        exact.c_cflag = bindings::BOTHER;

        // SAFETY: `exact` is a live writable plain-data fixture.
        unsafe {
            tty_termios_encode_baud_rate(core::ptr::addr_of_mut!(exact), 9610, 9610);
        }
        // An existing output BOTHER request requires exact table membership.
        assert_eq!(
            exact.c_cflag & bindings::CBAUD,
            bindings::BOTHER
        );
        // Equal unmatched rates do not synthesize input BOTHER without explicit input state.
        assert_eq!(
            (exact.c_cflag >> bindings::IBSHIFT) & bindings::CBAUD,
            bindings::B0
        );

        let mut unmatched = bindings::ktermios::default();
        unmatched.c_cflag = NON_BAUD_FLAGS | bindings::B9600;

        // SAFETY: `unmatched` is a live writable plain-data fixture. The two
        // speeds are outside every upstream tolerance window.
        unsafe {
            tty_termios_encode_baud_rate(core::ptr::addr_of_mut!(unmatched), 134000, 2750000);
        }
        assert_eq!(unmatched.c_cflag & bindings::CBAUD, bindings::BOTHER);
        // Different unmatched input and output rates need BOTHER in both positions.
        assert_eq!(
            (unmatched.c_cflag >> bindings::IBSHIFT) & bindings::CBAUD,
            bindings::BOTHER
        );
        assert_eq!(unmatched.c_ispeed, 134000);
        assert_eq!(unmatched.c_ospeed, 2750000);
    }

    #[test]
    fn encoder_input_bother_exactness_and_explicit_input_fallback() {
        let mut input_exact = bindings::ktermios::default();
        input_exact.c_cflag = bindings::B9600 | (bindings::BOTHER << bindings::IBSHIFT);

        // SAFETY: `input_exact` is a live writable plain-data fixture.
        unsafe {
            tty_termios_encode_baud_rate(core::ptr::addr_of_mut!(input_exact), 9610, 9600);
        }
        assert_eq!(input_exact.c_ispeed, 9610);
        assert_eq!(input_exact.c_ospeed, 9600);
        assert_eq!(input_exact.c_cflag & bindings::CBAUD, bindings::B9600);
        // Input BOTHER suppresses the 2 percent input-rate compatibility fuzz,
        // so the near-but-inexact 9610 input rate must remain BOTHER.
        assert_eq!(
            (input_exact.c_cflag >> bindings::IBSHIFT) & bindings::CBAUD,
            bindings::BOTHER
        );

        let mut explicit = bindings::ktermios::default();
        explicit.c_cflag = bindings::B9600 | (bindings::B1200 << bindings::IBSHIFT);

        // SAFETY: `explicit` is a live writable plain-data fixture. 134000 is
        // outside every upstream tolerance window.
        unsafe {
            tty_termios_encode_baud_rate(core::ptr::addr_of_mut!(explicit), 134000, 134000);
        }
        assert_eq!(explicit.c_cflag & bindings::CBAUD, bindings::BOTHER);
        // Equal unmatched rates still receive input BOTHER when the caller had
        // explicitly supplied input-rate state before encoding.
        assert_eq!(
            (explicit.c_cflag >> bindings::IBSHIFT) & bindings::CBAUD,
            bindings::BOTHER
        );
    }

    #[test]
    fn encoder_hangup_and_tty_wrapper() {
        let mut termios = bindings::ktermios::default();
        termios.c_cflag = NON_BAUD_FLAGS | bindings::B9600;

        // SAFETY: `termios` is a live writable plain-data fixture.
        unsafe {
            tty_termios_encode_baud_rate(core::ptr::addr_of_mut!(termios), 9600, 0);
        }
        // Zero output baud clears input baud.
        assert_eq!(termios.c_ispeed, 0);
        assert_eq!(termios.c_ospeed, 0);
        assert_eq!(termios.c_cflag & bindings::CBAUD, bindings::B0);
        assert_eq!(
            (termios.c_cflag >> bindings::IBSHIFT) & bindings::CBAUD,
            bindings::B0
        );
        assert_eq!(termios.c_cflag & NON_BAUD_FLAGS, NON_BAUD_FLAGS);

        // SAFETY: `tty_struct` is a C bindgen aggregate of raw pointers and
        // zero-initializable kernel primitive fields. The wrapper under test
        // only passes its embedded termios object through, so no lock, list,
        // workqueue, or device pointer is dereferenced by this fixture.
        let mut tty: bindings::tty_struct = unsafe { core::mem::zeroed() };
        tty.termios.c_cflag = NON_BAUD_FLAGS | bindings::B9600;

        // SAFETY: `tty` is live and writable for the call. Its termios lock is
        // not a real lock in this fixture, but no concurrent accessor exists
        // and the wrapper does not inspect the lock itself.
        unsafe {
            tty_encode_baud_rate(core::ptr::addr_of_mut!(tty), 1200, 9600);
        }
        assert_eq!(tty.termios.c_ispeed, 1200);
        assert_eq!(tty.termios.c_ospeed, 9600);
        assert_eq!(tty.termios.c_cflag & bindings::CBAUD, bindings::B9600);
        assert_eq!(
            (tty.termios.c_cflag >> bindings::IBSHIFT) & bindings::CBAUD,
            bindings::B1200
        );
    }
}
