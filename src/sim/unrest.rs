//! Беспорядки в городе и знаменитые бунтари (Q5b).
//!
//! **Как в 1.05** (KoH.exe 1.05.1532, разбор Q5b — `docs/SIM.md` § «Дырки Q6»):
//!
//! * У провинции три состояния (`realm +0x178`, время входа — `+0x17c`, сеттер `FUN_00657e20`):
//!   0 — спокойно, 1 — **беспорядки**, 2 — **дано честное слово**.
//! * Средства (`FUN_0066dbe0(город, действие, только_проверка)`) работают только в состоянии 1:
//!   * **Казнить недовольных** — −`KPDKillUnhappy` (1) Силы, гибнет ⌊жители × `TDKUPercentage` (50) / 100⌋,
//!     состояние → 0;
//!   * **Пиво** — нужна постройка с внутренним номером **0x1f = 31 = `inn` (Таверна)** (таблица имён
//!     конструктора `0x5dcdb8`, проверка `FUN_00665c30(0x1f)`), цена `TDBBPrice` = **5000 золота**,
//!     состояние → 0;
//!   * **Честное слово** — цена `TDHWPrice` = **2000 «m»** (разбирается в `hconst[0x7e]` и сравнивается со
//!     «славой» державы `kingdom +0x18c`, ключ сохранения `fame`), состояние → 2; через
//!     `TDHWStandByTime` (600 с) — снова 0.
//! * Беспорядки дольше `TDRaiseIndTime` (600 с) — сообщение `msg;disorder_active_independance`
//!   (провинция грозит отложиться; текста в RU 1.05 нет). Настроение в беспорядках не ниже `CapMin` (−10).
//! * **Включить состояние 1 в 1.05 может только консольная команда `disorder`** (`FUN_006595c0`,
//!   рядом с `ind` и `miracle`): естественного порога в сборке нет. Ключи `TD*Duration/StartPower/EndPower`
//!   (+5 к настроению на 300 с, −3 соседям) лежат в `hconst`, но движок их не читает.
//! * Фактор настроения 0x3c «Знаменитый бунтарь» (`FUN_00662610`): за каждую армию знаменитых бунтарей
//!   (`army +0x144 == 2`) в провинции **−1 − ⌊9 · min(опыт, 1000) / 1000⌋**, строка на армию.
//!
//! **Ремейк** (всё переключается в [`UnrestConfig`], флаги в `docs/SIM.md`):
//!
//! * порог (`DISORDER_TRIGGER`): провинция впадает в беспорядки, когда настроение ≤ `CapMin` (−10);
//! * в беспорядках провинция не платит налог (`DISORDER_EFFECTS`), через 600 с поднимаются бунтовщики
//!   по таблице `rconst SpawnPerc/Count` (риск не меньше 1 %) с обычными лимитами [`RebelLedger::can_spawn`];
//! * средства дают настроение по «мёртвым» ключам `TD*` (+5 → 0 за 300 с, `DISORDER_REMEDY_MOOD`), иначе
//!   беспорядки вернулись бы на следующем такте;
//! * «Честное слово» — 2000 **золота** (`HONEST_WORD_PRICE`: славы держав в ядре нет);
//! * «Пиво» принимает и гостиницу (`BEER_INN_UPGRADE`): exe проверяет запись таверны в списке построек
//!   провинции (`FUN_0065be80`), а постройка улучшения (`FUN_006664e0`) меняет только место, не список —
//!   таверна остаётся «построенной».

use serde_json::Value;

use super::happiness::{RebelLedger, rebel_squads};
use super::power::KpLoss;
use super::tables::{BuildingId, SimTables};
use super::town::POP_SCALE;
use super::world::{ActionError, SimEvent, SimWorld};
use crate::data::politmap::ProvinceId;

/// Внутренний номер постройки «пива» в KoH.exe (таблица имён `econst +0x8bea8`, 31-я строка — `inn`).
pub const BEER_BUILDING_INDEX: u32 = 0x1f;
/// Её id в `buildings.json`.
pub const BEER_BUILDING_ID: &str = "inn";

