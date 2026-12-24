//! Дипломатия (Q11, веха M4): попарные отношения держав −1000…1000 и восемь состояний, лестница
//! договоров (торговля → ненападение → союз) со сроками, подарки по цене от «потолка» казны, мир и дань,
//! вассалы, Сила державы (штрафы `KPD*` и рейтинг `Power*` для выборов Q19), правители ИИ (11 черт ×
//! три профиля `personalities.in2`), слухи.
//!
//! Здесь — данные и чистые формулы; действия на мире — [`super::diplomacy_world`], ИИ держав между
//! собой — [`super::diplomacy_ai`]. Устройство, источники чисел и флаги — `docs/SIM-DIPLOMACY.md`.
//!
//! **Источник чисел — `econst.in2` 1.05** (`docs/data/json-full/constants.json`, ключи читаются из
//! `SimTables::econst_raw`). Таблица `Rel*` в разделе разбора «Дипломатия» снята с демо (`RelTradeSign` 1,
//! `RelCapture` 300, `RelJoinWar` 200…); в 1.05 значения другие (`reports/full-vs-demo.md`: 10 / 100 / 100…),
//! `relation.ini` в 1.05 нет (`constants.json relation_ini._absent`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::data::politmap::ProvinceId;

use super::family::MemberId;
use super::power::KpLoss;
use super::tables::SimTables;

/// Пределы отношения (руководство: «от ненависти −1000 до гармонии 1000»; формулы шпионажа).
pub const REL_MIN: i32 = -1000;
pub const REL_MAX: i32 = 1000;

/// Слухов в журнале — не больше.
pub const RUMORS_CAP: usize = 200;
/// Предложений ИИ игроку, ждущих ответа, — не больше.
pub const OFFERS_CAP: usize = 8;
/// Писем игроку, ждущих прочтения, — не больше; старое письмо уходит само.
pub const LETTERS_CAP: usize = 8;
pub const LETTER_TTL_MS: u64 = 300_000;
/// Поступок игрока помнится для писем столько (`x:5a6c00`, 60000).
pub const DEED_TTL_MS: u64 = 60_000;
/// Письма игроку от разных держав — не чаще.
pub const LETTER_PAUSE_MS: u64 = 30_000;
/// Предложение ИИ игроку гаснет через 2 мин игрового времени (`OFFER_TTL`, в данных срока нет).
pub const OFFER_TTL_MS: u64 = 120_000;

// ---------------------------------------------------------------------------------------------
// отношения и договоры
// ---------------------------------------------------------------------------------------------

/// Договор пары сверх войны и торговли (`stance` в `unite_*.ini`: 0 мир, 1 война, 2 пакт, 4 союз).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pact {
    NonAggression,
    Alliance,
}

pub(crate) fn pair(a: usize, b: usize) -> (u16, u16) {
    (a.min(b) as u16, a.max(b) as u16)
}

/// Отношения, договоры и браки по парам держав (индексы `SimWorld::kingdoms`). Хранилище из Q20
/// (`events_rel.rs`, флаг `RELATIONS_MINIMAL`) переехало сюда без смены формата.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relations {
    /// Пары с ненулевым отношением.
    #[serde(with = "pair_map")]
    values: BTreeMap<(u16, u16), i32>,
    #[serde(with = "pair_map")]
    pacts: BTreeMap<(u16, u16), Pact>,
    /// Браки домов событий Q20 («Брак», «Приданое»); браки Q10 — в семьях (`SimWorld::kin`).
    pub marriages: BTreeSet<(u16, u16)>,
    /// Пары с удвоенной торговлей («Прекращение торговли»: согласие).
    pub double_trade: BTreeSet<(u16, u16)>,
}

impl Relations {
    pub fn get(&self, a: usize, b: usize) -> i32 {
        if a == b {
            return REL_MAX;
        }
        self.values.get(&pair(a, b)).copied().unwrap_or(0)
    }

    pub fn set(&mut self, a: usize, b: usize, v: i32) {
        if a == b {
            return;
        }
        let v = v.clamp(REL_MIN, REL_MAX);
        if v == 0 {
            self.values.remove(&pair(a, b));
        } else {
            self.values.insert(pair(a, b), v);
        }
    }

    /// Изменить отношение на `delta` с потолком ±1000; возвращает новое значение.
    pub fn add(&mut self, a: usize, b: usize, delta: i64) -> i32 {
        let v = (self.get(a, b) as i64 + delta).clamp(REL_MIN as i64, REL_MAX as i64) as i32;
        self.set(a, b, v);
        v
    }

    /// Не выше `cap` (война — `RelWarCap`, разрыв отношений — `RelBreakRelationsCap`).
    pub fn cap(&mut self, a: usize, b: usize, cap: i64) {
        if (self.get(a, b) as i64) > cap {
            self.set(a, b, cap as i32);
        }
    }

    pub fn pact(&self, a: usize, b: usize) -> Option<Pact> {
        self.pacts.get(&pair(a, b)).copied()
    }

    pub fn set_pact(&mut self, a: usize, b: usize, p: Option<Pact>) {
        match p {
            Some(p) if a != b => {
                self.pacts.insert(pair(a, b), p);
            }
            _ => {
                self.pacts.remove(&pair(a, b));
            }
        }
    }

    pub fn marry(&mut self, a: usize, b: usize) {
        if a != b {
            self.marriages.insert(pair(a, b));
        }
    }

    pub fn married(&self, a: usize, b: usize) -> bool {
        self.marriages.contains(&pair(a, b))
    }

    pub fn set_double_trade(&mut self, a: usize, b: usize) {
        self.double_trade.insert(pair(a, b));
    }

    /// Все пары с ненулевым отношением: ((a, b), значение).
    pub fn iter(&self) -> impl Iterator<Item = ((usize, usize), i32)> + '_ {
        self.values
            .iter()
            .map(|(&(a, b), &v)| ((a as usize, b as usize), v))
    }

    /// Все договоры: ((a, b), договор).
    pub fn pacts(&self) -> impl Iterator<Item = ((usize, usize), Pact)> + '_ {
        self.pacts
            .iter()
            .map(|(&(a, b), &p)| ((a as usize, b as usize), p))
    }

    /// Держава ушла с карты: договоры с ней теряют смысл (отношения остаются — она может вернуться).
    pub fn forget_pacts(&mut self, k: usize) {
        self.pacts
            .retain(|&(a, b), _| a as usize != k && b as usize != k);
    }
}

