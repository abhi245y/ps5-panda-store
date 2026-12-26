//! What the payload wants on the screen: a list of shapes and short texts, in units of a
//! 1920 x 1080 screen. The payload writes it (../mod/src/menu.rs), the helper puts it into
//! the game's own screen movie (paint.rs), tools/drawlist.py makes a picture of it on a computer.
//! Only `core` is used here.
use core::sync::atomic::{AtomicU32, AtomicU64};

pub const SHAPES: usize = 128;
pub const TEXTS: usize = 72;
pub const BYTES: usize = 8192;

/// A box with round corners, or with half its size as `rx` and `ry` an ellipse.
/// Colours are 0xAARRGGBB. `thick` 0: no line around it. `rx` [`CROSS`]: only the two lines from corner to corner.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rx: f32,
    pub ry: f32,
    pub fill: u32,
    pub line: u32,
    pub thick: f32,
}

pub const CROSS: f32 = -1.0;

#[allow(dead_code)] // the helper takes anything else for it
pub const LEFT: u32 = 0;
pub const CENTRE: u32 = 1;
pub const RIGHT: u32 = 2;

/// One line of text in a box, in the middle of its height. All texts lie above all shapes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Text {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub size: u32,
    /// 0xRRGGBB.
    pub colour: u32,
    pub align: u32,
    pub bold: u32,
    /// Its bytes in [`List::bytes`].
    pub from: u32,
    pub len: u32,
}

#[repr(C)]
pub struct List {
    pub shapes: u32,
    pub texts: u32,
    pub shape: [Shape; SHAPES],
    pub text: [Text; TEXTS],
    pub bytes: [u8; BYTES],
}

#[repr(C)]
pub struct Screen {
    /// Written by the payload: the game's object that holds the screen movie, 0 while not known.
    pub hud: AtomicU64,
    /// Written by the helper: the object whose movie has something of ours in it that may show, 0 for none.
    /// It may differ from `hud`, which the payload may lose or change at any time.
    pub painted: AtomicU64,
    /// Goes up with each tick of the payload. When it stands still the helper hides everything.
    pub beat: AtomicU32,
    /// 1: show the list.
    pub on: AtomicU32,
    /// Odd while the list is being written, another even number after each change.
    pub seq: AtomicU32,
    /// Written by the helper: the `seq` that is on the screen, 0 for nothing.
    pub shown: AtomicU32,
    /// How often it was drawn, and the step that failed (paint.rs), 0 for none.
    pub drawn: AtomicU32,
    pub failed: AtomicU32,
    /// Written by the payload: hide everything, for good. And by the helper once that is so: only then may the hook go.
    pub leave: AtomicU32,
    pub left: AtomicU32,
    /// Written by the helper: how often the movie was not this thread's alone, so nothing was done, for each reason in paint.rs's `mine`.
    pub others: [AtomicU32; 3],
    /// Written by the helper about once a second and after each drawing: the game's free flexible memory in KB.
    pub free_kb: AtomicU32,
    pub list: List,
}

/// The place of [`Screen`] in the shared memory, with the helper's own things for it behind.
pub const SCREEN_BYTES: usize = 0x78000;
