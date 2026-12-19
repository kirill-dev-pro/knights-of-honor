//! Тексты свитков событий Q20: RU 1.05 из `Texts/Quests/*.ini` (`events.json texts`, UTF-16 в
//! оригинале), подстановка тегов, цветовая разметка `%N…%` (`Defs/Screens/textcolors.ini`) и журнал
//! в духе `logs/events.htm`.
//!
//! Теги (`<KINGDOM:gen>`, `<REALM>`, `<G>`, `<KNIGHTNAME:dat>`…) раскрываются по «мешку» события
//! [`ActiveEvent`]: держава-отправитель — `other`, противник — `enemy`, провинция — `realm`, суммы —
//! `gold`/`gold2`/`piety`, отношения — `rel`/`rel2`, люди — `names` и рыцарь `knight`. Падежи держав и
//! провинций — `declension.json` (`eu_realms.tsv`), падежи типа державы (`<KINGHOOD:gen>` —
//! «королевства») — `kingdoms.tsv`, имена и титулы людей — `court.json` двора Q9 (`KnightTables`).
//!
//! Флаги: `EVENT_PERSON_NAMES` (имена членов семей — из `kings.json`, RU-форма по `eu_knights*.tsv`,
//! нет перевода — латиницей; династия — Q10), `EVENT_RULER_TITLE` (`<TITLE>`/`<KINGTITLE>` — титул
//! правителя по типу державы: Duchy → герцог; в 1.05 — из семьи Q10), `EVENT_MONK` (`<MONK>` —
//! «священник Имя»), `JOURNAL_UTF8` (журнал в UTF-8 вместо cp1251).

use std::collections::BTreeMap;

use serde_json::Value;

use super::court::{Knight, KnightId};
use super::events::{
    ActiveEvent, EventEngine, EventKind, EventTables, JournalEntry, JournalWhat, Outcome, Phase,
};
use super::events_quests::faith_group;
use super::knights::{Candidate, KnightTables};
use super::tables::{Faith, Profession, SimTables};
use super::world::SimWorld;
use crate::data::declension::Declension;

// ---------------------------------------------------------------------------------------------
// данные
// ---------------------------------------------------------------------------------------------

/// Кнопка свитка: надпись и подсказка-описание (`[buttonN] text` / `desc`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ButtonText {
    pub text: String,
    pub desc: String,
}

/// Один `.ini` текста: заголовок, сообщение, кнопки; у воссоединений ещё `title_info`/`msg_info`
/// (свиток «воссоединение состоялось» у другой державы).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextBlock {
    pub title: String,
    pub msg: String,
    pub buttons: Vec<ButtonText>,
    pub title_info: Option<String>,
    pub msg_info: Option<String>,
}