/// Восемь состояний отношений «от ненависти до гармонии» (ru.wikipedia, разбор §«Дипломатия»).
/// Exe 1.05 (`relations;rel%d`): номер = (отношение + 1000) · 9 / 2000 + 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RelLevel {
    Hatred,
    Hostility,
    Tension,
    Dislike,
    Neutrality,
    Peace,
    Liking,
    Friendship,
    Alliance,
    Harmony,
}

impl RelLevel {
    pub const ALL: [RelLevel; 10] = [
        RelLevel::Hatred,
        RelLevel::Hostility,
        RelLevel::Tension,
        RelLevel::Dislike,
        RelLevel::Neutrality,
        RelLevel::Peace,
        RelLevel::Liking,
        RelLevel::Friendship,
        RelLevel::Alliance,
        RelLevel::Harmony,
    ];

    pub fn of(v: i32) -> RelLevel {
        Self::ALL[((v.clamp(REL_MIN, REL_MAX) - REL_MIN) * 9 / (REL_MAX - REL_MIN)) as usize]
    }

    pub fn name_ru(self) -> &'static str {
        match self {
            RelLevel::Hatred => "ненависть",
            RelLevel::Hostility => "вражда",
            RelLevel::Tension => "напряжение",
            RelLevel::Dislike => "неприязнь",
            RelLevel::Neutrality => "нейтралитет",
            RelLevel::Peace => "мир",
            RelLevel::Liking => "приязнь",
            RelLevel::Friendship => "дружба",
            RelLevel::Alliance => "союз",
            RelLevel::Harmony => "гармония",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// правители ИИ: черты и профили
// ---------------------------------------------------------------------------------------------

/// Одиннадцать черт правителей (руководство с. 49–50): случайны при старте и восшествии.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Trait {
    Militarist,
    Pacifist,
    Religious,
    Greedy,
    Expansionist,
    Timid,
    Arrogant,
    Grateful,
    Ungrateful,
    Ruthless,
    Honourable,
}

impl Trait {
    pub const ALL: [Trait; 11] = [
        Trait::Militarist,
        Trait::Pacifist,
        Trait::Religious,
        Trait::Greedy,
        Trait::Expansionist,
        Trait::Timid,
        Trait::Arrogant,
        Trait::Grateful,
        Trait::Ungrateful,
        Trait::Ruthless,
        Trait::Honourable,
    ];

    pub fn name_ru(self) -> &'static str {
        match self {
            Trait::Militarist => "милитарист",
            Trait::Pacifist => "пацифист",
            Trait::Religious => "набожный",
            Trait::Greedy => "жадный",
            Trait::Expansionist => "захватчик",
            Trait::Timid => "робкий",
            Trait::Arrogant => "надменный",
            Trait::Grateful => "благодарный",
            Trait::Ungrateful => "неблагодарный",
            Trait::Ruthless => "жестокий",
            Trait::Honourable => "благородный",
        }
    }

    /// Имя черты в текстах оригинала.
    pub fn text_key(self) -> &'static str {
        match self {
            Trait::Militarist => "ui_help;pers_militarist",
            Trait::Pacifist => "ui_help;pers_pacifist",
            Trait::Religious => "ui_help;pers_religious",
            Trait::Greedy => "ui_help;pers_greedy",
            Trait::Expansionist => "ui_help;pers_expansionist",
            Trait::Timid => "ui_help;pers_timid",
            Trait::Arrogant => "ui_help;pers_arrogant",
            Trait::Grateful => "ui_help;pers_grateful",
            Trait::Ungrateful => "ui_help;pers_ungrateful",
            Trait::Ruthless => "ui_help;pers_ruthless",
            Trait::Honourable => "ui_help;pers_honorable",
        }
    }

    /// Противоположные черты не бывают у одного правителя.
    fn opposes(self, o: Trait) -> bool {
        use Trait::*;
        matches!(
            (self, o),
            (Militarist, Pacifist)
                | (Pacifist, Militarist)
                | (Timid, Arrogant)
                | (Arrogant, Timid)
                | (Grateful, Ungrateful)
                | (Ungrateful, Grateful)
                | (Ruthless, Honourable)
                | (Honourable, Ruthless)
        )
    }

    /// Профиль `personalities.in2`, к которому черта тянет (`TRAIT_PROFILE`, интерпретация: в данных
    /// связи черт и профилей нет).
    pub fn profile(self) -> Profile {
        match self {
            Trait::Ruthless | Trait::Arrogant | Trait::Greedy | Trait::Ungrateful => Profile::Evil,
            Trait::Honourable | Trait::Pacifist | Trait::Grateful | Trait::Religious => {
                Profile::Good
            }
            _ => Profile::Default,
        }
    }

    /// Сдвиг шкал профиля (`TRAIT_SCALES`, ±25 по «своей» шкале).
    fn adjust(self, p: &mut Personality) {
        match self {
            Trait::Militarist => p.pacifism -= 25,
            Trait::Pacifist => p.pacifism += 25,
            Trait::Religious => p.humanism += 10,
            Trait::Greedy => p.greed += 25,
            Trait::Expansionist => p.expansionism += 25,
            Trait::Timid => p.arrogance -= 25,
            Trait::Arrogant => p.arrogance += 25,
            Trait::Grateful | Trait::Ungrateful => {}
            Trait::Ruthless => {
                p.humanism -= 25;
                p.honor -= 25;
            }
            Trait::Honourable => p.honor += 25,
        }
    }
}

/// Профиль `Defs/Misc/personalities.in2`: `[default]` (ai;neutral), `[evil]`, `[good]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Profile {
    Default,
    Evil,
    Good,
}

/// Восемь шкал 0–100 профиля.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Personality {
    pub pacifism: i64,
    pub diplomacy: i64,
    pub expansionism: i64,
    pub espionage: i64,
    pub humanism: i64,
    pub honor: i64,
    pub greed: i64,
    pub arrogance: i64,
}

impl Profile {
    /// Шкалы `personalities.in2` (default 50 × 8; evil 25/50/75/75/25/25/75/75; good 75/75/50/50/75/75/25/25).
    pub fn scales(self) -> Personality {
        let s = |v: [i64; 8]| Personality {
            pacifism: v[0],
            diplomacy: v[1],
            expansionism: v[2],
            espionage: v[3],
            humanism: v[4],
            honor: v[5],
            greed: v[6],
            arrogance: v[7],
        };
        match self {
            Profile::Default => s([50; 8]),
            Profile::Evil => s([25, 50, 75, 75, 25, 25, 75, 75]),
            Profile::Good => s([75, 75, 50, 50, 75, 75, 25, 25]),
        }
    }

