//! What the loader and the image share. loader/control.h has the same layout.
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64};

pub const LOG_BYTES: usize = 0x8000;
pub const NATIVES: usize = 8;

/// Places in `Control::native`.
pub const PED: usize = 0;
pub const EXISTS: usize = 1;
pub const COORDS: usize = 2;
pub const HOURS: usize = 3;
pub const MINUTES: usize = 4;
pub const DAY: usize = 5;
pub const MS_PER_MINUTE: usize = 6;
pub const EPOCH: usize = 7;

#[repr(C)]
pub struct Control {
    /// Written by the loader before the hook goes in.
    pub original: AtomicU64,
    pub native: [AtomicU64; NATIVES],
    /// Written by the loader while it runs.
    pub stop: AtomicU32,
    pub map_state: AtomicU32,
    pub try_panic: AtomicU32,
    /// Written by the image.
    pub inside: AtomicU32,
    pub hits: AtomicU64,
    pub map_at: AtomicU64,
    pub done: AtomicU32,
    pub log_len: AtomicU32,
    pub log: [AtomicU8; LOG_BYTES],
}

#[unsafe(no_mangle)]
pub static CONTROL: Control = Control {
    original: AtomicU64::new(0),
    native: [const { AtomicU64::new(0) }; NATIVES],
    stop: AtomicU32::new(0),
    map_state: AtomicU32::new(0),
    try_panic: AtomicU32::new(0),
    inside: AtomicU32::new(0),
    hits: AtomicU64::new(0),
    map_at: AtomicU64::new(0),
    done: AtomicU32::new(0),
    log_len: AtomicU32::new(0),
    log: [const { AtomicU8::new(0) }; LOG_BYTES],
};
