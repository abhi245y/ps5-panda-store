//! The shop's pages on the PS5's screen. The pages are PandaMart's own (settings/phoneapp.rs):
//! here one of them becomes a list of shapes and texts, which the helper draws in the game
//! (../../split/drawlist.rs, paint.rs). The part `menu`. The player's controller drives it (hands.rs), and a test's keys:
//! `LARP_TEST_KEYS=open@20|down@22|ok@23|back@26|close@30` (seconds after the save is known).
//! Only what is proven on the PS5 can be bought or changed here: [`works`].
use super::channel::SCREEN_AT;
use super::drawlist::*;
use super::hands::{self, Hands};
use crate::shop::look;
use larp_gpu::phonescreen::{self as pages, Page, Row, RowKind};
use larp_hle::settings::{menu as key, ps5 as app, shop};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};

const _: () = assert!(size_of::<Screen>() < SCREEN_BYTES);

// ---- The look: PandaMart's own colours (larp-gpu's phonescreen/page.rs), for a television ----
const PANEL: [f32; 4] = [96.0, 60.0, 900.0, 960.0];
/// The chosen thing's own window beside it; as tall as what is known needs.
const SIDE: [f32; 4] = [1016.0, 60.0, 808.0, 960.0];
const EDGE: f32 = 40.0;
const TOP: f32 = 88.0;
const BACK: u32 = 0xf40b_0c0f;
const INK: u32 = 0xff_ffff;
const NAME: u32 = 0xd2_d6dc;
const PITCH: u32 = 0xd7_dae0;
const SOFT: u32 = 0xb9_bec8;
const DIM: u32 = 0x9e_a4ae;
const GREEN: u32 = 0x3f_ae6a;
const ON_GREEN: u32 = 0x03_160a;
const WARN: u32 = 0xd9_a441;
/// On the light disc of a button.
const ON_LIGHT: u32 = 0xff15_171c;
const HAIR: u32 = 0x24ff_ffff;
const CHOSEN: u32 = 0x38ff_ffff;
const SOLID: u32 = 0xff00_0000;

/// How wide `text` is at `size`, a little more than it will be: the game's own font is not here
/// to measure with. Texts are cut and broken by this.
fn width(text: &str, size: u32, bold: bool) -> f32 {
    let em: f32 = text
        .chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.27,
            ' ' | 'f' | 't' | 'r' | 'I' | '(' | ')' | '-' | '/' => 0.36,
            'm' | 'w' | 'M' | 'W' | '%' | '&' => 0.86,
            'A'..='Z' => 0.65,
            '0'..='9' | '$' => 0.56,
            c if c.is_ascii() => 0.53,
            _ => 0.62,
        })
        .sum();
    // The plain font measured in pictures of the PS5 (2026-12-26): 0.70 to 0.73 of these widths. The bold one is not measured.
    em * size as f32 * if bold { 1.08 } else { 0.8 }
}

/// `text`, cut with "..." to `room`.
fn cut(text: &str, size: u32, bold: bool, room: f32) -> String {
    if width(text, size, bold) <= room {
        return text.to_owned();
    }
    let mut s = text.to_owned();
    while s.pop().is_some() && width(&s, size, bold) + width("...", size, bold) > room {}
    format!("{}...", s.trim_end())
}

/// `text` in lines no wider than `room`.
fn wrap(text: &str, size: u32, room: f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("never empty");
        let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if line.is_empty() || width(&longer, size, false) <= room {
            *line = longer;
        } else {
            lines.push(word.to_owned());
        }
    }
    lines
}

/// The page's words name an Xbox controller's buttons and signs the game's font may lack.
fn words(text: &str) -> String {
    let mut s = text.to_owned();
    for (from, to) in [("Hold Y", "Hold Triangle"), ("hold Y", "hold Triangle"), ("Press A ", "Press X "), (" on your phone", ""), ("phonemod.log", "/data/pandamart/ps5-panda-store.log"), ("\u{b7}", "-"), ("\u{2019}", "'"), ("\u{2026}", "..."),
        // What the PS5 does not offer yet.
        ("Find the airfield under Garages. ", ""), ("Own a business to open the Drugs tab. ", "")] {
        s = s.replace(from, to);
    }
    s
}

/// The movie has the game's own pictures of the buttons (`Screen::no_icons`). If not, they are drawn here.
static ICONS_THERE: AtomicBool = AtomicBool::new(true);

/// A list being made. What does not fit any more is left out, never written beside it.
struct Sheet(Box<List>);

impl Sheet {
    fn new() -> Sheet {
        Sheet(Box::new(List { shapes: 0, texts: 0, icons: 0, icon: [Icon::default(); ICONS], picture: Picture::default(), shape: [Shape::default(); SHAPES], text: [Text::default(); TEXTS], bytes: [0; BYTES] }))
    }

    fn shape(&mut self, s: Shape) {
        if let Some(place) = self.0.shape.get_mut(self.0.shapes as usize) {
            *place = s;
            self.0.shapes += 1;
        }
    }

    fn fill(&mut self, [x, y, w, h]: [f32; 4], r: f32, fill: u32) {
        self.shape(Shape { x, y, w, h, rx: r, ry: r, fill, ..Shape::default() });
    }

    fn ring(&mut self, [x, y, w, h]: [f32; 4], r: f32, line: u32, thick: f32) {
        self.shape(Shape { x, y, w, h, rx: r, ry: r, fill: 0, line, thick });
    }

    fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, fill: u32) {
        self.shape(Shape { x: cx - rx, y: cy - ry, w: rx * 2.0, h: ry * 2.0, rx, ry, fill, ..Shape::default() });
    }

    fn text(&mut self, [x, y, w, h]: [f32; 4], size: u32, colour: u32, align: u32, bold: bool, text: &str) {
        let text = cut(&words(text), size, bold, w);
        let used = self.0.texts.checked_sub(1).map_or(0, |i| (self.0.text[i as usize].from + self.0.text[i as usize].len) as usize);
        if text.is_empty() || self.0.texts as usize == TEXTS || used + text.len() > BYTES {
            return;
        }
        self.0.bytes[used..used + text.len()].copy_from_slice(text.as_bytes());
        self.0.text[self.0.texts as usize] = Text { x, y, w, h, size, colour, align, bold: bold.into(), from: used as u32, len: text.len() as u32 };
        self.0.texts += 1;
    }

    /// The mod's mark, a panda's face, in a circle around (cx, cy).
    fn panda(&mut self, cx: f32, cy: f32, r: f32) {
        const BLACK: u32 = 0xff1c_1c1e;
        const WHITE: u32 = 0xfff8_f8f6;
        self.oval(cx, cy, r, r, SOLID | GREEN);
        for side in [-1.0, 1.0] {
            self.oval(cx + side * 0.5 * r, cy - 0.45 * r, 0.24 * r, 0.24 * r, BLACK);
        }
        self.oval(cx, cy + 0.1 * r, 0.66 * r, 0.57 * r, WHITE);
        for side in [-1.0, 1.0] {
            self.oval(cx + side * 0.25 * r, cy + 0.02 * r, 0.16 * r, 0.19 * r, BLACK);
            self.oval(cx + side * 0.215 * r, cy - 0.02 * r, 0.05 * r, 0.05 * r, WHITE);
        }
        self.oval(cx, cy + 0.25 * r, 0.105 * r, 0.075 * r, BLACK);
    }

    /// A button of the controller with what it does, from `x` on; the place after it.
    fn hint(&mut self, x: f32, y: f32, button: &str, does: &str) -> f32 {
        self.button(x + 14.0, y + 14.0, 14.0, button);
        let w = width(does, 24, false) + 8.0;
        self.text([x + 38.0, y - 2.0, w, 32.0], 24, SOFT, LEFT, false, does);
        x + 38.0 + w + 24.0
    }

    /// A button of the controller: the game's own picture of it, or one like it.
    fn button(&mut self, cx: f32, cy: f32, r: f32, button: &str) {
        let number = match button {
            "X" => CROSS_BUTTON,
            "O" => CIRCLE_BUTTON,
            "L1" => L1_BUTTON,
            _ => R1_BUTTON,
        };
        if ICONS_THERE.load(Relaxed) {
            if let Some(place) = self.0.icon.get_mut(self.0.icons as usize) {
                // 64 of its dots hold a disc of about 60 (KEYS' pictures of the PS5).
                *place = Icon { x: cx, y: cy, size: 2.13 * r, number };
                self.0.icons += 1;
            }
            return;
        }
        if number == L1_BUTTON || number == R1_BUTTON {
            let r = r.min(14.0);
            self.ring([cx - 20.0, cy - r, 40.0, 2.0 * r], 8.0, SOLID | DIM, 2.0);
            return self.text([cx - 26.0, cy - r, 52.0, 2.0 * r], 17, SOFT, CENTRE, false, button);
        }
        self.oval(cx, cy, r, r, SOLID | INK);
        if button == "X" {
            let d = 0.4 * r;
            self.shape(Shape { x: cx - d, y: cy - d, w: 2.0 * d, h: 2.0 * d, rx: CROSS, ry: CROSS, fill: 0, line: ON_LIGHT, thick: 0.2 * r });
        } else {
            self.ring([cx - 0.45 * r, cy - 0.45 * r, 0.9 * r, 0.9 * r], 0.45 * r, ON_LIGHT, 0.2 * r);
        }
    }

    /// A line of text in which "Press X" has the button drawn.
    fn line(&mut self, [x, y, w, h]: [f32; 4], size: u32, colour: u32, text: &str) {
        let text = words(text);
        let Some(rest) = text.strip_prefix("Press X ") else { return self.text([x, y, w, h], size, colour, LEFT, false, &text) };
        let press = 0.9 * width("Press ", size, false);
        let r = 0.5 * size as f32;
        self.text([x, y, press + 8.0, h], size, colour, LEFT, false, "Press");
        self.button(x + press + r, y + 0.5 * h, r, "X");
        let after = press + 2.0 * r + 6.0;
        self.text([x + after, y, w - after, h], size, colour, LEFT, false, rest);
    }
}