/// Фактор «Знаменитый бунтарь» на армию: −1 − ⌊9 · min(опыт, 1000) / 1000⌋ (константы кода exe).
pub fn famous_rebel_factor(experience: u32) -> i64 {
    -1 - 9 * i64::from(experience.min(1000)) / 1000
}

/// Числа беспорядков (`happiness_rebels.json`: `happiness_obsolete_block` — живые для движка ключи и
/// «мёртвые» `TD*Power`, которые ремейк применяет под флагом; `rebels ExpNeededForLeavingKingdom`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnrestConst {
    /// `CapMin`: нижний предел настроения; ремейк — порог беспорядков.
    pub cap_min: i64,
    /// `TDRaiseIndTime`: беспорядки дольше — угроза отложиться.
    pub raise_ind_time: u64,
    /// `TDHWStandByTime`: сколько держится честное слово.
    pub promise_standby: u64,
    /// `TDKUPercentage`: доля казнённых, %.
    pub kill_pct: i64,
    /// `TDBBPrice` («5000g»).
    pub beer_gold: i64,
    /// `TDHWPrice` («2000m»).
    pub word_price: i64,
    /// Настроение от средств: (старт, конец, длительность мс) — `TDKU*`, `TDBB*`, `TDHW*`.
    pub kill_mood: (i64, i64, u64),
    pub beer_mood: (i64, i64, u64),
    pub word_mood: (i64, i64, u64),
    /// `TDKUNR*`: соседям при казни (−3 → 0 за 300 с). Смежности провинций в ядре нет — не применяется.
    pub kill_neighbours_mood: (i64, i64, u64),
    /// `ExpNeededForLeavingKingdom`: опыт, с которым бунтари покидают своё государство — «знаменитые».
    pub famous_exp: u32,
    /// `RIRebelOwnHap` (−7, устаревший блок `hconst`): настроение ≤ порога — бунт притягивается
    /// даже при неудаче броска риска (Q18, флаг `REBEL_LEGACY`).
    pub ri_rebel_own_hap: i64,
    /// `RIRebelEnemyHap` (−9): то же для провинции державы в войне.
    pub ri_rebel_enemy_hap: i64,
    /// `RIPrinceOwnHap` (−5): порог принца — смысл не раскрыт (открытый вопрос Q18).
    pub ri_prince_own_hap: i64,
}

impl UnrestConst {
    pub fn from_json(hr: &Value) -> Result<Self, String> {
        let blk = hr
            .get("happiness_obsolete_block")
            .and_then(Value::as_object)
            .ok_or("happiness_rebels.json: нет happiness_obsolete_block")?;
        let reb = hr
            .get("rebels")
            .and_then(Value::as_object)
            .ok_or("happiness_rebels.json: нет rebels")?;
        let num = |m: &serde_json::Map<String, Value>, k: &str| -> Result<i64, String> {
            match m.get(k) {
                Some(Value::Number(n)) => n.as_i64().ok_or(format!("{k}: не целое")),
                // цены вида «5000g» / «2000m»
                Some(Value::String(s)) => s
                    .trim_end_matches(|c: char| c.is_ascii_alphabetic())
                    .trim()
                    .parse()
                    .map_err(|_| format!("{k}: «{s}» не число")),
                _ => Err(format!("happiness_rebels.json: нет {k}")),
            }
        };
        let fade = |p: &str| -> Result<(i64, i64, u64), String> {
            Ok((
                num(blk, &format!("{p}StartPower"))?,
                num(blk, &format!("{p}EndPower"))?,
                num(blk, &format!("{p}Duration"))? as u64,
            ))
        };
        Ok(Self {
            cap_min: num(blk, "CapMin")?,
            raise_ind_time: num(blk, "TDRaiseIndTime")? as u64,
            promise_standby: num(blk, "TDHWStandByTime")? as u64,
            kill_pct: num(blk, "TDKUPercentage")?,
            beer_gold: num(blk, "TDBBPrice")?,
            word_price: num(blk, "TDHWPrice")?,
            kill_mood: fade("TDKU")?,
            beer_mood: fade("TDBB")?,
            word_mood: fade("TDHW")?,
            kill_neighbours_mood: fade("TDKUNR")?,
            famous_exp: num(reb, "ExpNeededForLeavingKingdom")? as u32,
            ri_rebel_own_hap: num(blk, "RIRebelOwnHap")?,
            ri_rebel_enemy_hap: num(blk, "RIRebelEnemyHap")?,
            ri_prince_own_hap: num(blk, "RIPrinceOwnHap")?,
        })
    }
}