    pub fn name_ru(self) -> &'static str {
        match self {
            Profile::Default => "уравновешенный",
            Profile::Evil => "коварный",
            Profile::Good => "благородный",
        }
    }
}

/// Соотношения сил, %, из `[default]` `personalities.in2`: дальше страх и надменность не растут.
pub mod agree {
    /// `FearMaxRatio`, `ArrogMaxRatio`.
    pub const FEAR_MAX_RATIO: i64 = 200;
    pub const ARROG_MAX_RATIO: i64 = 200;
}

/// Правитель державы для дипломатии: профиль и черта (у игрока тоже есть — ИИ-соседи судят по ней).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ruler {
    pub profile: Profile,
    pub trait_: Trait,
    /// Ещё до двух черт (кадры 1.05: у правителя их две-три).
    #[serde(default)]
    pub more: [Option<Trait>; 2],
}

impl Default for Ruler {
    fn default() -> Self {
        Self {
            profile: Profile::Default,
            trait_: Trait::Honourable,
            more: [None; 2],
        }
    }
}

impl Ruler {
    /// Случайный правитель: черта равновероятно из 11; профиль — тот, к которому тянет черта, иначе
    /// равновероятно один из трёх (`RULER_ROLL`).
    pub fn roll(r0: u64, r1: u64) -> Self {
        let trait_ = Trait::ALL[(r0 % 11) as usize];
        let profile = match trait_.profile() {
            Profile::Default => [Profile::Default, Profile::Evil, Profile::Good][(r1 % 3) as usize],
            p => p,
        };
        // вторая черта есть всегда, третья — у двух из трёх (`RULER_TRAITS`)
        let mut more = [None; 2];
        let mut r = r0 / 11;
        let pick = |have: &[Option<Trait>], r: u64| {
            (0..11)
                .map(|i| Trait::ALL[((r + i) % 11) as usize])
                .find(|&t| have.iter().flatten().all(|&h| h != t && !h.opposes(t)))
        };
        more[0] = pick(&[Some(trait_)], r);
        r /= 11;
        if !r.is_multiple_of(3) {
            more[1] = pick(&[Some(trait_), more[0]], r / 3);
        }
        Self {
            profile,
            trait_,
            more,
        }
    }

    /// Черты по порядку показа.
    pub fn traits(&self) -> impl Iterator<Item = Trait> + use<> {
        std::iter::once(self.trait_).chain(self.more.into_iter().flatten())
    }

    pub fn has(&self, t: Trait) -> bool {
        self.traits().any(|x| x == t)
    }

    pub fn scales(&self) -> Personality {
        let mut p = self.profile.scales();
        for t in self.traits() {
            t.adjust(&mut p);
        }
        for v in [
            &mut p.pacifism,
            &mut p.diplomacy,
            &mut p.expansionism,
            &mut p.espionage,
            &mut p.humanism,
            &mut p.honor,
            &mut p.greed,
            &mut p.arrogance,
        ] {
            *v = (*v).clamp(0, 100);
        }
        p
    }

    /// Подпись под портретом: «жадный захватчик» — черта + профиль.
    pub fn title_ru(&self) -> String {
        format!("{}, {}", self.trait_.name_ru(), self.profile.name_ru())
    }
}

// ---------------------------------------------------------------------------------------------
// таблицы
// ---------------------------------------------------------------------------------------------

/// Числа дипломатии из `econst.in2` 1.05 (значения по умолчанию — те же, на случай пустой таблицы).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiplTables {
    pub rel_capture: i64,
    pub rel_war_cap: i64,
    pub rel_peace: i64,
    pub rel_trade_sign: i64,
    pub rel_trade_break: i64,
    pub rel_na_sign: i64,
    pub rel_alliance_sign: i64,
    pub rel_marriage: i64,
    pub rel_join_war: i64,
    pub rel_honor_alliance: i64,
    pub rel_honor_marriage: i64,
    pub rel_vote_for: i64,
    pub rel_vote_against: i64,
    pub rel_break_relations_cap: i64,
    pub rel_realm_tribute: i64,
    /// `RelGoldTribute1…5`.
    pub rel_gold_tribute: [i64; 5],
    pub rel_cost_base: i64,
    /// `RelCostGoldTribute1…5`, % от базы.
    pub rel_cost_gold_tribute: [i64; 5],
    pub rel_na_break: i64,
    pub rel_na_not_keep: i64,
    pub rel_alliance_break: i64,
    pub rel_dishonor_alliance: i64,
    pub rel_dishonor_marriage: i64,
    pub rel_break_marriage: i64,
    pub rel_abuse_passage: i64,
    /// `RelWarMin/Max`: цена нападения в отношениях — после долгого мира и поверх договора (Q35).
    pub rel_war: (i64, i64),
    pub rel_provoke_war: i64,
    /// Бои войны (Q35): `RelAttack` в поле, `RelHarass` набег, `RelSiege` осада и штурм.
    pub rel_attack: i64,
    pub rel_harass: i64,
    /// `RelDefend`: третья армия вступилась в бою за союзника.
    pub rel_defend: i64,
    pub rel_siege: i64,
    /// Армия на чужой земле: `RelInvadeFirst` через `InvadeFirstTime`, `RelInvadeLong` раз в `InvadeLongTime`.
    pub rel_invade: (i64, i64),
    pub invade_ms: (u64, u64),
    pub nap_ms: u64,
    pub long_peace_ms: u64,
    pub passage_ms: u64,
    pub friendship_by_war: i64,
    pub friendship_by_nap: i64,
    /// `TPKS0…3`: штраф к отношениям за разрыв торговли по дипломатическому таланту короля.
    pub tpks: [i64; 4],
    /// `KDRelHiRel/HiPer/LoRel/LoPer`: смерть короля тянет отношения к нулю.
    pub kd_rel: [i64; 4],
    /// `PowerCL1…4`: сила за замок уровня 1…4.
    pub power_cl: [i64; 4],
    pub power_pop: (i64, i64),
    pub power_gold: (i64, i64),
    pub power_army: (i64, i64),
    pub power_recalc_beg_ms: u64,
    pub power_recalc_ms: u64,
    pub power_show_elections: u32,
    /// `ClaimAI{War,Peace,NAP,Alliance}Chance` (= `claim.in2 ai_claims.*.chance`).
    pub claim_ai: [i64; 4],
    /// `ClaimPlayer{…}Chance` (= `claim.in2 player_claims.*.chance`).
    pub claim_player: [i64; 4],
}