const NOTE: u32 = 23;
const NOTE_LINE: f32 = 32.0;
/// Between a row's edge and its words.
const PAD: f32 = 18.0;
/// A note's lines: the same with and without the bar at the side, which takes 22 of the width.
const NOTE_W: f32 = PANEL[2] - 2.0 * EDGE - 22.0 - 2.0 * PAD;

const DETAIL_LINE: f32 = 30.0;

/// How much of a row its value takes, in `room`.
fn value_width(row: &Row, room: f32) -> f32 {
    let value = row.value.as_deref().or(row.tag.as_deref()).map(words);
    value.map_or(if row.more { 24.0 } else { 0.0 }, |v| (width(&v, 25, false) + 8.0).min(room * 0.6))
}

/// The lines under a row's name: one, or up to three when it is too long. More is cut.
fn details(row: &Row) -> Vec<String> {
    let room = NOTE_W - value_width(row, NOTE_W) - 16.0;
    let mut lines = wrap(&words(row.detail.as_deref().unwrap_or_default()), NOTE, room);
    if lines.len() > 3 {
        let rest = lines.split_off(2).join(" ");
        lines.push(cut(&rest, NOTE, false, room));
    }
    lines
}

fn height(row: &Row) -> f32 {
    match row.kind {
        RowKind::Note => 16.0 + NOTE_LINE * wrap(&words(row.detail.as_deref().unwrap_or(&row.label)), NOTE, NOTE_W).len() as f32,
        RowKind::Item | RowKind::Button if row.detail.is_some() => 82.0 + DETAIL_LINE * (details(row).len() as f32 - 1.0),
        RowKind::Item => 62.0,
        RowKind::Button => 66.0,
        RowKind::Header => 44.0,
        RowKind::State => 48.0,
        RowKind::Bar => 66.0,
    }
}

fn row(s: &mut Sheet, row: &Row, chosen: bool, [x, y, w, h]: [f32; 4]) {
    let (left, room) = (x + PAD, w - 2.0 * PAD);
    let value = row.value.as_deref().or(row.tag.as_deref()).map(words);
    let value_w = value_width(row, room);
    let name_w = room - value_w - 16.0;
    match row.kind {
        RowKind::Note => {
            for (i, line) in wrap(&words(row.detail.as_deref().unwrap_or(&row.label)), NOTE, NOTE_W).iter().enumerate() {
                s.text([left, y + 4.0 + i as f32 * NOTE_LINE, room, NOTE_LINE], NOTE, PITCH, LEFT, false, line);
            }
        }
        RowKind::Header => s.text([left, y, room, h], 23, GREEN, LEFT, true, &row.label.to_uppercase()),
        RowKind::State | RowKind::Bar => {
            let line = if row.kind == RowKind::Bar { 40.0 } else { h };
            s.text([left, y, name_w, line], 24, SOFT, LEFT, false, &row.label);
            if let Some(v) = &value {
                s.text([left + room - value_w, y, value_w, line], 25, INK, RIGHT, false, v);
            }
            if row.kind == RowKind::Bar {
                s.fill([left, y + 44.0, room, 8.0], 4.0, 0xff2a_2d34);
                s.fill([left, y + 44.0, (room * row.fill.clamp(0.0, 1.0)).max(8.0), 8.0], 4.0, 0xff9a_a0aa);
            } else {
                s.fill([left, y + h - 1.0, room, 1.0], 0.0, HAIR);
            }
        }
        RowKind::Item | RowKind::Button => {
            let button = row.kind == RowKind::Button;
            let area = [x, y + 3.0, w, h - 6.0];
            let green = button && chosen && !row.disabled;
            if green {
                s.fill(area, 10.0, SOLID | GREEN);
            } else if chosen {
                s.fill(area, 10.0, CHOSEN);
                s.ring(area, 10.0, 0xf0ff_ffff, 3.0);
            } else if button {
                s.ring(area, 10.0, 0x50ff_ffff, 1.5);
            }
            let (name, second, right) = if green { (ON_GREEN, ON_GREEN, ON_GREEN) } else { (if row.disabled { DIM } else if chosen { INK } else { NAME }, DIM, if row.tag.is_some() { DIM } else { INK }) };
            let (top, tall) = if row.detail.is_some() { (y + 8.0, 38.0) } else { (y, h) };
            s.text([left, top, name_w, tall], 27, name, LEFT, false, &row.label);
            if row.detail.is_some() {
                for (i, line) in details(row).iter().enumerate() {
                    s.line([left, y + 44.0 + i as f32 * DETAIL_LINE, name_w, DETAIL_LINE], NOTE, second, line);
                }
            }
            match &value {
                Some(v) => s.text([left + room - value_w, y, value_w, h], 25, right, RIGHT, false, v),
                None if row.more => s.text([left + room - 24.0, y, 24.0, h], 28, DIM, RIGHT, false, ">"),
                None => {}
            }
        }
    }
}

/// What the window beside the page shows.
#[derive(Clone, Debug, Default, PartialEq)]
struct Side {
    key: u32,
    kicker: String,
    title: String,
    price: String,
    owned: Option<String>,
    /// Names and values, and how much of a bar is full.
    facts: Vec<(String, String, Option<f32>)>,
    text: String,
    /// The photograph, once it is in the game (photos.rs): its dictionary and its number there.
    picture: Option<(i64, i32)>,
    /// None yet, and its place says so: beside the other homes the window would jump, and its own page looks unfinished.
    waits: bool,
}

/// The bar's full length: a round number a little above the fastest car of the shop's list.
const FASTEST: f32 = 200.0;

