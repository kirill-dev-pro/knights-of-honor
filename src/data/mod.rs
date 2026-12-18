//! Данные игры: декодеры форматов и загрузчики таблиц. Без Bevy — тестируются headless.

pub mod politmap;
pub mod provinces;

#[cfg(test)]
mod real_data_tests;