impl DiplTables {
    pub fn from_sim(t: &SimTables) -> Self {
        let g = |k: &str, d: i64| t.econst_raw.get(k).copied().unwrap_or(d);
        let ms = |k: &str, d: i64| g(k, d).max(0) as u64;
        let five = |p: &str, d: [i64; 5]| {
            let mut v = d;
            for (i, x) in v.iter_mut().enumerate() {
                *x = g(&format!("{p}{}", i + 1), *x);
            }
            v
        };
        Self {
            rel_capture: g("RelCapture", 100),
            rel_war_cap: g("RelWarCap", -200),
            rel_peace: g("RelPeace", 100),
            rel_trade_sign: g("RelTradeSign", 10),
            rel_trade_break: g("RelTradeBreak", 200),
            rel_na_sign: g("RelNASign", 50),
            rel_alliance_sign: g("RelAllianceSign", 50),
            rel_marriage: g("RelMarriage", 100),
            rel_join_war: g("RelJoinWar", 100),
            rel_honor_alliance: g("RelHonorAlliance", 100),
            rel_honor_marriage: g("RelHonorMarriage", 50),
            rel_vote_for: g("RelVoteFor", 300),
            rel_vote_against: g("RelVoteAgainst", 500),
            rel_break_relations_cap: g("RelBreakRelationsCap", 0),
            rel_realm_tribute: g("RelRealmTribute", 1500),
            rel_gold_tribute: five("RelGoldTribute", [50, 100, 250, 500, 1000]),
            rel_cost_base: g("RelCostBase", 80),
            rel_cost_gold_tribute: five("RelCostGoldTribute", [180, 160, 140, 120, 100]),
            rel_na_break: g("RelNABreak", 100),
            rel_na_not_keep: g("RelNANotKeep", 200),
            rel_alliance_break: g("RelAllianceBreak", 200),
            rel_dishonor_alliance: g("RelDishonorAlliance", 300),
            rel_dishonor_marriage: g("RelDishonorMarriage", 100),
            rel_break_marriage: g("RelBreakMarriage", 200),
            rel_abuse_passage: g("RelAbusePassage", 100),
            rel_war: (g("RelWarMin", 200), g("RelWarMax", 500)),
            rel_provoke_war: g("RelProvokeWar", 0),
            rel_attack: g("RelAttack", 10),
            rel_harass: g("RelHarass", 10),
            rel_defend: g("RelDefend", 100),
            rel_siege: g("RelSiege", 50),
            rel_invade: (g("RelInvadeFirst", 50), g("RelInvadeLong", 10)),
            invade_ms: (
                ms("InvadeFirstTime", 10_000),
                ms("InvadeLongTime", 60_000).max(1),
            ),
            nap_ms: ms("NonAggressionTime", 600_000),
            long_peace_ms: ms("LongPeaceTime", 1_800_000),
            passage_ms: ms("PassageTime", 1_200_000),
            friendship_by_war: g("FriendshipByWar", 500),
            friendship_by_nap: g("FriendshipByNonAggression", 500),
            tpks: [
                g("TPKS0", -200),
                g("TPKS1", -150),
                g("TPKS2", -100),
                g("TPKS3", -50),
            ],
            kd_rel: [
                g("KDRelHiRel", 1000),
                g("KDRelHiPer", 25),
                g("KDRelLoRel", 100),
                g("KDRelLoPer", 100),
            ],
            power_cl: [
                g("PowerCL1", 10),
                g("PowerCL2", 20),
                g("PowerCL3", 50),
                g("PowerCL4", 100),
            ],
            power_pop: (g("PowerPopMul", 1), g("PowerPopDiv", 1).max(1)),
            power_gold: (g("PowerGoldMul", 1), g("PowerGoldDiv", 100).max(1)),
            power_army: (g("PowerArmyMin", 0), g("PowerArmyMax", 100)),
            power_recalc_beg_ms: ms("PowerRecalcBeg", 300_000),
            power_recalc_ms: ms("PowerRecalcInGame", 1_800_000).max(1),
            power_show_elections: g("PowerShowElections", 3).max(1) as u32,
            claim_ai: [
                g("ClaimAIWarChance", 100),
                g("ClaimAIPeaceChance", 80),
                g("ClaimAINAPChance", 65),
                g("ClaimAIAllianceChance", 50),
            ],
            claim_player: [
                g("ClaimPlayerWarChance", 70),
                g("ClaimPlayerPeaceChance", 70),
                g("ClaimPlayerNAPChance", 70),
                g("ClaimPlayerAllianceChance", 50),
            ],
        }
    }

    /// Прибавка к отношению за золотой подарок сорта `tier` (0…4).
    pub fn gift_rel(&self, tier: usize) -> i64 {
        self.rel_gold_tribute[tier.min(4)]
    }

    /// Штраф к отношениям за разрыв торговли (`TPKS<талант>`, со знаком минус).
    pub fn merchant_recall_rel(&self, diplomacy_stars: u8) -> i64 {
        self.tpks[(diplomacy_stars as usize).min(3)]
    }

    /// Смерть короля тянет отношение к нулю (`KDRel*`): на `HiPer` % при |r| ≥ `HiRel`, на `LoPer` %
    /// при |r| ≤ `LoRel`, линейно между ними. Возвращает новое значение.
    pub fn king_death_rel(&self, r: i32) -> i32 {
        let [hi, hi_pct, lo, lo_pct] = self.kd_rel;
        let a = (r as i64).abs();
        let pct = if a >= hi {
            hi_pct
        } else if a <= lo {
            lo_pct
        } else {
            lo_pct + (hi_pct - lo_pct) * (a - lo) / (hi - lo).max(1)
        };
        let keep = a - a * pct / 100;
        (keep * (r as i64).signum()) as i32
    }
}

/// Округление цены вверх (exe `FUN_005a2a60`): шаг 10 до 1000, 100 до 10 000, дальше 1000.
pub fn round_price(v: i64) -> i64 {
    let step = if v <= 1000 {
        10
    } else if v <= 10_000 {
        100
    } else {
        1000
    };
    if v <= 0 {
        0
    } else {
        (v + step - 1) / step * step
    }
}