/// `c` with what the game says of it. None when beside its own page there is only the name left to say.
/// `photos`: there are photographs in this run.
fn side(c: app::Chosen, specs: super::specs::Specs, picture: Option<(i64, i32)>, photos: bool) -> Option<Side> {
    let mut facts = Vec::new();
    if let Some(v) = specs.class {
        facts.push(("Class".to_owned(), v.to_owned(), None));
    }
    if let Some(v) = specs.mph {
        facts.push(("Top speed".to_owned(), format!("{v} mph"), Some(v as f32 / FASTEST)));
    }
    if let Some(v) = specs.kg {
        facts.push(("Weight".to_owned(), format!("{} kg", larp_i18n::num(v.into())), None));
    }
    let mut text = Vec::new();
    // The entry's own page has its text, price and lines already.
    if !c.page {
        text.push(c.about);
        for line in &c.lines {
            match line.trim_end_matches('.').split_once(": ") {
                Some((name, value)) if name.len() <= 24 && value.len() <= 28 => facts.push((name.to_owned(), value.to_owned(), None)),
                _ => text.push(line.clone()),
            }
        }
    }
    let (price, owned) = (c.price, c.owned);
    let price = if owned.as_deref() == Some(price.as_str()) || price.starts_with("Owned") { String::new() } else { price };
    let waits = photos && picture.is_none() && c.group == "Homes";
    let bare = c.page && facts.is_empty() && picture.is_none() && !waits;
    (!bare).then(|| Side { key: c.key, kicker: c.group, title: c.name, price, owned, facts, text: text.join(" "), picture, waits })
}

fn beside(s: &mut Sheet, d: &Side) {
    let [px, py, pw, most] = SIDE;
    let (x, w) = (px + EDGE, pw - 2.0 * EDGE);
    let photo = [px + 24.0, py + 28.0, pw - 48.0, (pw - 48.0) * 9.0 / 16.0];
    let head = if d.picture.is_some() || d.waits { photo[1] + photo[3] + 18.0 } else { TOP };
    let facts: f32 = d.facts.iter().map(|f| if f.2.is_some() { 66.0 } else { 48.0 }).sum();
    let begin = head + 98.0 + if d.price.is_empty() && d.owned.is_none() { 0.0 } else { 48.0 };
    let mut lines = wrap(&words(&d.text), NOTE, w / 1.04);
    if d.text.is_empty() {
        lines.clear();
    }
    let room = ((py + most - 28.0 - begin - facts - 18.0) / NOTE_LINE).max(0.0) as usize;
    if lines.len() > room {
        lines.truncate(room);
        if let Some(l) = lines.last_mut() {
            l.push_str("...");
        }
    }
    let text = if lines.is_empty() { 0.0 } else { 18.0 + NOTE_LINE * lines.len() as f32 };
    let tall = (begin + facts + text + 28.0 - py).min(most);
    s.fill([px, py, pw, tall], 18.0, BACK);
    s.fill([px + 18.0, py, pw - 36.0, 4.0], 0.0, SOLID | GREEN);
    if d.picture.is_some() || d.waits {
        s.fill(photo, 0.0, 0xff15_171c);
    }
    if d.waits {
        let say = "No photograph yet";
        let wide = width(say, 24, false);
        s.text([photo[0] + (photo[2] - wide) / 2.0, photo[1] + photo[3] / 2.0 - 17.0, wide + 8.0, 34.0], 24, DIM, LEFT, false, say);
    }
    if let Some((dictionary, texture)) = d.picture {
        s.0.picture = Picture { dictionary, texture, wide: super::photos::WIDE, high: super::photos::HIGH, x: photo[0], y: photo[1], w: photo[2], h: photo[3] };
    }
    s.text([x, head, w, 30.0], 23, GREEN, LEFT, false, &d.kicker);
    s.text([x, head + 30.0, w, 52.0], 38, INK, LEFT, true, &d.title);
    let mut y = head + 94.0;
    if !d.price.is_empty() || d.owned.is_some() {
        s.text([x, y, w * 0.6, 40.0], 30, INK, LEFT, false, &d.price);
        if let Some(o) = &d.owned {
            s.text([x + w * 0.6, y, w * 0.4, 40.0], 24, GREEN, RIGHT, false, o);
        }
        y += 48.0;
    }
    s.fill([x, y, w, 1.0], 0.0, HAIR);
    y += 4.0;
    for (name, value, full) in &d.facts {
        let r = Row { value: Some(value.clone()), fill: full.unwrap_or(0.0), ..Row::of(if full.is_some() { RowKind::Bar } else { RowKind::State }, None, name.clone()) };
        let h = height(&r);
        if y + h > py + tall {
            break;
        }
        row(s, &r, false, [x - PAD, y, w + 2.0 * PAD, h]);
        y += h;
    }
    for (i, line) in lines.iter().enumerate() {
        s.text([x, y + 14.0 + NOTE_LINE * i as f32, w, NOTE_LINE], NOTE, PITCH, LEFT, false, line);
    }
}