/// Переключатели беспорядков (флаги `DISORDER_*`, `HONEST_WORD_PRICE`, `BEER_INN_UPGRADE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UnrestConfig {
    /// Порог: настроение ≤ `CapMin` → беспорядки (в 1.05 — только консоль).
    pub auto_trigger: bool,
    /// В беспорядках провинция не платит налог.
    pub no_taxes: bool,
    /// Средства дают настроение по ключам `TD*` (+5 → 0 за 300 с).
    pub remedy_mood: bool,
    /// «Пиво» принимает гостиницу (улучшение таверны): в exe таверна остаётся в списке построек.
    pub beer_accepts_upgrade: bool,
}

impl Default for UnrestConfig {
    fn default() -> Self {
        Self {
            auto_trigger: true,
            no_taxes: true,
            remedy_mood: true,
            beer_accepts_upgrade: true,
        }
    }
}

/// Состояние провинции (`realm +0x178`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DisorderState {
    #[default]
    Calm,
    /// 1 — беспорядки.
    Riot,
    /// 2 — дано честное слово (до `TDHWStandByTime`).
    Promised,
}

/// Линейное значение `start → end` за `dur_ms` с момента `since_ms`; потом `end`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fade {
    pub start: i64,
    pub end: i64,
    pub since_ms: u64,
    pub dur_ms: u64,
}

impl Fade {
    pub fn new((start, end, dur_ms): (i64, i64, u64), now_ms: u64) -> Self {
        Self {
            start,
            end,
            since_ms: now_ms,
            dur_ms,
        }
    }

    pub fn value(&self, now_ms: u64) -> i64 {
        let el = now_ms.saturating_sub(self.since_ms);
        if self.dur_ms == 0 || el >= self.dur_ms {
            return self.end;
        }
        self.start + (self.end - self.start) * el as i64 / self.dur_ms as i64
    }
}

/// Беспорядки провинции.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Unrest {
    pub state: DisorderState,
    /// Игровое время входа в состояние (`+0x17c`).
    pub since_ms: u64,
    /// Угроза отложиться уже объявлена (беспорядки дольше `TDRaiseIndTime`).
    pub independence_raised: bool,
    /// Настроение от последнего средства.
    pub remedy: Fade,
}

impl Unrest {
    pub fn in_riot(&self) -> bool {
        self.state == DisorderState::Riot
    }
}

/// Средство от беспорядков (`castle_disorder_world.in2`: `kill`, `beer`, `promise`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remedy {
    KillUnhappy,
    Beer,
    HonestWord,
}

/// Цена средства: что спишется.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemedyCost {
    pub gold: i64,
    pub power: i64,
    /// Сколько жителей погибнет.
    pub people: i64,
}

/// Знаменитые бунтари: опыт армий (параллельно `RebelLedger::armies`).
impl RebelLedger {
    pub fn experience_of(&self, i: usize) -> u32 {
        self.experience.get(i).copied().unwrap_or(0)
    }

    /// Армия бунтарей получила опыт (`rconst Exp*`: бой в поле 100, грабёж 50…; хук для Q15/Q18).
    /// С опытом `ExpNeededForLeavingKingdom` (800) местные бунтари становятся знаменитыми, если в Европе
    /// меньше `FamousMaxRebels` (20) знаменитых. Возвращает `true`, если армия стала знаменитой.
    pub fn add_experience(&mut self, t: &SimTables, i: usize, xp: u32) -> bool {
        if i >= self.armies.len() {
            return false;
        }
        if self.experience.len() < self.armies.len() {
            self.experience.resize(self.armies.len(), 0);
        }
        if self.elite_stars.len() < self.armies.len() {
            self.elite_stars.resize(self.armies.len(), 0);
        }
        self.experience[i] = self.experience[i].saturating_add(xp);
        let a = &self.armies[i];
        if a.famous || a.loyalist || self.experience[i] < t.unrest.famous_exp {
            return false;
        }
        if !self.famous_slot_free(&t.rebels) {
            return false;
        }
        self.armies[i].famous = true;
        true
    }