/// Цена золотого подарка сорта `tier` (0…4) при потолке казны `cap` (exe-notes §16, выкуп пленника —
/// та же функция): `вверх(RelCostGoldTribute_i × RelCostBase / 100 × потолок / 100 × RelGoldTribute_i / 1000)`.
/// +1000 отношений ≈ 80 % потолка; мелкие подарки до 1,8 раза дороже крупных.
pub fn gift_price(dt: &DiplTables, tier: usize, cap: i64) -> i64 {
    let i = tier.min(4);
    let v = dt.rel_cost_gold_tribute[i] * dt.rel_cost_base / 100 * cap.max(0) / 100
        * dt.rel_gold_tribute[i]
        / 1000;
    round_price(v)
}

// ---------------------------------------------------------------------------------------------
// предложения
// ---------------------------------------------------------------------------------------------

/// Что передаётся: золото сорта 0…4 (`RelGoldTribute1…5`) или провинция (не столица).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gift {
    Gold(u8),
    Province(ProvinceId),
}

/// Условия мира (руководство с. 50–52: белый мир или мир с данью — золото, земля, брак, вассалитет).
/// «Дать» — платит предлагающий, «Требовать» — платит адресат.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeaceTerms {
    White,
    Give(Gift),
    Demand(Gift),
    /// Королевская свадьба первой подходящей пары домов.
    Marriage,
    /// Предлагающий становится вассалом адресата.
    BecomeVassal,
    /// Адресат становится вассалом предлагающего.
    DemandVassal,
    /// Мирный договор окна аудиенции: до четырёх условий, исполняет предлагающий.
    Offer(PeaceDeal),
    /// То же, исполняет адресат.
    Claim(PeaceDeal),
}

/// Условие мирного договора (`conv_layout.in2`: OTG/DTG, OTL/DTL, MAR, OVS/DVS, DBR, DAT).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeaceItem {
    Gold(u8),
    Land(ProvinceId),
    Marriage,
    Vassal,
    BreakWith(usize),
    Attack(usize),
    /// Договор вдобавок к просьбе (`x:5ab320`): только в прибавках мирного времени, в листе мира его нет.
    Trade,
    NonAggression,
    Alliance,
}

/// Четыре места листа условий (`peaceresolution`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PeaceDeal(pub [Option<PeaceItem>; 4]);

impl PeaceDeal {
    pub fn items(self) -> impl Iterator<Item = PeaceItem> {
        self.0.into_iter().flatten()
    }
}

/// Предложение аудиенции (`from` → `to`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Proposal {
    Trade,
    NonAggression,
    Alliance,
    /// Проход войск по землям адресата (`PassageTime`; использование — Q14).
    Passage,
    /// Подарок: принимается всегда.
    Gift(Gift),
    /// Требование дани в мирное время.
    Demand(Gift),
    /// Требовать разорвать отношения с третьей державой.
    BreakWith(usize),
    /// Требовать напасть на третью державу.
    AttackOn(usize),
    /// Королевская свадьба первой подходящей пары (выбор членов семьи — окно семьи Q10).
    Marriage,
    /// Свадьба выбранной пары: член дома `from` и член дома `to`.
    Wedding(MemberId, MemberId),
    /// Во время войны — только мир.
    Peace(PeaceTerms),
    /// Призвать союзника (или родственный дом) на свою войну против державы.
    CallToArms(usize),
}

impl Proposal {
    pub fn name_ru(&self) -> String {
        match self {
            Proposal::Trade => "торговый договор".into(),
            Proposal::NonAggression => "пакт о ненападении".into(),
            Proposal::Alliance => "союз".into(),
            Proposal::Passage => "проход войск".into(),
            Proposal::Gift(g) => format!("дар: {}", gift_ru(*g)),
            Proposal::Demand(g) => format!("требование: {}", gift_ru(*g)),
            Proposal::BreakWith(_) => "разрыв с третьей державой".into(),
            Proposal::AttackOn(_) => "нападение на третью державу".into(),
            Proposal::Marriage | Proposal::Wedding(..) => "королевская свадьба".into(),
            Proposal::Peace(t) => match t {
                PeaceTerms::White => "белый мир".into(),
                PeaceTerms::Give(g) => format!("мир с данью ({})", gift_ru(*g)),
                PeaceTerms::Demand(g) => format!("мир, если заплатят ({})", gift_ru(*g)),
                PeaceTerms::Marriage => "мир через брак".into(),
                PeaceTerms::BecomeVassal => "мир ценой вассалитета".into(),
                PeaceTerms::DemandVassal => "мир, если станут вассалом".into(),
                PeaceTerms::Offer(_) => "мир на наших уступках".into(),
                PeaceTerms::Claim(_) => "мир на наших требованиях".into(),
            },
            Proposal::CallToArms(_) => "призыв союзника".into(),
        }
    }
}

fn gift_ru(g: Gift) -> String {
    match g {
        Gift::Gold(i) => format!("золото, сорт {}", i + 1),
        Gift::Province(_) => "провинция".into(),
    }
}

/// Почему предложение невозможно.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiplError {
    SameKingdom,
    Gone,
    /// Союзы и войны вассала — дело сюзерена (торговать, дарить и женить вассал может сам).
    Vassal,
    AtWar,
    NotAtWar,
    /// Ступень лестницы: нужна торговля / пакт.
    NeedTrade,
    NeedNap,
    NeedAlliance,
    AlreadyHave,
    NoGold {
        need: i64,
    },
    /// Провинция не своя / не чужая / столица.
    BadProvince,
    Capital,
    BadThird,
    NoMarriage,
    /// Предложение уже ждёт ответа игрока.
    Pending,
}

impl DiplError {
    pub fn text_ru(&self) -> String {
        match self {
            DiplError::SameKingdom => "Это наша держава.".into(),
            DiplError::Gone => "Этой державы больше нет.".into(),
            DiplError::Vassal => {
                "Вассал не заключает союзов и не объявляет войн: это дело сюзерена.".into()
            }
            DiplError::AtWar => "Во время войны можно предложить только мир.".into(),
            DiplError::NotAtWar => "Мы не воюем.".into(),
            DiplError::NeedTrade => "Сначала нужен торговый договор.".into(),
            DiplError::NeedNap => "Сначала нужны торговля и пакт о ненападении.".into(),
            DiplError::NeedAlliance => "Нужен союз (или родство домов).".into(),
            DiplError::AlreadyHave => "Это уже есть.".into(),
            DiplError::NoGold { need } => format!("Не хватает золота: нужно {need}."),
            DiplError::BadProvince => "Эту провинцию нельзя передать.".into(),
            DiplError::Capital => "Столицу нельзя ни отдать, ни потребовать.".into(),
            DiplError::BadThird => "Неподходящая держава.".into(),
            DiplError::NoMarriage => "Нет подходящих жениха и невесты.".into(),
            DiplError::Pending => "Предложение уже ждёт ответа.".into(),
        }
    }
}