/// The page as a list for the screen, with the chosen thing's window beside it.
fn sheet(page: &Page, aside: Option<&Side>) -> Box<List> {
    let mut s = Sheet::new();
    let [px, py, pw, ph] = PANEL;
    let (x, w) = (px + EDGE, pw - 2.0 * EDGE);
    s.fill(PANEL, 18.0, BACK);
    s.fill([px + 18.0, py, pw - 36.0, 4.0], 0.0, SOLID | GREEN);
    // Where we are, and the money when the mod knows it.
    let money_w = page.money.as_deref().map_or(0.0, |m| width(m, 26, false) + 8.0);
    if let Some(m) = &page.money {
        s.text([x + w - money_w, TOP, money_w, 34.0], 26, INK, RIGHT, false, m);
    }
    if let Some(k) = &page.kicker {
        s.text([x, TOP, w - money_w - 20.0, 30.0], 23, GREEN, LEFT, false, k);
    }
    // On every page while a test's prices are read (shopconfig.rs), so that no picture of them passes for the real ones.
    let test_w = if crate::shopconfig::test_prices() { width("TEST PRICES", 26, true) + 8.0 } else { 0.0 };
    if test_w > 0.0 {
        s.text([x + w - test_w, TOP + 44.0, test_w, 34.0], 26, WARN, RIGHT, true, "TEST PRICES");
    }
    let mark = if page.title_mark { 62.0 } else { 0.0 };
    if page.title_mark {
        s.panda(x + 24.0, TOP + 60.0, 24.0);
    }
    s.text([x + mark, TOP + 32.0, w - mark - if test_w > 0.0 { test_w + 20.0 } else { 0.0 }, 56.0], 42, INK, LEFT, true, &page.title);
    let mut y = TOP + 100.0;
    if !page.tabs.is_empty() {
        let gap = 20.0;
        let wide: Vec<f32> = page.tabs.iter().map(|t| width(t, 23, false)).collect();
        // L1 and R1 at the ends, the tabs between them; so many that the chosen one shows.
        let room = w - 2.0 * 58.0;
        let mut from = 0;
        while from < page.tab && wide[from..=page.tab.min(wide.len() - 1)].iter().map(|t| t + gap).sum::<f32>() > room {
            from += 1;
        }
        for (at, name) in [(x, "L1"), (x + w - 40.0, "R1")] {
            s.button(at + 20.0, y + 18.0, 18.0, name);
        }
        let mut at = x + 58.0;
        for (i, name) in page.tabs.iter().enumerate().skip(from) {
            if at + wide[i] > x + 58.0 + room {
                break;
            }
            s.text([at, y, wide[i] + 6.0, 36.0], 23, if i == page.tab { INK } else { DIM }, LEFT, false, name);
            if i == page.tab {
                s.fill([at, y + 38.0, wide[i], 3.0], 0.0, SOLID | GREEN);
            }
            at += wide[i] + gap;
        }
        y += 50.0;
    }
    s.fill([x, y, w, 1.0], 0.0, HAIR);
    y += 12.0;
    // The foot, and the shop's answer above it.
    let foot = py + ph - 62.0;
    let mut end = foot - 14.0;
    s.fill([x, foot - 8.0, w, 1.0], 0.0, HAIR);
    let mut at = x;
    if page.chosen.and_then(|i| page.rows.get(i)).is_some_and(|r| !r.disabled && matches!(r.kind, RowKind::Item | RowKind::Button)) {
        at = s.hint(at, foot + 10.0, "X", "Select");
    }
    at = s.hint(at, foot + 10.0, "O", if page.title_mark { "Close" } else { "Back" });
    if page.jumps {
        s.button(at + 14.0, foot + 24.0, 14.0, "L1");
        at = s.hint(at + 38.0, foot + 10.0, "R1", "Skip");
    }
    if let Some(f) = page.footer.as_deref().filter(|_| at < x + w - 120.0) {
        s.text([at, foot + 8.0, x + w - at, 32.0], 22, DIM, RIGHT, false, f);
    }
    if let Some(n) = &page.notice {
        // Large, and green for a purchase (run "homes": small and grey it was not seen). Green only for that: whatever else is said
        // may be a failure in words that `notice_refused` does not know.
        let lines = wrap(&words(n), 26, w - 48.0);
        let lines = &lines[..lines.len().min(4)];
        let h = 28.0 + 36.0 * lines.len() as f32;
        let (back, edge) = edges(n, page.notice_refused);
        end -= h + 8.0;
        s.fill([x, end + 8.0, w, h], 10.0, back);
        s.ring([x, end + 8.0, w, h], 10.0, SOLID | edge, 3.0);
        for (i, line) in lines.iter().enumerate() {
            s.text([x + 24.0, end + 22.0 + 36.0 * i as f32, w - 48.0, 36.0], 26, INK, LEFT, false, line);
        }
    }
    // The rows from the first one that lets the chosen one be seen, with one more after it.
    let gap = 4.0;
    let tall: Vec<f32> = page.rows.iter().map(|r| height(r) + gap).collect();
    let all: f32 = tall.iter().sum();
    let chosen = page.chosen.unwrap_or(0).min(page.rows.len().saturating_sub(1));
    let below = (chosen + 1).min(page.rows.len().saturating_sub(1));
    let mut first = 0;
    while first < chosen && tall[first..=below].iter().sum::<f32>() > end - y {
        first += 1;
    }
    let bar = all > end - y;
    let rows_w = if bar { w - 22.0 } else { w };
    let (begin, mut seen) = (y, 0.0);
    for (i, r) in page.rows.iter().enumerate().skip(first) {
        if y + tall[i] - gap > end {
            break;
        }
        row(&mut s, r, page.chosen == Some(i), [x, y, rows_w, tall[i] - gap]);
        y += tall[i];
        seen += tall[i];
    }
    if bar && all > 0.0 {
        let track = end - begin;
        let above: f32 = tall[..first].iter().sum();
        s.fill([x + w - 6.0, begin, 6.0, track], 3.0, HAIR);
        s.fill([x + w - 6.0, begin + track * above / all, 6.0, (track * seen / all).max(24.0)], 3.0, SOLID | DIM);
    }
    if let Some(d) = aside {
        beside(&mut s, d);
    }
    s.0
}

// ---- Onto the shared memory ----

fn screen() -> Option<*mut Screen> {
    let c = super::outside::base()?;
    // SAFETY: the mapping has SHARED_BYTES.
    Some(unsafe { c.add(SCREEN_AT) }.cast())
}

/// Gives the helper another list, or none.
fn publish(list: Option<&List>) {
    let Some(s) = screen() else { return };
    // SAFETY: the list is ours to write while `seq` is odd; the helper looks at `seq` before and after it copies.
    unsafe {
        let Some(list) = list else {
            (*s).on.store(0, Release);
            return;
        };
        let n = (*s).seq.load(Relaxed);
        (*s).seq.store(n | 1, Relaxed);
        std::sync::atomic::fence(Release);
        std::ptr::copy_nonoverlapping(list, &raw mut (*s).list, 1);
        (*s).seq.store((n | 1).wrapping_add(1).max(2), Release);
        (*s).on.store(1, Release);
    }
}

// Offsets in the PS5's 01.002.001 (KEYS' notes, seen again in the memory copies of 2026-12-25).
/// The game's list of screen movies: +0x1c how many, +0x20 the array.
const MOVIES: usize = 0xe76_f4d0;
/// The file that the game's own on-screen display comes from, as its name says it.
const HUD_FILE: &[u8] = b",824569,";

/// The object by which the game takes its on-screen display's movie; of several the one with the most in it.
///
/// # Safety
/// On the work thread within a tick.
unsafe fn find_hud(image: usize) -> u64 {
    // SAFETY: `look` copies through the kernel and gives zeroes for what is not there.
    unsafe {
        let p = |at: usize| if at & 7 == 0 && (0x40_0000..1 << 47).contains(&at) { look::<usize>(at) } else { 0 };
        let list = p(image + MOVIES);
        if list == 0 {
            return 0;
        }
        let (n, entries) = (look::<u32>(list + 0x1c) as usize, p(list + 0x20));
        let (mut best, mut most) = (0, 9);
        for i in 0..if entries == 0 { 0 } else { n.min(64) } {
            let hud = match p(entries + 8 * i) { 0 => 0, e => p(e + 0x1348) };
            let holder = if hud == 0 { 0 } else { p(hud + 0xc0) };
            let name = match if holder == 0 { 0 } else { p(holder + 0x48) } { 0 => 0, info => look::<usize>(info + 0x68) };
            if name < 0x40_0000 {
                continue;
            }
            // In two steps: what lies behind the end of its page may not be there.
            let (at, mut name) = (name, [0u8; 96]);
            let (first, rest) = name.split_at_mut((4096 - at % 4096).min(96));
            if !super::outside::read(at, first) || !first.contains(&0) && !super::outside::read(at + first.len(), rest) {
                continue;
            }
            if !name.split(|&b| b == 0).next().is_some_and(|n| n.windows(HUD_FILE.len()).any(|w| w == HUD_FILE)) {
                continue;
            }
            let full = [0x58, 0xd8, 0].into_iter().fold(holder, |at, step| if at == 0 { 0 } else { p(at + step) });
            let children = if full == 0 { 0 } else { look::<u32>(full + 0xe0) };
            if children > most {
                (best, most) = (hud as u64, children);
            }
        }
        best
    }
}

/// What the displays' one heap has given out, in bytes, and of this movie how many versions of its tree there are and
/// how many were freed. The game closes a version when a screen changed, its drawing thread takes it, and the close
/// after that frees what was drawn: 3 to 5 at a time is the game's own usual.
///
/// # Safety
/// On the work thread within a tick.
unsafe fn display_use(hud: usize) -> (u64, u64, u64) {
    // SAFETY: as in `find_hud`.
    unsafe {
        let p = |at: usize| if at & 7 == 0 && (0x40_0000..1 << 47).contains(&at) { look::<usize>(at) } else { 0 };
        let holder = if hud == 0 { 0 } else { p(hud + 0xc0) };
        if holder == 0 {
            return (0, 0, 0);
        }
        let tree = holder + 0x5330;
        let heap = p(tree + 0x28);
        let books = if heap == 0 { 0 } else { p(heap + 0xa8) };
        let (next, freed) = (p(tree + 0x138) as u64, p(tree + 0x140) as u64);
        (if books == 0 { 0 } else { p(books + 0x238) as u64 }, next.saturating_sub(freed + 1), freed)
    }
}

// ---- What a test presses ----

