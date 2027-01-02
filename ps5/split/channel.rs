//! What the payload and the helper in the game share: one piece of memory at the
//! same address in both. One side has the turn at a time, so nothing else needs a
//! lock. The payload's work thread has its stack in it, so that an address of a
//! local variable means the same to the game. Only `core` is used here.
use core::sync::atomic::{AtomicU32, AtomicU64};

/// [`Channel::turn`]: whose move it is.
pub const IDLE: u32 = 0; // the helper's: the next hook call starts a tick
pub const TICK: u32 = 1; // the payload's
pub const REQUEST: u32 = 2; // the helper's: do `op`
pub const ANSWER: u32 = 3; // the payload's: it is done
pub const STOPPED: u32 = 4; // nobody's, for good: the payload has ended its last tick

/// [`Channel::op`]
pub const NATIVE: u32 = 0; // the native handler at `at` with `args`; with `also` 1 as if no script had called
pub const FUNCTION: u32 = 1; // the function at `at` with the first eight `args`
pub const LOCK: u32 = 2; // as FUNCTION, and `also` undoes it
pub const UNLOCK: u32 = 3;
pub const READ: u32 = 4; // `size` bytes at `at` into `data`
pub const WRITE: u32 = 5; // and back
pub const HOLD: u32 = 6; // args[0] into the cell at `at`; until BACK the helper owes it args[1]
pub const BACK: u32 = 7;
pub const STAY: u32 = 9; // the hook call does not end before LEAVE: all in between is one moment of one script
pub const LEAVE: u32 = 10;
pub const LATER: u32 = 11; // the native handler at `at` with `args`, in `size` ms, or sooner when the payload stops; `also` as above
pub const WHEN: u32 = 12; // the LATER with `also` 1 comes in `size` ms from now
pub const CHANGE: u32 = 8; // `size` / 24 times (at, was, becomes) in `data`: all or none

pub const DATA: usize = 0x4000;

#[repr(C)]
pub struct Channel {
    pub turn: AtomicU32,
    /// Set by the payload: no new tick. The one under way is still served, then `turn` becomes STOPPED.
    pub stop: AtomicU32,
    /// Set by the helper: it gave the payload up.
    pub dead: AtomicU32,
    /// How often the game went on before the payload was done.
    pub late: AtomicU32,
    pub hits: AtomicU64,
    pub inside: AtomicU32,
    pub op: u32,
    pub at: u64,
    pub also: u64,
    pub argc: u32,
    /// Bytes of READ and WRITE.
    pub size: u32,
    pub ok: u32,
    /// Written by the helper: this tick had to go on in another script than the one it began in.
    pub strayed: AtomicU32,
    /// Written by the helper at each hook call it uses: the thread block (fs:0) of the script thread that is
    /// in it. The game keeps the running script there, at fixed places below it.
    pub thread: AtomicU64,
    /// Written by the helper: a LATER is still to be done.
    pub later: AtomicU32,
    pub _pad: u32,
    pub args: [u64; 32],
    pub results: [u64; 4],
    pub data: [u8; DATA],
}

/// The channel, then room for structures that outlive a tick, then the work thread's stack, then what
/// is to be on the screen (drawlist.rs).
pub const CHANNEL_BYTES: usize = 0x8000;
pub const KEPT_BYTES: usize = 0x30_0000;
pub const STACK_BYTES: usize = 0x80000;
pub const SCREEN_AT: usize = CHANNEL_BYTES + KEPT_BYTES + STACK_BYTES;
pub const SHARED_BYTES: usize = SCREEN_AT + super::drawlist::SCREEN_BYTES;
/// The controller's words (pad.rs), behind the channel.
pub const PAD_AT: usize = 0x7000;
/// The equipment in the homes (gym.rs).
pub const GYM_AT: usize = 0x6000;
const _: () = assert!(size_of::<Channel>() <= GYM_AT && GYM_AT + size_of::<super::gym::Gym>() <= PAD_AT && PAD_AT + size_of::<super::pad::Pad>() <= CHANNEL_BYTES);