/// Ответ державы на предложение (`x:5ac390`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// Согласна, если добавить вот это.
    More(PeaceItem),
}

/// Предложение ИИ игроку, ждущее ответа (аудиенция «входящие»).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomingOffer {
    pub from: usize,
    pub proposal: Proposal,
    pub until_ms: u64,
    /// Прибавка, которой ИИ ответил на первый отказ (`x:5ac7d0`).
    #[serde(default)]
    pub extra: Option<PeaceItem>,
    #[serde(default)]
    pub tone: Tone,
}

/// Тон речи державы (`x:5a6ad0`): какую из таблиц `… normal|weak|strong` читать.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tone {
    #[default]
    Normal,
    Weak,
    Strong,
}

impl Tone {
    pub fn key(self) -> &'static str {
        match self {
            Tone::Normal => "normal",
            Tone::Weak => "weak",
            Tone::Strong => "strong",
        }
    }
}

/// Поступок державы (коды событий `x:5a7440`); имена — ключи причин в речах `ai negative|positive …`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deed {
    Fight,
    DefendAlly,
    Plunder,
    Besiege,
    Capture,
    War,
    Peace,
    Nap,
    Alliance,
    Marriage,
    Trade,
    BreakTrade,
    JoinWar,
    Invade,
    GoldGift,
    LandGift,
    BreakNap,
    NotKeptNap,
    AbusePassage,
    BreakAlliance,
    KeptAlliance,
    NotKeptAlliance,
    KeptMarriage,
    NotKeptMarriage,
    BrokenMarriage,
}

impl Deed {
    /// Ключ причины (таблица `0x8624a8`); `None` — у exe слова для него нет.
    pub fn key(self) -> Option<&'static str> {
        Some(match self {
            Deed::Fight => "fight_common_enemy",
            Deed::DefendAlly => "fight_defend_ally",
            Deed::Plunder => "plunder",
            Deed::Besiege => "castle_besieged",
            Deed::Capture => "castle_captured",
            Deed::War => "declared_war",
            Deed::Peace => "sign_peace",
            Deed::Nap => "sign_nonaggression",
            Deed::Alliance => "sign_alliance",
            Deed::Marriage => "marry",
            Deed::Trade => "sign_trade",
            Deed::BreakTrade => "broken_trade",
            Deed::JoinWar => "paid_action",
            Deed::Invade => "invade_lands",
            Deed::GoldGift => "grateful_gold_tribute",
            Deed::LandGift => "grateful_land_tribute",
            Deed::BreakNap => "broken_nonaggression",
            Deed::NotKeptNap => "not_kept_nap",
            Deed::AbusePassage => return None,
            Deed::BreakAlliance => "broken_alliance",
            Deed::KeptAlliance => "kept_alliance",
            Deed::NotKeptAlliance => "not_kept_alliance",
            Deed::KeptMarriage => "kept_marriage",
            Deed::NotKeptMarriage => "not_kept_marriage",
            Deed::BrokenMarriage => "broken_marriage",
        })
    }
}

/// Поступок игрока глазами державы `to` (журнал exe `+0x158`): ИИ отзывается на него минуту.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerDeed {
    pub at_ms: u64,
    pub to: usize,
    /// На сколько сдвинулось отношение.
    pub v: i64,
    pub deed: Deed,
    /// Молва: дело касалось не `to`, а этой державы.
    pub about: Option<usize>,
    /// Где это было, если было где.
    pub place: Option<ProvinceId>,
}

/// О чём письмо игроку (`x:5a6c00`, таблица `0x86254c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LetterKind {
    War,
    BreakTrade,
    BreakNap,
    BreakAlliance,
    Espionage,
    Disappointed,
    Pleased,
}

impl LetterKind {
    pub fn key(self) -> &'static str {
        match self {
            LetterKind::War => "war",
            LetterKind::BreakTrade => "break_trade",
            LetterKind::BreakNap => "break_nonaggression",
            LetterKind::BreakAlliance => "break_alliance",
            LetterKind::Espionage => "espionage",
            LetterKind::Disappointed => "dissapointed",
            LetterKind::Pleased => "pleased",
        }
    }
}

/// Письмо державы игроку: угроза, похвала или известие о войне и разрыве.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    pub from: usize,
    pub kind: LetterKind,
    /// Уже сделано (`action`), а не обещано (`message`).
    pub done: bool,
    /// Поступок игрока, за который пишут; у войны по чужому зову — дело самого автора.
    pub why: Option<PlayerDeed>,
    pub tone: Tone,
    pub at_ms: u64,
    /// Торговля рвётся без причины, но и выгоды в ней не было (`no_trade_profit`).
    pub poor: bool,
}

// ---------------------------------------------------------------------------------------------
// слухи
// ---------------------------------------------------------------------------------------------

/// Слух (политические новости внизу экрана и журнал слухов): кто, с кем, что.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RumorKind {
    Trade,
    NonAggression,
    Alliance,
    War,
    Peace,
    BreakTrade,
    BreakNap,
    BreakAlliance,
    NapExpired,
    Gift,
    Province,
    Marriage,
    Vassal,
    Independence,
    JoinWar,
    Dishonor,
    BrokeAll,
    /// Q21: армия `a` взяла город державы `b` (вестник войн ИИ в бегущей строке).
    Captured,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rumor {
    pub at_ms: u64,
    pub kind: RumorKind,
    pub a: usize,
    pub b: usize,
}