/// What an entry's button may ask the shop for. The parts behind the others are not on the PS5 yet: the shop does not list
/// them, and no press reaches them by mistake.
fn works(asked: Option<u32>) -> bool {
    asked.is_some_and(crate::shop::works)
}

/// Whether this press may go to the pages. `group`: the home page's cursor is on one; its other rows switch the prices
/// off and open the PC's text list. `button`: what the one under the cursor asks for.
fn allowed(act: u32, level: &str, group: bool, button: Option<u32>) -> bool {
    act & key::CONFIRM == 0 || level == "List" || level == "Home" && group || level == "Item" && works(button)
}

/// Whether the parts that buy are loaded: without them nobody would take the wish up.
static BUYING: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| ["buy", "shopmoney"].iter().all(|p| crate::shop::named(p)));

/// The rows whose press [`left_out`] leaves out say so, and do not look as if they worked.
fn locked(page: &mut Page, level: &str, buttons: &[Option<u32>], buying: bool) {
    // After the home page's groups come its settings: the first without an arrow, and all below it.
    let mut settings = false;
    let mut buttons = buttons.iter();
    for r in &mut page.rows {
        settings |= level == "Home" && r.kind == RowKind::Item && !r.more;
        let button = if r.kind == RowKind::Button { buttons.next().copied().flatten() } else { None };
        if r.kind == RowKind::Button && !allowed(key::CONFIRM, level, false, button) || settings && r.kind == RowKind::Item {
            r.disabled = true;
            r.detail = Some("Not in this test version yet".to_owned());
        } else if !buying && button.is_some_and(crate::shop::sells) {
            r.disabled = true;
            r.detail = Some("Buying is off in this test".to_owned());
        }
    }
}

/// The open page's level for [`allowed`] and [`locked`], none under a page of its own, and its buttons.
fn page_now() -> (String, Vec<Option<u32>>, Option<u32>) {
    let (buttons, on) = app::buttons_here();
    let level = if app::special() { String::new() } else { shop::phone_app().1 };
    let on = buttons.get(on).copied().flatten();
    (level, buttons, on)
}

fn named(name: &str) -> Option<u32> {
    Some(match name {
        "up" => key::UP,
        "down" => key::DOWN,
        "left" => key::LEFT,
        "right" => key::RIGHT,
        "ok" => key::CONFIRM,
        "back" => key::BACK,
        "l1" => key::PREV_PAGE,
        "r1" => key::NEXT_PAGE,
        "open" => OPEN,
        "close" => CLOSE,
        _ => return None,
    })
}
const OPEN: u32 = 1 << 30;
const CLOSE: u32 = 1 << 31;

/// `<key>@<seconds>|...` in the order of time, the next one last.
#[cfg(any(test, feature = "testing"))]
fn keys(text: &str) -> Vec<(u64, u32)> {
    let mut v: Vec<(u64, u32)> = text
        .split('|')
        .filter(|p| !p.trim().is_empty())
        .filter_map(|p| {
            let r = p.trim().split_once('@').and_then(|(k, s)| Some(((s.trim().parse::<f32>().ok().filter(|s| (0.0..=600.0).contains(s))? * 1000.0) as u64, named(k.trim())?)));
            if r.is_none() {
                tracing::warn!("menu: not understood: {p}");
            }
            r
        })
        .collect();
    v.sort_by_key(|k| std::cmp::Reverse(k.0));
    v
}

/// What a player reads once, before the shop opens for the first time. A file says that it was read.
const FIRST: [&str; 5] = [
    "This is an early test version, so errors can happen.",
    "What you buy goes into your save when the game next saves, and the money really leaves your story balance.",
    "Before PandaMart starts, it copies your saves to the folder /data/pandamart/saves on the console.",
    "To go back, close the game and put that copy back. The README shows you how.",
    "PandaMart is for story mode only. Never use it online.",
];
fn first_file() -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(super::FOLDER_HERE.get()?).join("first-page-read"))
}
static FIRST_READ: std::sync::LazyLock<AtomicBool> = std::sync::LazyLock::new(|| AtomicBool::new(first_file().is_none_or(|f| f.exists())));
fn first_page() -> Page {
    let mut rows: Vec<Row> = FIRST.iter().map(|t| Row { detail: Some((*t).to_owned()), ..Row::of(RowKind::Note, None, "") }).collect();
    rows.push(Row::of(RowKind::Button, None, "Go to the shop"));
    Page { kicker: Some("PandaMart".into()), title: "Before you start".into(), chosen: Some(rows.len() - 1), rows, ..Page::default() }
}

struct State {
    began: Option<u64>,
    keys: Vec<(u64, u32)>,
    number: u64,
    next_find: u64,
    next_free: u64,
    next_side: u64,
    side: Option<Side>,
    /// What the helper has, or none: a page can change where nobody sees it, and each drawing costs.
    last: Option<Box<List>>,
    /// What the button under the cursor asked for when the page was last drawn: the player presses that one.
    drawn: Option<u32>,
    /// Whose page that was.
    drawn_for: [u64; 3],
    told: (u32, u32),
    hands: Hands,
    next_look: u64,
    /// Since when the helper has not drawn the newest list, although the menu is open.
    behind: Option<u64>,
    /// When something to buy was last asked for.
    asked: u64,
}
static STATE: Mutex<State> = Mutex::new(State { began: None, keys: Vec::new(), number: 0, next_find: 0, next_free: 0, next_side: 0, side: None, last: None, drawn: None, drawn_for: [0; 3], told: (0, 0), hands: Hands::NEW, next_look: 0, behind: None, asked: 0 });
/// How many lists were given to the helper.
pub static LISTS: AtomicU64 = AtomicU64::new(0);

/// Whether this press may not go to the pages: nothing proven is under the cursor, or a purchase is still under way.
/// Kept until that one is over it would buy a second time.
fn left_out(image: usize, st: &mut State, act: u32, now: u64) -> bool {
    if act & key::CONFIRM == 0 {
        return false;
    }
    if !FIRST_READ.swap(true, Relaxed) {
        if let Some(Err(why)) = first_file().map(|f| std::fs::write(f, "")) {
            tracing::warn!("menu: the first page will come again: {why}");
        }
        st.number = u64::MAX; // the shop is drawn next
        return true;
    }
    let (level, _, on) = page_now();
    let on = on.filter(|_| on == st.drawn);
    if !allowed(act, &level, app::on_a_group(), on) {
        tracing::info!("menu: a press on \"{}\" ({level}) is left out: not on the PS5 yet", shop::phone_app().2);
        return true;
    }
    if on.is_some_and(crate::shop::sells) && level == "Item" {
        if !*BUYING {
            tracing::info!("menu: a press on \"{}\" is left out: the parts that buy are not loaded", shop::phone_app().2);
            return true;
        }
        if shop::asked() || !crate::shop::settled() || st.asked != 0 && now < st.asked + 1_000 {
            tracing::info!("menu: a press on \"{}\" is left out: the last purchase is not over", shop::phone_app().2);
            return true;
        }
        // SAFETY: on the work thread within a tick.
        if unsafe { crate::shop::who(image) } != st.drawn_for {
            tracing::info!("menu: a press on \"{}\" is left out: the page was another player's", shop::phone_app().2);
            return true;
        }
    }
    false
}

/// Gives the pages these keys. What they ask for with it is the wish of the player whose page it is.
fn input(st: &mut State, keys: u32, now: u64) {
    if !FIRST_READ.load(Relaxed) && keys & key::BACK == 0 {
        return;
    }
    let before = shop::asked();
    app::input(keys);
    if !before && shop::asked() {
        st.asked = now;
        crate::shop::pressed(st.drawn_for);
    }
}

