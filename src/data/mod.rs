//! Данные игры: декодеры форматов и загрузчики таблиц. Без Bevy — тестируются headless.

pub mod bft;
pub mod defs;
pub mod politmap;
pub mod provinces;
pub mod screens;
pub mod world;

#[cfg(test)]
mod real_data_tests;
