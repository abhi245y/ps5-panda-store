//! What the loader and the image share. loader/control.h has the same layout.
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64};

pub const LOG_BYTES: usize = 0x8000;

#[repr(C)]
pub struct Control {
    /// Written by the loader before the hook goes in.
    pub original: AtomicU64,
    /// Written by the loader while it runs.
    pub stop: AtomicU32,
    pub map_state: AtomicU32,
    /// Written by the image, which also clears map_state for a new map_at.
    pub inside: AtomicU32,
    pub done: AtomicU32,
    pub hits: AtomicU64,
    pub map_at: AtomicU64,
    pub log_len: AtomicU32,
    pub log: [AtomicU8; LOG_BYTES],
}

#[unsafe(no_mangle)]
pub static CONTROL: Control = Control {
    original: AtomicU64::new(0),
    stop: AtomicU32::new(0),
    map_state: AtomicU32::new(0),
    inside: AtomicU32::new(0),
    hits: AtomicU64::new(0),
    map_at: AtomicU64::new(0),
    done: AtomicU32::new(0),
    log_len: AtomicU32::new(0),
    log: [const { AtomicU8::new(0) }; LOG_BYTES],
};