/// Тексты и оформление событий из `events.json`.
#[derive(Debug, Clone, Default)]
pub struct EventTexts {
    pub blocks: BTreeMap<String, TextBlock>,
    /// `relics.ini`: 5 реликвий «Грааля» (винительный падеж).
    pub relics: Vec<String>,
    /// `quest_misc.ini`: `reason0..3` (голод), `religion0/1`.
    pub misc: BTreeMap<String, String>,
    /// Тип державы → падеж → форма (`Kingdom` → `gen` → «королевства»).
    pub kinghood: BTreeMap<String, BTreeMap<String, String>>,
    /// Эпоха (`800`) → ключ державы → тип (`Duchy`).
    pub kingdom_titles: BTreeMap<String, BTreeMap<String, String>>,
    /// Ключ события (`plague`) → иллюстрация (`ui/events/ill_misery.png`).
    pub illustrations: BTreeMap<String, String>,
    pub back: String,
    pub seal: String,
    pub icons: String,
    /// Иконка → `[x, y, w, h]` в атласе.
    pub icon_rects: BTreeMap<String, [i32; 4]>,
    /// Иконки сообщений 1.05 (`NEW ICONS/Messages`): 76×104 — верх «прочитано», низ с печатью «новое».
    pub msg_icons: String,
    pub msg_icon_rects: BTreeMap<String, [i32; 4]>,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn str_map(v: Option<&Value>) -> BTreeMap<String, String> {
    v.and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}

impl EventTexts {
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("events.json: {e}"))?;
        let mut out = Self::default();
        let texts = v
            .get("texts")
            .and_then(Value::as_object)
            .ok_or("events.json: нет texts")?;
        for (key, b) in texts {
            if key == "relics" {
                out.relics = b
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                continue;
            }
            if b.get("title").is_none() {
                out.misc.extend(str_map(Some(b)));
                continue;
            }
            let buttons = b
                .get("buttons")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|x| ButtonText {
                            text: s(x, "text"),
                            desc: s(x, "desc"),
                        })
                        .collect()
                })
                .unwrap_or_default();
            out.blocks.insert(
                key.clone(),
                TextBlock {
                    title: s(b, "title"),
                    msg: s(b, "msg"),
                    buttons,
                    title_info: b
                        .get("title_info")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    msg_info: b.get("msg_info").and_then(Value::as_str).map(str::to_owned),
                },
            );
        }
        if let Some(o) = v.get("kinghood").and_then(Value::as_object) {
            for (k, f) in o {
                out.kinghood.insert(k.clone(), str_map(Some(f)));
            }
        }
        if let Some(o) = v.get("kingdom_titles").and_then(Value::as_object) {
            for (p, m) in o {
                out.kingdom_titles.insert(p.clone(), str_map(Some(m)));
            }
        }
        let art = v.get("art");
        out.illustrations = str_map(art.and_then(|a| a.get("illustrations")));
        out.back = art.map(|a| s(a, "back")).unwrap_or_default();
        out.seal = art.map(|a| s(a, "seal")).unwrap_or_default();
        out.icons = art.map(|a| s(a, "icons")).unwrap_or_default();
        let rects = |key: &str| -> BTreeMap<String, [i32; 4]> {
            let mut m = BTreeMap::new();
            if let Some(o) = art.and_then(|a| a.get(key)).and_then(Value::as_object) {
                for (k, r) in o {
                    let n: Vec<i32> = r
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_i64().map(|x| x as i32))
                                .collect()
                        })
                        .unwrap_or_default();
                    if let [x, y, w, h] = n[..] {
                        m.insert(k.clone(), [x, y, w, h]);
                    }
                }
            }
            m
        };
        out.icon_rects = rects("icon_rects");
        out.msg_icon_rects = rects("msg_icon_rects");
        out.msg_icons = art.map(|a| s(a, "msg_icons")).unwrap_or_default();
        Ok(out)
    }
}

// ---------------------------------------------------------------------------------------------
// разметка %N…%
// ---------------------------------------------------------------------------------------------

/// Цвет разметки `%N` (`textcolors.ini [colors]`): 0 серый, 1 золотой, 2 синий, 3 красный,
/// 4 зелёный, 5 коричневый (основное выделение свитков), 6 светло-серый, 7 светло-зелёный,
/// 8 ярко-зелёный, 9 ярко-красный, a белый.
pub fn markup_rgb(c: char) -> Option<[u8; 3]> {
    Some(match c {
        '0' => [170, 170, 170],
        '1' => [245, 227, 168],
        '2' => [0, 0, 255],
        '3' => [200, 50, 30],
        '4' => [32, 96, 3],
        '5' => [174, 59, 14],
        '6' => [220, 220, 220],
        '7' => [64, 108, 7],
        '8' => [0, 255, 0],
        '9' => [255, 0, 0],
        'a' => [255, 255, 255],
        _ => return None,
    })
}

/// Кусок текста одного цвета (`None` — цвет по умолчанию окна).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub color: Option<char>,
    pub text: String,
}

/// `%5выделено% обычный` → куски. Одиночный `%` без кода цвета остаётся текстом.
pub fn parse_markup(s: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut cur = String::new();
    let mut color: Option<char> = None;
    let mut it = s.chars().peekable();
    let flush = |out: &mut Vec<Span>, cur: &mut String, color: Option<char>| {
        if !cur.is_empty() {
            out.push(Span {
                color,
                text: std::mem::take(cur),
            });
        }
    };
    while let Some(c) = it.next() {
        if c != '%' {
            cur.push(c);
            continue;
        }
        if color.is_some() {
            flush(&mut out, &mut cur, color);
            color = None;
            continue;
        }
        match it.peek() {
            Some(&n) if markup_rgb(n).is_some() => {
                it.next();
                flush(&mut out, &mut cur, None);
                color = Some(n);
            }
            _ => cur.push('%'),
        }
    }
    flush(&mut out, &mut cur, color);
    out
}

/// Текст без разметки (журнал, подсказки).
pub fn strip_markup(s: &str) -> String {
    parse_markup(s).into_iter().map(|p| p.text).collect()
}

