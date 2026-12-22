//! Загрузка сырых файлов (`.bmp` политкарты, `.json` таблиц, `.in2` раскладок окон, `.bft` шрифтов,
//! `.dt` сеток стратегической карты, `.vbank` банков голосов Q24)
//! через Bevy AssetServer:
//! на вебе это `fetch` из `web/dist/assets/`, на нативе — чтение `web/assets/`.
//! Разбор — чистыми функциями из [`crate::data`].

use bevy::asset::{AssetLoader, LoadContext, io::Reader};
use bevy::prelude::*;

/// Файл как есть.
#[derive(Asset, TypePath, Debug)]
pub struct RawBytes(pub Vec<u8>);

#[derive(Default, TypePath)]
pub struct RawBytesLoader;

impl AssetLoader for RawBytesLoader {
    type Asset = RawBytes;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<RawBytes, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(RawBytes(bytes))
    }

    // Фича Bevy `bmp` выключена, так что `.bmp` целиком наш: декодер политкарты читает индексы палитры,
    // которые штатный загрузчик картинок развернул бы в RGB.
    fn extensions(&self) -> &[&str] {
        &["bmp", "json", "in2", "bft", "dt", "vbank", "ani", "dat"]
    }
}
