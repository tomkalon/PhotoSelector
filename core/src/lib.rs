//! Silnik PhotoSelector: odczyt metadanych, parowanie JPG+RAW, ocena zdjęć, serie, kosz.
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::unimplemented, clippy::dbg_macro))]
pub mod ai;
pub mod alike;
pub mod analyze;
pub mod backup;
pub mod card;
pub mod collage;
pub mod color;
pub mod crop;
pub mod edit;
pub mod effect;
pub mod export;
pub mod faces;
pub mod film;
pub mod kept;
pub mod library;
pub mod light;
mod looks;
pub mod meta;
pub mod moves;
pub mod pattern;
pub mod preset;
pub mod raw;
pub mod recipe;
pub mod scan;
pub mod series;
pub mod shelf;
pub mod sign;
pub mod steps;
pub mod store;
pub mod transfer;
pub mod trashing;
pub mod under;

/// Obraz w pamięci, używany też przez okno programu.
pub use image::{Rgb, RgbImage, RgbaImage, imageops};

/// Blokada także po awarii innego wątku: dane pod nią są zawsze w całości stare albo nowe.
pub fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