/// Первая буква — заглавная, если перед ней только разметка и пробелы (`<REASON>` в начале фразы:
/// «засуха свирепствует…»).
fn capitalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut done = false;
    let mut prev_pct = false;
    for c in s.chars() {
        if !done && c.is_alphabetic() && !prev_pct {
            out.extend(c.to_uppercase());
            done = true;
            continue;
        }
        if !done && !(c == '%' || c.is_whitespace() || prev_pct) {
            done = true;
        }
        prev_pct = c == '%' && !prev_pct;
        out.push(c);
    }
    out
}

/// Конец уже собранного текста — начало фразы (пусто или после `.`/`!`/`?`; разметка `%N` прозрачна).
fn sentence_start(out: &str) -> bool {
    let mut s = out.trim_end();
    if let Some(head) = s.strip_suffix(|c: char| markup_rgb(c).is_some())
        && let Some(head) = head.strip_suffix('%')
    {
        s = head.trim_end();
    }
    s.is_empty() || s.ends_with(['.', '!', '?'])
}

// ---------------------------------------------------------------------------------------------
// свиток
// ---------------------------------------------------------------------------------------------

/// Иконка события в стеке справа (`icons.png`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    /// Предложение задания (`quest_init`).
    QuestInit,
    /// Задание идёт (`quest_run`).
    QuestRun,
    /// Событие или итоговый свиток (`_message`).
    Message,
    /// Шпион «Убийства короля» в деле (`spy`).
    Spy,
}

impl IconKind {
    pub fn key(self) -> &'static str {
        match self {
            IconKind::QuestInit => "quest_init",
            IconKind::QuestRun => "quest_run",
            IconKind::Message => "_message",
            IconKind::Spy => "spy",
        }
    }

    pub fn of(ev: &ActiveEvent) -> Self {
        match ev.phase {
            Phase::Offer if ev.kind.is_quest() => IconKind::QuestInit,
            Phase::Running if ev.kind == EventKind::KillKing => IconKind::Spy,
            Phase::Running => IconKind::QuestRun,
            _ => IconKind::Message,
        }
    }
}

/// Иконка сообщения 1.05 для события (`msg_icons.png`): война — `army`, браки — `dinasty`, убийца —
/// `spy`, мятеж — `rebels_appear`, реликвия — `catholic`, вера — по нашей вере, прочее — `diplomacy`.
pub fn msg_icon(ev: &ActiveEvent, w: &SimWorld) -> &'static str {
    use EventKind as K;
    match ev.kind {
        K::LosingWar | K::GetRealm | K::ExiledKnight => "army",
        K::Marriage | K::Dowry => "dinasty",
        K::KillKing => "spy",
        K::Revolt => "rebels_appear",
        K::Grail => "catholic",
        K::ReligionWar => match w.kingdoms[ev.kingdom].religion.faith() {
            Faith::Muslim => "muslim",
            Faith::Orthodox => "pravoslavie",
            Faith::Pagan => "pagan",
            Faith::Catholic => "catholic",
        },
        K::Famine => "message",
        K::Plague | K::MinorityPay | K::StopTrade | K::UniteRegion | K::DiplomacyShift => {
            "diplomacy"
        }
    }
}

/// Кнопка готового свитка.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrollButton {
    /// Номер кнопки для [`EventEngine::choose`].
    pub index: u8,
    pub text: String,
    pub desc: String,
    pub enabled: bool,
    /// Почему погашена.
    pub reason: Option<&'static str>,
}

/// Свиток, готовый к показу: строки с разметкой `%N…%`, кнопки, картинка.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scroll {
    pub id: u32,
    pub kind: EventKind,
    pub title: String,
    pub body: String,
    pub buttons: Vec<ScrollButton>,
    /// Путь в `assets/` (`ui/events/ill_misery.png`).
    pub illustration: Option<String>,
    pub icon: IconKind,
    pub deadline_ms: u64,
    pub seen: bool,
}

/// Всё, что нужно для раскрытия тегов.
pub struct TextCtx<'a> {
    pub t: &'a SimTables,
    pub et: &'a EventTables,
    pub texts: &'a EventTexts,
    pub decl: &'a Declension,
    pub kt: Option<&'a KnightTables>,
    pub engine: &'a EventEngine,
    pub w: &'a SimWorld,
}

/// Титул правителя по типу державы (`EVENT_RULER_TITLE`): ключ `titles.tsv`.
pub fn ruler_title_key(kingdom_type: &str) -> &'static str {
    match kingdom_type {
        "Caliphate" => "calif",
        "County" | "City" | "Town" => "count",
        "Despotate" => "despot",
        "Duchy" => "duke",
        "Earldom" => "earl",
        "Emirate" => "emir",
        "Empire" => "emperor",
        "Grand Duchy" => "grand duke",
        "Grand principality" => "grand prince",
        "Kaganat" => "kagan",
        "Khanate" | "Tribe" => "khan",
        "Principality" => "kniaz",
        "Sultanate" => "sultan",
        "Tzardom" => "tzar",
        "Order" => "general",
        "Rebels" | "rebels" => "rebel",
        _ => "king",
    }
}

