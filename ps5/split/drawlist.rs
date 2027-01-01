//! What the payload wants on the screen: a list of shapes and short texts, in units of a
//! 1920 x 1080 screen. The payload writes it (../mod/src/menu.rs), the helper puts it into
//! the game's own screen movie (paint.rs), tools/drawlist.py makes a picture of it on a computer.
//! Only `core` is used here.
use core::sync::atomic::{AtomicU32, AtomicU64};

pub const SHAPES: usize = 120;
pub const TEXTS: usize = 80;
pub const ICONS: usize = 24;
pub const BYTES: usize = 8192;

/// A box with round corners, or with half its size as `rx` and `ry` an ellipse.
/// Colours are 0xAARRGGBB. `thick` 0: no line around it. A negative `rx` is another kind: [`CROSS`], [`CHECK`],
/// [`FADE`], [`FADE_DOWN`], [`SLANT`].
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

/// Only the two lines from corner to corner.
pub const CROSS: f32 = -1.0;
/// From `fill` at the left to `line` at the right, in [`strips`]: a gradient of the movie's own would need objects
/// that nobody has tried on the PS5.
pub const FADE: f32 = -2.0;
/// The same from the top to the bottom.
pub const FADE_DOWN: f32 = -3.0;
/// A box whose right side leans: its foot is `ry` further left than its top.
pub const SLANT: f32 = -4.0;
/// A tick, drawn as a line.
pub const CHECK: f32 = -5.0;

/// Strips of all fades of a list together; what is over is not drawn.
pub const STRIPS: usize = 120;
/// A strip's least width. Its edges lie on whole dots at 1080, 1440 and 2160 lines, so that none shows between two.
pub const STRIP: f32 = 12.0;

/// How many strips a fade of this length has, and how wide each is.
pub fn strips(length: f32) -> (usize, f32) {
    let wide = if length > 62.0 * STRIP { 3.0 * STRIP } else { STRIP };
    (((length / wide) as usize).clamp(1, 62), wide)
}

/// The colour of strip `i` of `n`, slow at both ends.
pub fn strip_colour(from: u32, to: u32, i: usize, n: usize) -> u32 {
    let t = (i as f32 + 0.5) / n as f32;
    let t = t * t * (3.0 - 2.0 * t);
    [24, 16, 8, 0].into_iter().fold(0, |c, k| {
        let (a, b) = ((from >> k & 255) as f32, (to >> k & 255) as f32);
        c | ((a + (b - a) * t + 0.5) as u32) << k
    })
}

#[allow(dead_code)] // the helper takes anything else for it
pub const LEFT: u32 = 0;
pub const CENTRE: u32 = 1;
pub const RIGHT: u32 = 2;

/// The fonts of the game's own shops, as its screen movie names them (`$font1`; all 40 were looked at on a PS5 for KEYS).
pub const PLAIN: u32 = 1;
pub const HEAD: u32 = 16;
pub const PRICE: u32 = 3;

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
    /// The game's own font of this number: [`PLAIN`], [`HEAD`], [`PRICE`].
    pub font: u32,
    /// Its bytes in [`List::bytes`].
    pub from: u32,
    pub len: u32,
}

/// One of the game's own pictures of the controller's buttons, around (x, y): the class
/// `platform_ps5.input_icons.Main_Button_<number>` in the screen movie (numbers: KEYS' notes, seen there on a PS5).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Icon {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub number: u32,
}
pub const CROSS_BUTTON: u32 = 30;
pub const CIRCLE_BUTTON: u32 = 31;
pub const L1_BUTTON: u32 = 34;
pub const R1_BUTTON: u32 = 36;

/// A picture the game has as a texture, by the numbers of its dictionary and in it. Dictionary 0: none.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Picture {
    pub dictionary: i64,
    pub texture: i32,
    /// Its own size in dots.
    pub wide: u32,
    pub high: u32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[repr(C)]
#[derive(PartialEq)]
pub struct List {
    pub shapes: u32,
    pub texts: u32,
    pub icons: u32,
    pub icon: [Icon; ICONS],
    pub picture: Picture,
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
    /// Written by the helper: why the movie's pictures of buttons do not show (paint.rs), 0 while they do. The payload then draws its own.
    pub no_icons: AtomicU32,
    /// Written by the helper: why the last picture is not there (paint.rs), 0 for none. The rest of the page shows.
    pub no_picture: AtomicU32,
    pub list: List,
}

/// The place of [`Screen`] in the shared memory, with the helper's own things for it behind.
pub const SCREEN_BYTES: usize = 0x78000;