/// The player's controller: opens and closes the menu, and drives it while it shows.
fn by_hand(image: usize, st: &mut State, p: &super::pad::Pad, now: u64) {
    let (Some(s), held) = (screen(), p.held.load(Acquire)) else { return };
    let toggled = st.hands.opens(held);
    // SAFETY: on the work thread within a tick.
    let leisure = |st: &mut State| {
        st.next_look = now + 200;
        unsafe { hands::at_leisure(image) }
    };
    if !app::is_open() {
        if !toggled {
        } else if !leisure(st) {
            shop::status("PandaMart opens only while you are on foot, and not during a scene.");
        } else {
            tracing::info!("pad: the menu opens");
            p.pressed.store(0, Relaxed); // nothing from the last time
            st.hands.forget(u32::MAX);
            st.behind = None;
            app::open();
        }
    } else if toggled || now >= st.next_look && !leisure(st) {
        tracing::info!("pad: the menu closes: {}", if toggled { "asked to" } else { "the player is needed" });
        app::close();
    }
    p.want.store(u32::from(app::is_open()), Release);
    if !app::is_open() {
        return;
    }
    // A press is for the page the player sees. While the newest one is not drawn the directions wait, but a Cross is dropped:
    // it was for the page before, and would count for a thing on this one, at worst for "Buy".
    // SAFETY: atomics in the mapped memory.
    let (on, shown, seq) = unsafe { ((*s).on.load(Acquire) == 1, (*s).shown.load(Acquire), (*s).seq.load(Acquire)) };
    if !on || shown != seq {
        p.pressed.fetch_and(!hands::CROSS, AcqRel);
        if now > *st.behind.get_or_insert(now) + 2_000 {
            tracing::warn!("pad: the menu closes: it does not show");
            app::close();
            p.want.store(0, Release);
        }
        return;
    }
    st.behind = None;
    let mut pressed = p.pressed.swap(0, AcqRel);
    let held = p.held.load(Acquire); // after `pressed`: what went down is in it
    app::freshen(); // a new price, before anybody says yes to the old one
    // Also the page may have come between the press and this tick, or just before the press (pad.rs, `cross`).
    let seen = p.cross.load(Relaxed) == seq && pages::number() == st.number;
    if pressed & hands::CROSS != 0 && (!seen || left_out(image, st, key::CONFIRM, now)) {
        pressed &= !hands::CROSS;
        st.hands.forget(hands::CROSS);
    }
    for buttons in st.hands.down(pressed, held) {
        input(st, hands::keys(buttons), now);
    }
    // The circle on the first page closes it.
    p.want.store(u32::from(app::is_open()), Release);
}

/// On every tick of the part `menu`.
pub(crate) fn tick(image: usize) {
    let Some(s) = screen() else { return };
    // SAFETY: atomics in the mapped memory, here and below.
    unsafe { (*s).beat.fetch_add(1, Release) };
    if image == 0 || !crate::shop::save_known() {
        // The beat goes on, so the helper must be told.
        if let Some(p) = hands::pad() {
            p.want.store(0, Release);
            p.door.store(0, Release);
            p.choose.store(0, Release);
            p.pressed.store(0, Release);
        }
        if app::is_open() {
            // No press from this save for the next one.
            app::close();
            publish(None);
            if let Ok(mut st) = STATE.try_lock() {
                st.last = None;
            }
        }
        return;
    }
    let now = crate::shop::now_ms();
    let Ok(mut st) = STATE.try_lock() else { return };
    let began = match st.began {
        Some(b) => b,
        None => {
            pages::only_pages();
            app::only_a_part();
            #[cfg(feature = "testing")]
            {
                st.keys = keys(&larp_core::given::var("LARP_TEST_KEYS").unwrap_or_default());
                tracing::info!("menu: {} keys", st.keys.len());
            }
            *st.began.insert(now)
        }
    };
    if now >= st.next_find {
        st.next_find = now + 1_000;
        // SAFETY: on the work thread within a tick.
        let hud = unsafe { find_hud(image) };
        // SAFETY: as above.
        let was = unsafe { (*s).hud.swap(hud, AcqRel) };
        if was != hud {
            tracing::info!("menu: the game's on-screen display is at {hud:#x} (was {was:#x})");
        }
    }
    let mut act = 0;
    if st.keys.last().is_some_and(|k| now - began >= k.0) {
        act = st.keys.pop().map_or(0, |k| k.1);
    }
    match act {
        OPEN => app::open(),
        CLOSE => app::close(),
        _ if act != 0 && app::is_open() => {
            if left_out(image, &mut st, act, now) {
                act = 0;
            }
            input(&mut st, act, now);
            // Let go again at once: a key held would repeat.
            app::input(0);
        }
        _ => {}
    }
    if let Some(p) = hands::pad() {
        st.hands.tell(p, now);
        if *hands::ON {
            by_hand(image, &mut st, p, now);
            // SAFETY: on the work thread within a tick.
            st.hands.at_door(p, !app::is_open() && shop::door_is_hold(), || unsafe { hands::at_leisure(image) });
            st.hands.choose(p, !app::is_open() && shop::chooser_on(), shop::note_chooser);
        }
    }
    super::specs::tick(image, now);
    if app::is_open() {
        app::freshen();
    }
    // SAFETY: an atomic in the mapped memory.
    let icons = unsafe { (*s).no_icons.load(Acquire) } == 0;
    let changed = ICONS_THERE.swap(icons, Relaxed) != icons;
    let moved = pages::number() != st.number;
    // The window beside it changes also by itself: takings, a vehicle's values that were not read yet.
    let look_again = app::is_open() && (changed || now >= st.next_side);
    if moved || look_again {
        st.next_side = now + 500;
        let (number, page) = pages::page();
        st.number = number;
        let mut page = page.filter(|p| !p.home_icon);
        let first = page.is_some() && !FIRST_READ.load(Relaxed);
        if let Some(p) = &mut page {
            let (level, buttons, on) = page_now();
            locked(p, &level, &buttons, *BUYING);
            st.drawn = on;
            if moved {
                // Not when the same page is only looked at again: a press on it may be on its way.
                // SAFETY: on the work thread within a tick.
                st.drawn_for = unsafe { crate::shop::who(image) };
            }
        }
        if first {
            (page, st.drawn) = (Some(first_page()), None);
        }
        // SAFETY: on the work thread within a tick.
        let beside = page.as_ref().filter(|_| !first).and_then(|_| app::at_cursor()).map(|c| unsafe { (super::specs::of(image, c.key), c) }).and_then(|(v, c)| {
            let picture = super::photos::show(image, c.key);
            side(c, v, picture, super::photos::any())
        });
        if moved || changed || beside != st.side {
            st.side = beside.clone();
            let list = page.map(|p| sheet(&p, beside.as_ref()));
            if list != st.last {
                #[cfg(feature = "fakegame")]
                if let Some(l) = &list {
                    dump(l, beside.filter(|b| b.picture.is_some()).and_then(|_| app::at_cursor()).and_then(|c| c.picture));
                }
                publish(list.as_deref());
                LISTS.fetch_add(1, Relaxed);
                st.last = list;
            }
        }
    }
    // SAFETY: as above.
    let (told, free) = unsafe { (((*s).drawn.load(Relaxed), (*s).failed.load(Relaxed)), (*s).free_kb.load(Relaxed)) };
    if told != st.told {
        tracing::info!("menu: drawn {} times, failed at step {}, free memory {free} KB", told.0, told.1);
        // SAFETY: atomics as above.
        let (icons, picture) = unsafe { ((*s).no_icons.load(Relaxed), (*s).no_picture.load(Relaxed)) };
        if icons != 0 || picture != 0 {
            tracing::info!("menu: the game's own button pictures {}, the last photograph {}", match icons { 0 => "show".to_owned(), n => format!("are not there ({n})") }, ["shows", "was refused", "is one too many"][picture.min(2) as usize]);
        }
        st.told = told;
    }
    if now >= st.next_free && free != 0 {
        // Whether what a drawing took comes back: only the running game can say.
        // SAFETY: on the work thread within a tick.
        let (used, versions, freed) = unsafe { display_use((*s).hud.load(Relaxed) as usize) };
        tracing::info!("menu: free memory {free} KB, all displays use {} KB, {versions} versions of this one kept, {freed} given back", used / 1024);
        st.next_free = now + 2_000;
    }
}

