//! Данные игры: декодеры форматов и загрузчики таблиц. Без Bevy — тестируются headless.

pub mod ani;
pub mod bft;
pub mod campaign;
pub mod declension;
pub mod defs;
pub mod particles;
pub mod politmap;
pub mod provinces;
pub mod screens;
pub mod sounds;
pub mod strat;
pub mod world;
pub mod worldmap;

#[cfg(test)]
mod real_data_tests;
