//! `no_std` foundational primitives for progressively migrating kernel components to Rust.
//!
//! The crate deliberately has no external dependencies and forbids unsafe code. It is a
//! foundation for experimentally replacing small, self-contained kernel data structures before
//! integrating with Rust-for-Linux kernel bindings.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(test)]
extern crate std;

pub mod bitmap;
pub mod crc8;
pub mod error;
pub mod ring_buffer;

pub use bitmap::{Bitmap, BitmapError};
pub use crc8::{crc8, populate_lsb, populate_msb, Crc8Table, CRC8_INIT_VALUE, CRC8_TABLE_SIZE};
pub use error::{KernelError, KernelResult};
pub use ring_buffer::{PushFull, RingBuffer};