    /// Строки фактора «Знаменитый бунтарь» провинции: по строке на армию знаменитых бунтарей в ней.
    pub fn famous_rows(&self, province: u16) -> Vec<i64> {
        self.armies
            .iter()
            .enumerate()
            .filter(|(_, a)| a.famous && !a.loyalist && a.province == province)
            .map(|(i, _)| famous_rebel_factor(self.experience_of(i)))
            .collect()
    }
}

impl SimWorld {
    fn idx(&self, id: ProvinceId) -> Result<usize, ActionError> {
        let i = (id as usize)
            .checked_sub(1)
            .filter(|&i| i < self.provinces.len())
            .ok_or(ActionError::NoProvince)?;
        Ok(i)
    }

    pub fn unrest(&self, id: ProvinceId) -> Unrest {
        self.province(id).map(|p| p.unrest).unwrap_or_default()
    }

    /// Постройка «пива» в городе: таверна (0x1f), по флагу — и её улучшение.
    pub fn has_beer_building(&self, t: &SimTables, id: ProvinceId) -> bool {
        let (Some(p), Some(inn)) = (self.province(id), t.building(BEER_BUILDING_ID)) else {
            return false;
        };
        if self.config.unrest.beer_accepts_upgrade {
            p.town.has_or_upgrade(t, inn)
        } else {
            p.town.has(inn)
        }
    }

    /// Ввести беспорядки (консольная команда 1.05 `disorder`; в ремейке — и по порогу в такте).
    pub fn start_disorder(&mut self, t: &SimTables, id: ProvinceId) -> Result<(), ActionError> {
        let i = self.idx(id)?;
        let p = &self.provinces[i];
        let k = p.owner.ok_or(ActionError::NotOwner)?;
        if p.unrest.in_riot() {
            return Err(ActionError::NothingToDo);
        }
        let now = self.tick_time_ms();
        let u = &mut self.provinces[i].unrest;
        u.state = DisorderState::Riot;
        u.since_ms = now;
        u.independence_raised = false;
        self.events.push(SimEvent::DisorderStarted {
            province: id,
            kingdom: k,
        });
        self.refresh(t);
        Ok(())
    }

    /// Проверка средства (как `FUN_0066dbe0` с флагом «только проверить»): цена или почему нельзя.
    pub fn remedy_check(
        &self,
        t: &SimTables,
        id: ProvinceId,
        r: Remedy,
    ) -> Result<RemedyCost, ActionError> {
        let i = self.idx(id)?;
        let p = &self.provinces[i];
        let k = p.owner.ok_or(ActionError::NotOwner)?;
        if !p.unrest.in_riot() {
            return Err(ActionError::NothingToDo);
        }
        let u = &t.unrest;
        let gold = self.kingdoms[k].treasury.gold;
        let cost = match r {
            Remedy::KillUnhappy => {
                let pop = p.town.population();
                RemedyCost {
                    gold: 0,
                    power: KpLoss::KillUnhappy.amount(t),
                    people: (pop * u.kill_pct / 100).min(pop),
                }
            }
            Remedy::Beer => {
                if !self.has_beer_building(t, id) {
                    return Err(ActionError::NeedBuilding(
                        t.building(BEER_BUILDING_ID).unwrap_or_default(),
                    ));
                }
                RemedyCost {
                    gold: u.beer_gold,
                    power: 0,
                    people: 0,
                }
            }
            Remedy::HonestWord => RemedyCost {
                gold: u.word_price,
                power: 0,
                people: 0,
            },
        };
        if cost.gold > gold {
            return Err(ActionError::NoGold { need: cost.gold });
        }
        Ok(cost)
    }

