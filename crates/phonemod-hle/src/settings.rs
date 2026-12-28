//! The shop's meeting place (larp-hle's file, shared) and the DLL's menu.

#[path = "../../larp-hle/src/settings/shop.rs"]
pub mod shop;

pub mod menu;
#[path = "../../larp-hle/src/settings/phoneapp.rs"]
pub mod phoneapp;

/// The shop's pages for a host that has its own screen and controller (ps5/mod/src/menu.rs).
pub mod ps5 {
    use super::phoneapp;
    pub use super::phoneapp::{Chosen, at_cursor, freshen, only_a_part};
    pub fn open() {
        phoneapp::open();
    }
    pub fn close() {
        phoneapp::close();
    }
    pub fn is_open() -> bool {
        phoneapp::is_open()
    }
    /// The home page's cursor is on a group of listings, not on a switch.
    pub fn on_a_group() -> bool {
        phoneapp::on_a_group()
    }
    pub fn special() -> bool {
        phoneapp::special()
    }
    pub fn buttons_here() -> (Vec<Option<u32>>, usize) {
        phoneapp::buttons_here()
    }
    /// The keys of [`super::menu`] that are down now.
    pub fn input(held: u32) {
        phoneapp::input(held);
    }
}