/// Резервные RU-формы титулов, если таблиц двора нет (тесты без `court.json`).
fn title_fallback(key: &str, case: &str) -> String {
    let forms: &[(&str, [&str; 6])] = &[
        (
            "king",
            ["король", "короля", "короля", "королю", "королем", "короле"],
        ),
        (
            "prince",
            ["принц", "принца", "принца", "принцу", "принцем", "принце"],
        ),
        (
            "princess",
            [
                "принцесса",
                "принцессы",
                "принцессу",
                "принцессе",
                "принцессой",
                "принцессе",
            ],
        ),
    ];
    let i = match case {
        "gen" => 1,
        "acc" => 2,
        "dat" => 3,
        "inst" => 4,
        "prep" => 5,
        _ => 0,
    };
    forms
        .iter()
        .find(|(k, _)| *k == key)
        .map_or_else(|| key.to_owned(), |(_, f)| f[i].to_owned())
}

/// Римская цифра в конце имени (`Boleslav III`).
fn split_numeral(name: &str) -> Option<(&str, &str)> {
    let (a, b) = name.rsplit_once(' ')?;
    (!b.is_empty() && b.chars().all(|c| matches!(c, 'I' | 'V' | 'X'))).then_some((a, b))
}

impl<'a> TextCtx<'a> {
    /// Ключ имени державы (с учётом воссоединений).
    fn kingdom_key(&self, k: usize) -> &'a str {
        self.engine.display_key(self.w, k)
    }

    /// Название державы `k` в падеже (с учётом воссоединений).
    pub fn kingdom_form(&self, k: usize, case: &str) -> String {
        let key = self.kingdom_key(k);
        self.decl
            .form(key, case)
            .map_or_else(|| key.to_owned(), str::to_owned)
    }

    /// Тип державы: после воссоединения — новый, иначе из `kingdoms_<эпоха>.ini`.
    pub fn kingdom_type(&self, k: usize) -> String {
        if let Some(t) = self
            .engine
            .renames
            .get(&k)
            .and_then(|r| r.kingdom_type.clone())
        {
            return t;
        }
        self.texts
            .kingdom_titles
            .get(self.w.period.key())
            .and_then(|m| {
                m.iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case(&self.w.kingdoms[k].key))
                    .map(|(_, v)| v.clone())
            })
            .unwrap_or_else(|| "Kingdom".into())
    }

    fn kinghood(&self, k: usize, case: &str) -> String {
        let ty = self.kingdom_type(k);
        let f = self.texts.kinghood.get(&ty);
        let case = if case.is_empty() { "base" } else { case };
        f.and_then(|f| f.get(case).or_else(|| f.get("base")))
            .cloned()
            .unwrap_or(ty)
    }

    fn title(&self, key: &str, case: &str) -> String {
        let case = if case.is_empty() { "base" } else { case };
        match self.kt {
            Some(kt) if kt.titles.contains_key(&key.to_ascii_lowercase()) => kt.title(key, case),
            _ => title_fallback(key, case),
        }
    }

    fn ruler_title(&self, k: usize, case: &str) -> String {
        if let Some(t) = self
            .engine
            .renames
            .get(&k)
            .and_then(|r| r.king_title.clone())
        {
            return self.title(&t, case);
        }
        self.title(ruler_title_key(&self.kingdom_type(k)), case)
    }

    /// Имя человека из `kings.json` в падеже (`EVENT_PERSON_NAMES`).
    pub fn person(&self, name: &str, female: bool, case: &str) -> String {
        if name.is_empty() {
            return String::new();
        }
        let case = if case.is_empty() { "base" } else { case };
        let sx = if female { "f" } else { "m" };
        let Some(kt) = self.kt else {
            return name.to_owned();
        };
        let key = format!("{name}.{sx}");
        if kt.name_ru.contains_key(&key) {
            return kt.name(&key, case);
        }
        if let Some((base, num)) = split_numeral(name) {
            let key = format!("{base}.{sx}");
            if kt.name_ru.contains_key(&key) {
                return format!("{} {num}", kt.name(&key, case));
            }
        }
        name.to_owned()
    }

    fn knight(&self, ev: &ActiveEvent) -> Option<&'a Knight> {
        let id: KnightId = ev.knight?;
        self.w.kingdoms[ev.kingdom].court.get(id)
    }

    /// Имя и титул рыцаря задания: нанятый — из двора, иначе запомненный в `names` или кандидат
    /// [`event_knight`] (тот же, кого [`EventEngine::name_knights`] даст при найме).
    fn knight_keys(&self, ev: &ActiveEvent) -> Option<(String, String)> {
        if let Some(k) = self.knight(ev)
            && !k.name.is_empty()
        {
            return Some((k.name.clone(), k.title.clone()));
        }
        if matches!(ev.kind, EventKind::ExiledKnight | EventKind::Grail) && ev.names.len() >= 2 {
            return Some((ev.names[0].clone(), ev.names[1].clone()));
        }
        let kt = self.kt?;
        event_knight(kt, self.w, ev).map(|c| (c.name, c.title))
    }

    fn knight_name(&self, ev: &ActiveEvent, case: &str) -> String {
        match (self.knight_keys(ev), self.kt) {
            (Some((n, _)), Some(kt)) => kt.name(&n, if case.is_empty() { "base" } else { case }),
            (Some((n, _)), None) => n.trim_end_matches(".m").to_owned(),
            _ => "?".into(),
        }
    }

    fn knight_title(&self, ev: &ActiveEvent, case: &str) -> String {
        match self.knight_keys(ev) {
            Some((_, t)) if !t.is_empty() => self.title(&t, case),
            _ => self.title("knight", case),
        }
    }

    fn realm_form(&self, id: u16, case: &str) -> String {
        let Some(p) = self.w.province(id as u8) else {
            return "?".into();
        };
        self.decl
            .form(&p.key, case)
            .map_or_else(|| p.key.clone(), str::to_owned)
    }

    fn religion(&self, k: usize) -> String {
        match faith_group(self.w.kingdoms[k].religion.faith()) {
            Some(g) => self
                .texts
                .misc
                .get(&format!("religion{g}"))
                .cloned()
                .unwrap_or_default(),
            None => "Язычество".into(),
        }
    }

    fn num(n: i64) -> String {
        n.to_string()
    }

    /// Значение тега или `None` (неизвестный тег остаётся как есть).
    pub fn tag(&self, ev: &ActiveEvent, name: &str, case: &str) -> Option<String> {
        let unite = ev.unite.map(|u| &self.et.unite[u]);
        let other = ev.other;
        let enemy = ev.enemy;
        let spouse = |i: usize, female: bool| {
            let n = ev.names.get(i).map(String::as_str).unwrap_or_default();
            let t = self.title(if female { "princess" } else { "prince" }, case);
            if n.is_empty() {
                t
            } else {
                format!("{t} {}", self.person(n, female, case))
            }
        };
        // «Брак»/«Приданое»: вариант 0 — наш принц и их принцесса
        let ours_female = ev.variant == 1;
        Some(match name {
            "KINGDOM" => {
                if ev.kind == EventKind::UniteRegion {
                    let old = ev.names.first().cloned().unwrap_or_else(|| {
                        self.kingdom_key(other.unwrap_or(ev.kingdom)).to_owned()
                    });
                    self.decl
                        .form(&old, case)
                        .map_or(old.clone(), str::to_owned)
                } else {
                    self.kingdom_form(other?, case)
                }
            }
            "KINGHOOD" => self.kinghood(other?, case),
            "ENEMY" | "ENEMYKINGDOM" | "KINGKINGDOM" => self.kingdom_form(enemy?, case),
            "SPYKINGDOM" => self.kingdom_form(other?, case),
            "REALM" => self.realm_form(ev.realm?, case),
            "REALMS" => ev
                .realms
                .iter()
                .map(|&r| self.realm_form(r, ""))
                .collect::<Vec<_>>()
                .join(", "),
            "ENEMIES" => ev
                .enemies
                .iter()
                .map(|&e| self.kingdom_form(e, ""))
                .collect::<Vec<_>>()
                .join(", "),
            "G" | "GOLD" | "FRONTGOLD" => Self::num(ev.gold),
            "MOREGOLD" | "DONEGOLD" => Self::num(ev.gold2),
            "PIETY" => Self::num(ev.piety),
            "REL" | "REL1" | "R" => Self::num(ev.rel),
            "REL2" => Self::num(ev.rel2),
            // «Брак» m2f: +REL2 за компенсацию, −REL3 за отказ (наш `rel`)
            "REL3" => Self::num(ev.rel),
            "OURSPOUSE" | "YOURSPOUSE" => spouse(0, ours_female),
            "THEIRSPOUSE" => spouse(1, !ours_female),
            "NEWNAME1" => {
                let key = unite
                    .and_then(|u| u.rename.clone())
                    .or_else(|| ev.names.first().cloned())
                    .unwrap_or_default();
                self.decl
                    .form(&key, case)
                    .map_or(key.clone(), str::to_owned)
            }
            "ADDGOLD1" => Self::num(unite.map_or(ev.gold, |u| u.add_gold)),
            "KNIGHTNAME" => self.knight_name(ev, case),
            "KNIGHTTITLE" => self.knight_title(ev, case),
            "MONK" => {
                let t = match self.kt {
                    Some(kt) => kt.title("priest", if case.is_empty() { "base" } else { case }),
                    None => "священник".into(),
                };
                format!("{t} {}", self.knight_name(ev, case))
            }
            "RELIC" => self.texts.relics.get(ev.variant as usize).cloned()?,
            "REASON" => self
                .texts
                .misc
                .get(&format!("reason{}", ev.variant))
                .cloned()?,
            "OURRELIGION" => self.religion(ev.kingdom),
            "THEIRRELIGION" => self.religion(other?),
            "KINGNAME" => {
                if ev.kind == EventKind::KillKing {
                    self.person(ev.names.first()?, false, case)
                } else {
                    let k = other?;
                    let n = self.engine.family.get(k)?.king.clone()?;
                    self.person(&n, false, case)
                }
            }
            "TITLE" => self.ruler_title(other?, case),
            "KINGTITLE" => self.ruler_title(enemy?, case),
            "SPYTITLE" => self.title("prince", case),
            "SPYSPOUSE" => self.person(ev.names.get(1)?, false, case),
            "DAUGHTERTITLE" => self.title("princess", case),
            "DAUGHTERNAME" => self.person(ev.names.get(2)?, true, case),
            _ => return None,
        })
    }

    /// Раскрыть все теги строки.
    pub fn expand(&self, ev: &ActiveEvent, text: &str) -> String {
        let mut out = String::with_capacity(text.len() + 32);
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
            match self.tag(ev, name, case) {
                // «…Кубань. Граф Вахтанг просит…»: титул в начале фразы — с заглавной
                Some(v) if sentence_start(&out) => out.push_str(&capitalize(&v)),
                Some(v) => out.push_str(&v),
                None => out.push_str(&tail[..=j]),
            }
            rest = &tail[j + 1..];
        }
        out.push_str(rest);
        out
    }

    /// Блок текста события в его стадии.
    pub fn block(&self, ev: &ActiveEvent) -> Option<&'a TextBlock> {
        self.texts.blocks.get(&ev.text_key(self.et))
    }

    /// Свиток события `ev`.
    pub fn scroll(&self, ev: &ActiveEvent) -> Scroll {
        let block = self.block(ev);
        let info = ev.phase == Phase::Notice(Outcome::Info);
        let (title, msg) = match block {
            Some(b) if info => (
                b.title_info.clone().unwrap_or_else(|| b.title.clone()),
                b.msg_info.clone().unwrap_or_else(|| b.msg.clone()),
            ),
            Some(b) => (b.title.clone(), b.msg.clone()),
            None => (format!("<{}>", ev.text_key(self.et)), String::new()),
        };
        let buttons: Vec<ScrollButton> = match (block, ev.phase) {
            // «состоялось» и итоги заданий без своего текста — одна кнопка «Закрыть»
            (Some(_), Phase::Notice(Outcome::Info)) | (None, _) => vec![ScrollButton {
                index: 0,
                text: "Закрыть".into(),
                desc: String::new(),
                enabled: true,
                reason: None,
            }],
            (Some(b), _) => b
                .buttons
                .iter()
                .enumerate()
                .map(|(i, bt)| {
                    let reason = if matches!(ev.phase, Phase::Notice(_)) {
                        None
                    } else {
                        self.engine
                            .button_disabled(self.t, self.et, self.w, ev, i as u8)
                    };
                    ScrollButton {
                        index: i as u8,
                        text: self.expand(ev, &bt.text),
                        desc: self.expand(ev, &bt.desc),
                        enabled: reason.is_none(),
                        reason,
                    }
                })
                .collect(),
        };
        Scroll {
            id: ev.id,
            kind: ev.kind,
            title: self.expand(ev, &title),
            body: capitalize(&self.expand(ev, &msg)),
            buttons,
            illustration: self.texts.illustrations.get(ev.kind.key()).cloned(),
            icon: IconKind::of(ev),
            deadline_ms: ev.deadline_ms,
            seen: ev.seen,
        }
    }

    // -----------------------------------------------------------------------------------------
    // журнал
    // -----------------------------------------------------------------------------------------

    /// Строка журнала по-русски без разметки: (категория, цвет `#RRGGBB`, текст).
    pub fn journal_line(&self, e: &JournalEntry) -> (&'static str, &'static str, String) {
        let ev = &e.ev;
        let who = self.kingdom_form(ev.kingdom, "");
        let title = || {
            let block = self.block(ev);
            strip_markup(&self.expand(ev, block.map_or("", |b| b.title.as_str())))
        };
        let cat = if ev.kind == EventKind::UniteRegion {
            ("ВОССОЕДИНЕНИЕ", "#00FF00")
        } else if ev.kind.is_quest() {
            ("ЗАДАНИЕ", "#F5E3A8")
        } else {
            ("СОБЫТИЕ", "#AE3B0E")
        };
        let text = match &e.what {
            JournalWhat::Offered => format!("{who}: «{}».", title()),
            JournalWhat::Chosen(b) => {
                let bt = self
                    .block(ev)
                    .and_then(|bl| bl.buttons.get(*b as usize))
                    .map(|bt| strip_markup(&self.expand(ev, &bt.text)))
                    .unwrap_or_else(|| format!("кнопка {b}"));
                format!("{who}: «{}» — выбрано «{bt}».", title())
            }
            JournalWhat::Finished(o) => {
                let what = match o {
                    Outcome::Success => "выполнено",
                    Outcome::Fail => "провалено",
                    Outcome::Expire => "срок истёк",
                    Outcome::NotTaken => "предложение отозвано",
                    Outcome::Cancel => "рыцарь казнён",
                    Outcome::Info => "сообщение",
                };
                let mut base = ev.clone();
                base.phase = Phase::Offer;
                let block = self.block(&base);
                let t = strip_markup(&self.expand(ev, block.map_or("", |b| b.title.as_str())));
                format!("{who}: «{t}» — {what}.")
            }
            JournalWhat::Ignored => format!("{who}: «{}» — без ответа.", title()),
            JournalWhat::United => {
                let new = self.tag(ev, "NEWNAME1", "").unwrap_or_default();
                let old = self.tag(ev, "KINGDOM", "").unwrap_or_default();
                if new == old {
                    format!("{old} собирает земли воедино и получает награду воссоединения.")
                } else {
                    format!("{old} отныне носит название {new}.")
                }
            }
            JournalWhat::KingKilled => {
                let by = ev
                    .other
                    .map(|o| format!(" Подозревают {}.", self.kingdom_form(o, "acc")))
                    .unwrap_or_default();
                return (
                    "СМЕРТЬ",
                    "#FF0000",
                    format!(
                        "Убит правитель {}.{by}",
                        self.kingdom_form(ev.kingdom, "gen")
                    ),
                );
            }
            JournalWhat::AssassinationFailed => {
                return (
                    "ПОКУШЕНИЕ",
                    "#AAAAAA",
                    format!(
                        "Покушение на правителя {} не удалось.",
                        self.kingdom_form(ev.kingdom, "gen")
                    ),
                );
            }
        };
        (cat.0, cat.1, text)
    }

    /// Журнал в духе `logs/events.htm` (`JOURNAL_UTF8`).
    pub fn journal_htm(&self) -> String {
        let mut out = String::from(
            "<html><head><meta charset=\"utf-8\"></head><body><b>Event logging started</b><br>\n",
        );
        for e in &self.engine.journal {
            let (cat, color, text) = self.journal_line(e);
            out.push_str(&format!(
                "{}   <font color={color}>{cat}:</font> {}<br>\n",
                clock(e.at_ms),
                html_escape(&text)
            ));
        }
        out.push_str("</body></html>\n");
        out
    }

    /// Журнал текстом: `Ч:ММ.СС   КАТЕГОРИЯ: текст`.
    pub fn journal_text(&self) -> Vec<String> {
        self.engine
            .journal
            .iter()
            .map(|e| {
                let (cat, _, text) = self.journal_line(e);
                format!("{}   {cat}: {text}", clock(e.at_ms))
            })
            .collect()
    }
}

