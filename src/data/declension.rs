//! Склонение названий и подстановка тегов `<KINGDOM:gen>`, `<REALM:prep>` в строках RU 1.05.
//!
//! Формы — из `Texts/map/eu_realms.tsv` (+ `eu_realms;2.tsv`), см. `build_declension` в
//! `web/prepare_assets.py`: `base`, `ish` (прилагательное мн. ч.), `acc`, `gen`, `prep`, `inst`, `dat`.
//! Ключ — внутреннее имя области или государства (`England`, `Acquitaine`) в нижнем регистре.

use std::collections::HashMap;

use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub struct Declension {
    pub realms: HashMap<String, HashMap<String, String>>,
}

impl Declension {
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| format!("declension.json: {e}"))
    }

    /// Форма `case` названия `key`; пустой падеж — `base`.
    pub fn form(&self, key: &str, case: &str) -> Option<&str> {
        let case = if case.is_empty() { "base" } else { case };
        self.realms
            .get(&key.to_lowercase())
            .and_then(|f| f.get(case).or_else(|| f.get("base")))
            .map(String::as_str)
    }

    /// Подставляет `<KINGDOM>`, `<KINGDOM:падеж>`, `<REALM>`, `<REALM:падеж>` по ключам государства и
    /// области. Неизвестные теги и теги без ключа остаются как есть.
    pub fn expand(&self, text: &str, kingdom: Option<&str>, realm: Option<&str>) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(i) = rest.find('<') {
            out.push_str(&rest[..i]);
            let tail = &rest[i..];
            let Some(j) = tail.find('>') else {
                out.push_str(tail);
                return out;
            };
            let tag = &tail[1..j];
            let (name, case) = tag.split_once(':').unwrap_or((tag, ""));
            let key = match name {
                "KINGDOM" => kingdom,
                "REALM" => realm,
                _ => None,
            };
            match key.and_then(|k| self.form(k, case)) {
                Some(f) => out.push_str(f),
                None => out.push_str(&tail[..=j]),
            }
            rest = &tail[j + 1..];
        }
        out.push_str(rest);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl() -> Declension {
        Declension::from_json(
            r#"{"realms":{"england":{"base":"Англия","gen":"Англии","prep":"Англии"},
                "acquitaine":{"base":"Аквитания","prep":"Аквитании"}}}"#
                .as_bytes(),
        )
        .unwrap()
    }

    #[test]
    fn expands_kingdom_and_realm_cases() {
        let d = decl();
        assert_eq!(
            d.expand("Придворные рыцари <KINGDOM:gen>", Some("England"), None),
            "Придворные рыцари Англии"
        );
        assert_eq!(
            d.expand(
                "Деревня в <REALM:prep> (<KINGDOM>)",
                Some("England"),
                Some("Acquitaine")
            ),
            "Деревня в Аквитании (Англия)"
        );
        // неизвестный тег, нет ключа, незакрытая скобка — как есть
        assert_eq!(
            d.expand("<GOLD> <REALM:gen> <x", None, None),
            "<GOLD> <REALM:gen> <x"
        );
        // нет формы — base
        assert_eq!(d.form("ACQUITAINE", "dat"), Some("Аквитания"));
    }
}