impl Rumor {
    /// Текст слуха с готовыми названиями держав (`a`, `b` — в именительном падеже).
    pub fn text_ru(&self, a: &str, b: &str) -> String {
        match self.kind {
            RumorKind::Trade => format!("{a} и {b} заключают торговый договор."),
            RumorKind::NonAggression => format!("{a} и {b} подписывают пакт о ненападении."),
            RumorKind::Alliance => format!("{a} и {b} заключают союз."),
            RumorKind::War => format!("ВОЙНА: {a} объявляет войну державе {b}."),
            RumorKind::Peace => format!("{a} и {b} заключают мир."),
            RumorKind::BreakTrade => format!("{a} разрывает торговый договор с державой {b}."),
            RumorKind::BreakNap => format!("{a} нарушает пакт о ненападении с державой {b}."),
            RumorKind::BreakAlliance => format!("{a} разрывает союз с державой {b}."),
            RumorKind::NapExpired => format!("Истёк пакт о ненападении между {a} и {b}."),
            RumorKind::Gift => format!("{a} шлёт дары державе {b}."),
            RumorKind::Province => format!("{a} уступает провинцию державе {b}."),
            RumorKind::Marriage => format!("Королевская свадьба: {a} и {b} теперь родня."),
            RumorKind::Vassal => format!("{a} становится вассалом державы {b}."),
            RumorKind::Independence => format!("{a} объявляет независимость от державы {b}."),
            RumorKind::JoinWar => format!("{a} вступает в войну на стороне державы {b}."),
            RumorKind::Dishonor => format!("{a} отказывает в помощи союзнику — державе {b}."),
            RumorKind::BrokeAll => format!("{a} разрывает все отношения с державой {b}."),
            RumorKind::Captured => format!("{a} берёт город державы {b}."),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// состояние
// ---------------------------------------------------------------------------------------------

/// Рейтинг держав по `Power*` (вход выборов Q19): пересчёт через `PowerRecalcBeg`, затем раз в
/// `PowerRecalcInGame`; выборы показываются каждые `PowerShowElections` пересчётов.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerBoard {
    pub ratings: Vec<i64>,
    pub next_ms: u64,
    pub recalcs: u32,
}

/// Что ИИ-дипломатия помнит о парах держав (Q35; в exe — поля связи пары `CRel`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiMemory {
    /// Когда сменилось состояние пары: война, мир, пакт, союз, разрыв (`+0x14`); нет записи — не менялось с
    /// начала партии.
    #[serde(with = "pair_map")]
    pub since: BTreeMap<(u16, u16), u64>,
    /// Счёт войны (`+0x40`, `+0x44`): у меньшего номера и у большего.
    #[serde(with = "pair_map")]
    pub score: BTreeMap<(u16, u16), [i64; 2]>,
    /// Последний бой пары (`+0x48`): усталость от войны считается от него.
    #[serde(with = "pair_map")]
    pub last_battle: BTreeMap<(u16, u16), u64>,
    /// Когда ИИ последний раз обращался к игроку (`+0x28`), и когда обращался хоть кто-нибудь.
    #[serde(with = "pair_map")]
    pub contact: BTreeMap<(u16, u16), u64>,
    pub contact_any: Option<u64>,
    /// Когда игроку писали последний раз (`0x912de0`).
    pub wrote: Option<u64>,
    /// Кого рассматривает каждая держава (второй курсор `x:5acd40`).
    pub looks_at: Vec<usize>,
    /// Законный хозяин провинции (`+0x2c`; индекс = id − 1): первый владелец, при мирной передаче — новый.
    pub home: Vec<Option<usize>>,
    /// Армии на чужой земле: где и с какого времени.
    pub invaders: BTreeMap<u32, (ProvinceId, u64)>,
    /// Начало партии разыграно (`SimWorld::settle_europe`): пар, которым «ещё ничего не было», не осталось.
    pub settled: bool,
    /// Недавние поступки игрока: на них ИИ отзывается письмами.
    pub deeds: Vec<PlayerDeed>,
    /// Место поступка, который сейчас запоминают ([`PlayerDeed::place`]).
    #[serde(skip)]
    pub place: Option<ProvinceId>,
    /// Прибавка благодарности к отношению пары в переговорах с игроком (`+0x24`), тает по 3 за такт.
    #[serde(with = "pair_map")]
    pub bonus: BTreeMap<(u16, u16), i64>,
    /// Идёт этот розыгрыш: молвы и бросков «пройти мимо» нет.
    #[serde(skip)]
    pub warming: bool,
}

/// Дипломатическое состояние партии (поле `SimWorld::diplomacy`, сохраняется вместе с миром).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diplomacy {
    /// Заведена ли (правители, стартовые отношения) — `SimWorld::init_diplomacy`.
    pub ready: bool,
    pub relations: Relations,
    /// Срок пакта о ненападении по парам (игровые мс).
    #[serde(with = "pair_map")]
    pub nap_until: BTreeMap<(u16, u16), u64>,
    /// «Долгий мир» после мирного договора: нападение раньше — `KPDAttackSoon`.
    #[serde(with = "pair_map")]
    pub truce_until: BTreeMap<(u16, u16), u64>,
    /// Проход войск: (хозяин, гость) → срок. Пара направленная.
    #[serde(with = "pair_map")]
    pub passage: BTreeMap<(u16, u16), u64>,
    /// Начало войны по парам (усталость от войны в оценке мира).
    #[serde(with = "pair_map")]
    pub war_since: BTreeMap<(u16, u16), u64>,
    pub rulers: Vec<Ruler>,
    pub power: PowerBoard,
    /// Сколько проходов ИИ было (номер потока RNG) и чья очередь.
    pub ai_turns: u64,
    pub ai_cursor: usize,
    pub rumors: Vec<Rumor>,
    /// Сколько слухов было за партию (журнал режется до `RUMORS_CAP`; счёт Q22 идёт по номеру).
    #[serde(default)]
    pub rumors_total: u64,
    pub offers: Vec<IncomingOffer>,
    /// Письма игроку, ещё не прочитанные (Q38).
    #[serde(default)]
    pub letters: Vec<Letter>,
    /// Короли умерли / взошли (хук `family_event`): обработать на такте.
    pub pending_deaths: Vec<usize>,
    pub pending_crowned: Vec<usize>,
    /// Смежность провинций (индекс = id − 1), для соседей ИИ; пусто — все державы «соседи».
    pub adjacency: Vec<Vec<u16>>,
    /// Память ИИ-дипломатии по парам (Q35).
    #[serde(default)]
    pub memory: AiMemory,
    /// Ходы ИИ выключены (отладка; тесты слоёв, которые проверяют мир без чужих войн).
    #[serde(default)]
    pub ai_paused: bool,
}

impl Diplomacy {
    pub fn ruler(&self, k: usize) -> Ruler {
        self.rulers.get(k).copied().unwrap_or_default()
    }