/// Русское название типа события для журнала и таблицы планировщика.
pub fn kind_name(kind: EventKind) -> &'static str {
    match kind {
        EventKind::Plague => "Чума",
        EventKind::Marriage => "Брак",
        EventKind::LosingWar => "Проигранная война",
        EventKind::GetRealm => "Чужая провинция",
        EventKind::ExiledKnight => "Изгнанный рыцарь",
        EventKind::Dowry => "Приданое",
        EventKind::KillKing => "Убийство короля",
        EventKind::MinorityPay => "Соплеменники",
        EventKind::Revolt => "Мятеж",
        EventKind::Grail => "Грааль",
        EventKind::ReligionWar => "Священная война",
        EventKind::Famine => "Голод",
        EventKind::StopTrade => "Прекращение торговли",
        EventKind::UniteRegion => "Воссоединение",
        EventKind::DiplomacyShift => "Сдвиг дипломатии",
    }
}

/// Игровое время как в `events.htm`: `Ч:ММ.СС`.
pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}.{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

// ---------------------------------------------------------------------------------------------
// рыцари заданий
// ---------------------------------------------------------------------------------------------

/// Профессия рыцаря, которого приносит задание.
pub fn event_profession(kind: EventKind) -> Option<Profession> {
    match kind {
        EventKind::ExiledKnight => Some(Profession::Marshal),
        EventKind::Grail => Some(Profession::Cleric),
        EventKind::KillKing => Some(Profession::Spy),
        _ => None,
    }
}

/// Кандидат-рыцарь задания: имя и титул по региону провинции задания (изгнанник родом из
/// `<REALM>`) или столицы отправителя; детерминированно от (зерно мира, id события).
pub fn event_knight(kt: &KnightTables, w: &SimWorld, ev: &ActiveEvent) -> Option<Candidate> {
    let prof = event_profession(ev.kind)?;
    let prov = ev
        .realm
        .map(|r| r as u8)
        .or_else(|| ev.other.or(ev.enemy).and_then(|k| w.kingdoms[k].capital));
    let key = prov
        .and_then(|p| w.province(p))
        .map_or("", |p| p.key.as_str());
    let region = kt.region_of(w.period, key);
    let seed = w.seed ^ 0x5132_3045_5645_4e54; // «Q20EVENT»
    kt.candidates(seed, ev.kingdom, ev.id, prof, region)
        .into_iter()
        .next()
}

impl EventEngine {
    /// Имена рыцарям, которых принесли задания (`world.hire` нанимает безымянного): тот же
    /// кандидат, что показан в свитке. Мусульманам — портрет своей расы. Вызывать после
    /// [`EventEngine::update`] и [`EventEngine::choose`].
    pub fn name_knights(&mut self, kt: &KnightTables, w: &mut SimWorld) {
        for ev in &mut self.active {
            let Some(id) = ev.knight else { continue };
            let Some(c) = event_knight(kt, w, ev) else {
                continue;
            };
            let Some(kn) = w.kingdoms[ev.kingdom].court.get_mut(id) else {
                continue;
            };
            if kn.name.is_empty() {
                kn.name = c.name.clone();
                kn.title = c.title.clone();
                kn.portrait = c.portrait;
            }
            if matches!(ev.kind, EventKind::ExiledKnight | EventKind::Grail) && ev.names.is_empty()
            {
                ev.names = vec![kn.name.clone(), kn.title.clone()];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_spans() {
        let p = parse_markup("Из %5Англии% слухи о %3чуме%, 50% урожая");
        assert_eq!(p.len(), 5);
        assert_eq!(
            p[1],
            Span {
                color: Some('5'),
                text: "Англии".into()
            }
        );
        assert_eq!(p[3].color, Some('3'));
        assert_eq!(p[4].text, ", 50% урожая");
        assert_eq!(strip_markup("%5a% b"), "a b");
    }

    #[test]
    fn capitalize_after_markup() {
        assert_eq!(capitalize("засуха свирепствует"), "Засуха свирепствует");
        assert_eq!(capitalize("%5засуха% идёт"), "%5Засуха% идёт");
        assert_eq!(capitalize("Чума"), "Чума");
    }

    #[test]
    fn sentence_start_sees_through_markup() {
        assert!(sentence_start(""));
        assert!(sentence_start("Освободить Кубань. "));
        assert!(sentence_start("Беда! %5"));
        assert!(!sentence_start("Прославленный рыцарь, "));
        assert!(!sentence_start("Из %5"));
    }

    #[test]
    fn clock_format() {
        assert_eq!(clock(0), "0:00.00");
        assert_eq!(clock(644_000), "0:10.44");
        assert_eq!(clock(3_725_000), "1:02.05");
    }
}
