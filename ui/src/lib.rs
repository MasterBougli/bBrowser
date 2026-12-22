//! The windows, pages and data types generated from the `.slint` files.

#[cfg(windows)]
slint::include_modules!();
#[cfg(windows)]
include!(concat!(env!("OUT_DIR"), "/texts.rs"));