    pub fn nap_left_ms(&self, a: usize, b: usize, now: u64) -> Option<u64> {
        self.nap_until
            .get(&pair(a, b))
            .map(|&u| u.saturating_sub(now))
    }

    pub fn truce_left_ms(&self, a: usize, b: usize, now: u64) -> Option<u64> {
        self.truce_until
            .get(&pair(a, b))
            .filter(|&&u| u > now)
            .map(|&u| u - now)
    }

    /// Может ли `guest` водить войска по землям `host`.
    pub fn has_passage(&self, host: usize, guest: usize, now: u64) -> bool {
        self.passage
            .get(&(host as u16, guest as u16))
            .is_some_and(|&u| u > now)
    }

    pub(crate) fn rumor(&mut self, at_ms: u64, kind: RumorKind, a: usize, b: usize) {
        if self.memory.warming {
            return;
        }
        self.rumors.push(Rumor { at_ms, kind, a, b });
        self.rumors_total += 1;
        if self.rumors.len() > RUMORS_CAP {
            self.rumors.drain(..self.rumors.len() - RUMORS_CAP);
        }
    }

    /// Договоры пары уходят (война, вассалитет, держава исчезла).
    pub(crate) fn clear_pacts(&mut self, a: usize, b: usize) {
        self.relations.set_pact(a, b, None);
        self.nap_until.remove(&pair(a, b));
        self.passage.remove(&(a as u16, b as u16));
        self.passage.remove(&(b as u16, a as u16));
    }
}

/// JSON не знает ключей-кортежей: пары пишутся списком `[a, b, значение]`.
pub(crate) mod pair_map {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer, V: Serialize>(
        m: &BTreeMap<(u16, u16), V>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(m.iter().map(|(&(a, b), v)| (a, b, v)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>, V: Deserialize<'de>>(
        d: D,
    ) -> Result<BTreeMap<(u16, u16), V>, D::Error> {
        let v: Vec<(u16, u16, V)> = Vec::deserialize(d)?;
        Ok(v.into_iter().map(|(a, b, x)| ((a, b), x)).collect())
    }
}

/// Штраф Силы за поступок (`KPD*` 1.05) — по имени ключа, для журнала и подсказок.
pub fn kp_loss_ru(l: KpLoss) -> &'static str {
    match l {
        KpLoss::DishonorAlliance => "отказ союзнику",
        KpLoss::DishonorMarriage => "нарушение брачного долга",
        KpLoss::WarTax => "военный налог",
        KpLoss::KillUnhappy => "казнь недовольных",
        KpLoss::KingKilled => "убийство короля",
        KpLoss::NoHeirs => "смерть без наследника",
        KpLoss::BreakTrade => "разрыв торговли",
        KpLoss::BreakNap => "разрыв пакта",
        KpLoss::BreakAlliance => "разрыв союза",
        KpLoss::AttackRelative => "нападение на родню",
        KpLoss::AttackFriend => "нападение на друга",
        KpLoss::AttackSoon => "нападение во время долгого мира",
        KpLoss::GrantIndependence => "дарованная независимость",
        KpLoss::VassalClaimIndependence => "независимость вассала (вассал)",
        KpLoss::BossClaimIndependence => "независимость вассала (сюзерен)",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relations_clamp_and_pairs() {
        let mut r = Relations::default();
        assert_eq!(r.add(3, 1, 700), 700);
        assert_eq!(r.add(1, 3, 700), REL_MAX);
        assert_eq!(r.get(3, 1), 1000);
        assert_eq!(r.add(1, 3, -2500), REL_MIN);
        r.set(1, 3, 0);
        assert_eq!(r.iter().count(), 0);
        r.set_pact(5, 2, Some(Pact::Alliance));
        assert_eq!(r.pact(2, 5), Some(Pact::Alliance));
        r.forget_pacts(5);
        assert_eq!(r.pact(2, 5), None);
        assert_eq!(r.get(4, 4), REL_MAX);
        r.set(7, 2, -300);
        r.set_pact(2, 7, Some(Pact::NonAggression));
        let j = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Relations>(&j).unwrap(), r);
        r.set(7, 2, 400);
        r.cap(2, 7, -200);
        assert_eq!(r.get(7, 2), -200);
    }

    #[test]
    fn ten_levels() {
        for (v, l) in [
            (-1000, RelLevel::Hatred),
            (-700, RelLevel::Hostility),
            (-260, RelLevel::Dislike),
            (0, RelLevel::Neutrality),
            (220, RelLevel::Peace),
            (999, RelLevel::Alliance),
            (1000, RelLevel::Harmony),
        ] {
            assert_eq!(RelLevel::of(v), l, "{v}");
        }
    }

    #[test]
    fn rounding_and_gift_price() {
        assert_eq!(round_price(3360), 3400);
        assert_eq!(round_price(991), 1000);
        assert_eq!(round_price(12_001), 13_000);
        // сверка exe-notes §16: потолок 12 000, сорт 3 (i = 2) → 3400
        let dt = DiplTables::from_sim(super::super::tests::t());
        assert_eq!(gift_price(&dt, 2, 12_000), 3400);
        // +1000 отношений (сорт 5) ≈ 80 % потолка; сорт 1 — 1,8 раза дороже за единицу
        assert_eq!(gift_price(&dt, 4, 10_000), 8000);
        assert_eq!(gift_price(&dt, 0, 10_000), 720);
    }

    #[test]
    fn king_death_pulls_to_zero() {
        let dt = DiplTables::from_sim(super::super::tests::t());
        assert_eq!(dt.king_death_rel(1000), 750);
        assert_eq!(dt.king_death_rel(-1000), -750);
        assert_eq!(dt.king_death_rel(100), 0);
        assert_eq!(dt.king_death_rel(550), 204);
    }

    #[test]
    fn rulers_and_profiles() {
        let evil = Profile::Evil.scales();
        assert_eq!((evil.pacifism, evil.greed), (25, 75));
        let good = Profile::Good.scales();
        assert_eq!((good.pacifism, good.greed), (75, 25));
        let r = Ruler {
            profile: Profile::Evil,
            trait_: Trait::Militarist,
            more: [None; 2],
        };
        assert_eq!(r.scales().pacifism, 0);
        let mut seen = BTreeSet::new();
        for i in 0..33 {
            let r = Ruler::roll(i, i / 11);
            seen.insert(r.trait_);
            if r.trait_.profile() != Profile::Default {
                assert_eq!(r.profile, r.trait_.profile());
            }
        }
        assert_eq!(seen.len(), 11);
    }
}