/// The list as text, for tools/drawlist.py.
#[cfg(any(test, feature = "fakegame"))]
pub fn written(l: &List) -> String {
    use std::fmt::Write;
    let mut o = String::new();
    for s in &l.shape[..l.shapes as usize] {
        let _ = writeln!(o, "S {} {} {} {} {} {} {:08x} {:08x} {}", s.x, s.y, s.w, s.h, s.rx, s.ry, s.fill, s.line, s.thick);
    }
    for i in &l.icon[..l.icons as usize] {
        let _ = writeln!(o, "I {} {} {} {}", i.x, i.y, i.size, i.number);
    }
    for t in &l.text[..l.texts as usize] {
        let text = std::str::from_utf8(&l.bytes[t.from as usize..(t.from + t.len) as usize]).unwrap_or("?");
        let _ = writeln!(o, "T {} {} {} {} {} {:06x} {} {} {text}", t.x, t.y, t.w, t.h, t.size, t.colour, t.align, t.bold);
    }
    o
}

/// `PS5_LISTS=<folder>`: each list into a file there.
#[cfg(feature = "fakegame")]
fn dump(l: &List, picture: Option<std::path::PathBuf>) {
    if let Some(dir) = std::env::var_os("PS5_LISTS") {
        let n = LISTS.load(Relaxed);
        let _ = std::fs::write(std::path::Path::new(&dir).join(format!("list-{n:03}.txt")), written(l) + &picture.map_or(String::new(), |p| format!("P {} {} {} {} {}\n", l.picture.x, l.picture.y, l.picture.w, l.picture.h, p.display())));
    }
}