    /// Применить средство. Казнь и пиво снимают беспорядки, честное слово откладывает их на 600 с.
    pub fn apply_remedy(
        &mut self,
        t: &SimTables,
        id: ProvinceId,
        r: Remedy,
    ) -> Result<RemedyCost, ActionError> {
        let cost = self.remedy_check(t, id, r)?;
        let i = self.idx(id)?;
        let k = self.provinces[i].owner.ok_or(ActionError::NotOwner)?;
        let now = self.tick_time_ms();
        let u = &t.unrest;
        if cost.gold > 0 && !self.kingdoms[k].treasury.try_spend(cost.gold, 0, 0) {
            return Err(ActionError::NoGold { need: cost.gold });
        }
        let mood = match r {
            Remedy::KillUnhappy => u.kill_mood,
            Remedy::Beer => u.beer_mood,
            Remedy::HonestWord => u.word_mood,
        };
        let remedy_mood = self.config.unrest.remedy_mood;
        let p = &mut self.provinces[i];
        p.town.pop_milli = (p.town.pop_milli - cost.people * POP_SCALE).max(0);
        p.unrest.state = if r == Remedy::HonestWord {
            DisorderState::Promised
        } else {
            DisorderState::Calm
        };
        p.unrest.since_ms = now;
        p.unrest.independence_raised = false;
        if remedy_mood {
            p.unrest.remedy = Fade::new(mood, now);
        }
        self.events.push(SimEvent::DisorderEnded {
            province: id,
            kingdom: k,
            remedy: Some(r),
        });
        if r == Remedy::KillUnhappy {
            // lose_power пересчитывает мир
            self.lose_power(t, k, KpLoss::KillUnhappy);
        } else {
            self.refresh(t);
        }
        Ok(cost)
    }

    /// Такт беспорядков: порог, угроза отложиться с бунтовщиками, конец честного слова.
    pub(super) fn unrest_tick(&mut self, t: &SimTables, now: u64, events: &mut Vec<SimEvent>) {
        let u = &t.unrest;
        let auto = self.config.unrest.auto_trigger;
        for pi in 0..self.provinces.len() {
            let p = &self.provinces[pi];
            let Some(k) = p.owner else {
                self.provinces[pi].unrest = Unrest::default();
                continue;
            };
            let id = p.id;
            match p.unrest.state {
                DisorderState::Calm => {
                    if auto && p.happiness.total() <= u.cap_min {
                        let un = &mut self.provinces[pi].unrest;
                        un.state = DisorderState::Riot;
                        un.since_ms = now;
                        un.independence_raised = false;
                        events.push(SimEvent::DisorderStarted {
                            province: id,
                            kingdom: k,
                        });
                    }
                }
                DisorderState::Riot => {
                    if p.unrest.independence_raised
                        || now.saturating_sub(p.unrest.since_ms) < u.raise_ind_time
                    {
                        continue;
                    }
                    self.provinces[pi].unrest.independence_raised = true;
                    events.push(SimEvent::DisorderIndependence {
                        province: id,
                        kingdom: k,
                    });
                    let risk = self.provinces[pi].risk.max(1);
                    let r = &t.rebels;
                    if self.rebels.can_spawn(r, id as u16, k, false, now)
                        && let Some(squads) = rebel_squads(r, risk)
                    {
                        // Q18: запись учёта + армия на карте (+ событие `RebelsRose`)
                        self.rebels_spawn(t, id as u16, k, squads, false, false);
                    }
                }
                DisorderState::Promised => {
                    if now.saturating_sub(p.unrest.since_ms) >= u.promise_standby {
                        let un = &mut self.provinces[pi].unrest;
                        un.state = DisorderState::Calm;
                        un.since_ms = now;
                        events.push(SimEvent::DisorderEnded {
                            province: id,
                            kingdom: k,
                            remedy: None,
                        });
                    }
                }
            }
        }
    }

    /// Опыт армии бунтарей (индекс в `rebels.armies`); `true` — стала знаменитой.
    pub fn rebels_gain_experience(&mut self, t: &SimTables, index: usize, xp: u32) -> bool {
        let became = self.rebels.add_experience(t, index, xp);
        if became {
            self.refresh(t);
        }
        became
    }
}

/// Id постройки «пива» в таблицах (для подсказок).
pub fn beer_building(t: &SimTables) -> Option<BuildingId> {
    t.building(BEER_BUILDING_ID)
}