/// The notice's ground and edge.
fn edges(notice: &str, refused: bool) -> (u32, u32) {
    match (refused, notice.contains(" is now yours") || notice.contains("PandaMart is yours")) {
        (true, _) => (0xff15_171c, WARN),
        (_, true) => (0xff12_2a1c, GREEN),
        _ => (0xff15_171c, 0x6a_6f78),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long_page(chosen: usize) -> Page {
        let rows = (0..300).map(|i| Row { detail: (i % 3 == 0).then(|| "In stock & <new>".into()), value: Some(format!("${i},000")), ..Row::item(None, format!("Item number {i} with a very long name that cannot fit on one line of the page at all")) }).collect();
        Page { title: "Cars".into(), rows, chosen: Some(chosen), kicker: Some("300 listings".into()), footer: Some("1 of 300".into()), tabs: (0..8).map(|i| format!("Businesses {i}")).collect(), tab: chosen % 8, notice: Some("Sold. ".repeat(60)), ..Page::default() }
    }

    fn long_side(n: usize) -> Side {
        Side {
            key: 7,
            kicker: "Cars".into(),
            title: "A very long name of a thing ".repeat(4),
            price: if n % 2 == 0 { "$1,234,567".into() } else { String::new() },
            owned: (n % 3 == 0).then(|| "Yours x2".into()),
            facts: (0..n % 9).map(|i| (format!("Fact {i}"), "V".repeat(40), (i % 2 == 0).then_some(3.0))).collect(),
            text: "Words of the shop. ".repeat(n % 100),
            picture: (n % 4 < 2).then_some((9, 1)),
            waits: n % 4 == 2,
        }
    }

    fn whole(l: &List) {
        assert!((l.shapes as usize) < SHAPES && (l.texts as usize) < TEXTS, "{} shapes, {} texts", l.shapes, l.texts);
        let within = |x: f32, y: f32, w: f32, h: f32| [PANEL, SIDE].iter().any(|[px, py, pw, ph]| x >= *px && y >= *py && x + w <= px + pw + 0.1 && y + h <= py + ph + 0.1);
        for i in &l.icon[..l.icons as usize] {
            assert!(within(i.x - i.size / 2.0, i.y - i.size / 2.0, i.size, i.size), "{i:?}");
        }
        for s in &l.shape[..l.shapes as usize] {
            assert!(s.w > 0.0 && s.h > 0.0 && within(s.x, s.y, s.w, s.h), "{s:?}");
        }
        for t in &l.text[..l.texts as usize] {
            let text = std::str::from_utf8(&l.bytes[t.from as usize..(t.from + t.len) as usize]).unwrap();
            assert!(within(t.x, t.y, t.w, t.h), "{t:?} {text}");
            assert!(width(text, t.size, t.bold != 0) <= t.w + 0.1, "{text}");
        }
    }

    #[test]
    fn a_long_help_line_goes_on_in_a_second_one() {
        let row = |about: &str| Row { detail: Some(about.into()), value: Some("$1,200".into()), ..Row::item(None, "Buy tool cabinet") };
        let long = "A red tool cabinet with a socket set, a tool board with hand tools, and a trolley jack.";
        assert_eq!((details(&row(long)).join(" "), height(&row(long))), (long.to_owned(), 112.0));
        assert_eq!(height(&row("A vice and a bench grinder on the workbench.")), 82.0);
        // Measured with the PS5's words, which are longer.
        let fridge = "A fridge with food in it. Hold Y at it to eat: 15 minutes pass and your health fills up.";
        assert_eq!(details(&row(fridge)).join(" "), fridge.replace("Hold Y", "Hold Triangle"));
        assert!(details(&row(&long.repeat(4))).len() == 3 && details(&row(&long.repeat(4)))[2].ends_with("..."));
    }

    #[test]
    fn only_a_purchase_is_green() {
        assert_eq!(edges("Star Point House is now yours, for $1,650,000.", false).1, GREEN);
        assert_eq!(edges("Welcome back, Chairman. PandaMart is yours for $500,000,000.", false).1, GREEN);
        for n in ["$4,400 could not be returned.", "PandaMart could not save your purchases. Check the save folder and disk space.", "Buying a car."] {
            assert_eq!(edges(n, false).1, 0x6a_6f78, "{n}");
        }
        assert_eq!(edges("Star Point House not bought.", true).1, WARN);
    }

    #[test]
    fn every_place_in_a_long_list_fits_and_shows_the_chosen_row() {
        for chosen in (0..300).step_by(7).chain([298, 299]) {
            let l = sheet(&long_page(chosen), Some(&long_side(chosen)));
            whole(&l);
            let shown = written(&l);
            assert!(shown.contains(&format!("Item number {chosen} ")), "{chosen}:\n{shown}");
        }
    }

    #[test]
    fn an_empty_page_and_odd_rows_fit_too() {
        whole(&sheet(&Page::default(), None));
        let rows = [RowKind::Note, RowKind::Header, RowKind::State, RowKind::Bar, RowKind::Button]
            .map(|k| Row { value: Some("V".repeat(90)), detail: Some("Hold Y at its door. ".repeat(20)), fill: 7.0, ..Row::of(k, None, "L".repeat(90)) });
        let l = sheet(&Page { rows: rows.into(), title: "T".repeat(200), money: Some("$1,234,567".into()), ..Page::default() }, None);
        whole(&l);
        assert!(written(&l).contains("Hold Triangle") && !written(&l).contains("Hold Y"));
    }

    #[test]
    fn the_button_is_drawn_not_written() {
        let r = Row { detail: Some("Press A to switch".into()), ..Row::of(RowKind::Item, None, "Price") };
        let l = sheet(&Page { rows: vec![r], chosen: Some(0), ..Page::default() }, None);
        whole(&l);
        let w = written(&l);
        assert!(w.contains(" Press\n") && w.contains(" to switch\n") && !w.contains(" X"), "{w}");
        assert_eq!(l.icon[..l.icons as usize].iter().filter(|i| i.number == CROSS_BUTTON).count(), 2, "in the row and in the foot");
    }

    #[test]
    fn beside_an_entrys_own_page_only_the_price_is_said_again() {
        let c = app::Chosen { key: 1, name: "Comet".into(), group: "Cars".into(), price: "$100".into(), owned: None, about: "A car.".into(), lines: vec!["Doors: 2.".into(), "It is fast.".into()], picture: None, page: false };
        let v = crate::ps5::specs::Specs { class: Some("Sports car"), mph: Some(174), kg: Some(1700) };
        let d = side(c.clone(), v, None, true).unwrap();
        assert_eq!((d.facts.len(), d.text.as_str(), d.price.as_str()), (4, "A car. It is fast.", "$100"));
        let c = app::Chosen { page: true, ..c };
        assert_eq!(side(c.clone(), Default::default(), None, true), None);
        assert!(side(c.clone(), Default::default(), Some((9, 1)), true).is_some(), "a photograph alone is worth the window");
        let d = side(c.clone(), v, None, true).unwrap();
        assert_eq!((d.facts.len(), d.text.as_str(), d.price.as_str()), (3, "", "$100"));
        // A home without a photograph keeps its place, on its own page too; without any photographs there is no such place.
        let home = app::Chosen { group: "Homes".into(), ..c };
        let l = sheet(&Page::default(), side(home.clone(), Default::default(), None, true).as_ref());
        assert!(written(&l).contains("No photograph yet"));
        assert!(!side(home.clone(), Default::default(), Some((9, 1)), true).unwrap().waits);
        assert_eq!(side(home, Default::default(), None, false), None);
    }

    const ASTEROPE: u32 = 0xcac3_4113;
    const MED: u32 = crate::shop::med::KEY;

    #[test]
    fn what_cannot_be_pressed_does_not_look_as_if_it_could() {
        let page = |rows| Page { rows, chosen: Some(0), ..Page::default() };
        let all = |level, r: Row| {
            let mut p = page(vec![r]);
            locked(&mut p, level, &[Some(MED)], true);
            (p.rows[0].disabled, p.rows[0].detail.is_some())
        };
        let (buy, group) = (Row::of(RowKind::Button, None, "Buy"), Row { more: true, ..Row::of(RowKind::Item, None, "Cars") });
        assert_eq!(all("Item", buy), (true, true));
        assert_eq!(all("Home", group), (false, false));
        assert_eq!(all("Home", Row::of(RowKind::Item, None, "Price")), (true, true));
        assert_eq!(all("List", Row::of(RowKind::Item, None, "Comet")), (false, false));
        for (buying, says) in [(true, None), (false, Some("Buying is off in this test"))] {
            let mut p = page(vec![Row::of(RowKind::Button, None, "Buy")]);
            locked(&mut p, "Item", &[Some(ASTEROPE)], buying);
            assert_eq!((p.rows[0].disabled, p.rows[0].detail.as_deref()), (!buying, says));
        }
        // "The full list" has an arrow like a group, but comes after the settings.
        let arrow = |name| Row { more: true, ..Row::of(RowKind::Item, None, name) };
        let mut p = page(vec![arrow("Cars"), Row::of(RowKind::Item, None, "Price"), arrow("The full list")]);
        locked(&mut p, "Home", &[], true);
        assert_eq!(p.rows.iter().map(|r| r.disabled).collect::<Vec<_>>(), [false, true, true]);
    }

    #[test]
    fn a_change_below_the_edge_is_no_new_drawing() {
        let rows = |last: &str| (0..40).map(|i| Row::of(RowKind::Item, None, if i == 39 { last } else { "Comet" })).collect::<Vec<_>>();
        let page = |last| Page { rows: rows(last), chosen: Some(0), ..Page::default() };
        assert!(sheet(&page("bmx"), None) == sheet(&page("BMX"), None));
        assert!(sheet(&page("bmx"), None) != sheet(&Page { chosen: Some(1), ..page("bmx") }, None));
    }

    #[test]
    fn a_test_cannot_buy() {
        assert_eq!(keys("ok@3|open@1.5|what@2|down@"), [(3000, key::CONFIRM), (1500, OPEN)]);
        assert!(allowed(key::CONFIRM, "Home", true, None) && allowed(key::CONFIRM, "List", false, None) && allowed(key::DOWN, "Item", false, None));
        for (level, group) in [("Item", true), ("Item", false), ("Home", false), ("", true)] {
            assert!(!allowed(key::CONFIRM, level, group, None) && !allowed(key::CONFIRM, level, group, Some(MED)), "{level} {group}");
        }
        // Not elsewhere than on its page.
        assert!(allowed(key::CONFIRM, "Item", false, Some(ASTEROPE)) && !allowed(key::CONFIRM, "Home", false, Some(ASTEROPE)));
    }

    #[test]
    fn only_what_is_proven_can_be_asked_for() {
        use crate::shop::garage_ui;
        assert!(works(Some(ASTEROPE)));
        // The game's garages, but none with a door of the mod's, and all of its homes that have a way in.
        let (garages, homes): (Vec<u32>, Vec<u32>) = crate::shop::HOUSES.iter().filter(|k| works(Some(**k))).partition(|k| crate::shop::own_garage(**k));
        assert!(garages.len() == 17 && garages.contains(&0x54b8_0379) && homes.len() == 9 && homes.contains(&0x3bbf_01dd) && homes.contains(&0x398a_64a7), "{garages:x?} {homes:x?}");
        // The businesses, PandaMart itself too.
        assert!(crate::business::BUSINESSES.iter().all(|b| works(Some(b.key))) && works(Some(larp_hle::settings::shop::PANDAMART)));
        // The homes that only the mod keeps, with its door or with their own.
        assert!(crate::shopentry::DEED_KEYS.iter().copied().chain(crate::shopentry::OWN_DOORS.iter().map(|h| h.key)).all(|k| works(Some(k))));
        for k in [0x1d28_5cdb, 0x3bb3_ec12, 0xbb1c_2bf6, 0x846a_e545, crate::shoprooms::hangar::AIRFIELD, crate::shop::HOMES[0]] {
            assert!(!works(Some(k)), "{k:#x}");
        }
        // An aircraft, a boat, cover, the call for an owned car, and nothing at all.
        let boat = crate::shoprooms::yacht::water::boat_spec;
        let boat = include_str!("../../../apps/larp/src/vehicles.tsv").lines().filter_map(|l| u32::from_str_radix(l.split('\t').next()?.trim_start_matches("0x"), 16).ok()).find(|k| boat(*k)).unwrap();
        for k in [0xcb7d_618d, boat, MED, crate::shopvalet::action_key(ASTEROPE).unwrap(), 0] {
            assert!(!works(Some(k)), "{k:#x}");
        }
        // A business's upgrades and the page they are on; none of the drug operations', and not the design office's marker.
        use crate::business::upgrades;
        let ups: Vec<u32> = upgrades::rows().iter().map(|e| e.key).collect();
        let (of_business, others): (Vec<u32>, Vec<u32>) = ups.iter().partition(|k| works(Some(**k)));
        assert_eq!((of_business.len(), others.len()), (14 * 4, 7 * 4));
        assert_eq!(of_business.iter().filter(|k| crate::shop::sells(**k)).count(), 14 * 3);
        assert!(!works(Some(crate::shop::waypoint::DESIGN_OFFICE)));
        // My Vehicles: refresh, next and previous, but neither of the two that remove.
        let rows: Vec<u32> = garage_ui::rows().iter().map(|e| e.key).collect();
        assert_eq!(rows.iter().map(|k| works(Some(*k))).collect::<Vec<_>>(), [true, true, true, false, false]);
    }
}
