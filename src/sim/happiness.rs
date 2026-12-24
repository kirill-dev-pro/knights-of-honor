//! Настроение провинций и риск мятежа.
//!
//! **Настроение — сумма процентов** (`hconst`, живая часть 1.05). Факторы и их возврат к нулю:
//!
//! | Фактор (UI) | Величина | Возврат |
//! |---|---|---|
//! | Усталость от войны | −1 за 5 мин войны, до −20 | +2 в минуту в мире |
//! | Грабёж | −1 за грабёж | +1 за 3 мин в мире |
//! | Бои в провинции | победа +1, поражение −2 | 1 за 3 мин в мире |
//! | Ностальгия | −10 после завоевания | +1 за 5 мин в мире |
//! | Налоги | +5 / 0 / −5 | — |
//! | Военный налог | −5 | +1 в минуту |
//! | Иная вера / идёт обращение | −5 / −5 | — |
//! | Династия | смерть короля −10, свадьба короля +10, смерть ребёнка −5, свадьба принца +10, наследник +5 | 1 в минуту |
//! | Сила державы | ×3 за плюс, ×1 за минус | — |
//! | Постройки | сумма `happiness` | — |
//! | «Празднества» | таверна +2, гостиница +5 | — |
//! | Клирик-наместник 4★ | +20 | — |
//! | Знаменитый бунтарь (Q5b) | −1 − ⌊9 · min(опыт, 1000) / 1000⌋ за армию в провинции | — |
//! | Средство от беспорядков (Q5b, флаг `DISORDER_REMEDY_MOOD`) | +5 | к 0 за 300 с |
//!
//! Династические факторы — **на всё государство** (Q5b: exe добавляет 0x50…0x54 в список державы
//! `kingdom +0x260`, а не провинции), поэтому одинаковы во всех её провинциях.
//!
//! Доля довольных = сумма положительных факторов, недовольных — модуль суммы отрицательных.
//!
//! **Риск мятежа** (окно Revolt Risk: «недовольные − довольные»; Q23d, exe `FUN_00657a80`):
//! риск = −(сумма всех факторов настроения), без потолков и без отдельных надбавок за веру, культуру и
//! лоялистов (`rconst RR*` код не читает; флаг `REVOLT_RISK` — замерено). Бывает отрицательным.
//! Отряды бунтовщиков по риску: ≤5 % → 3, ≤10 % → 5, ≤20 % → 7, больше → 9 (`SpawnPerc/Count`).
//! Проверка провинции раз в 10…30 мин (`RealmsCheckTimeMin/Max`), шанс появления — (риск + 1)/101 при
//! риске ≥ 1, на высокой сложности у провинций ИИ ещё 50/50 (exe `FUN_00678470`, флаг
//! `REBEL_SPAWN_CHANCE` — замерено). Лимиты: одна армия бунтовщиков и одна лоялистов на провинцию, 5 на
//! королевство, 50/50/20 на Европу (местные/лоялисты/знаменитые); после разгрома — не раньше 5 мин.

use super::rng::SimRng;
use super::tables::{HappinessConst, RebelConst, SimTables};

/// Наблюдение Q23a: строка «Священнослужители 1» в книге благочестия Англии без единого клирика.
/// Флаг `CLERGY_BASE`: источник единицы не найден.
pub const Q23A_CLERGY_PIETY: i64 = 1;

/// Ставка налога (`Texts/ui/taxratedlg.ini`: notax / nortax / tyrtax; `econst Tax0/1/4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum TaxRate {
    None,
    #[default]
    Normal,
    Double,
}

impl TaxRate {
    /// Золото на 100 жителей за такт (1.05: 0 / 5 / 10).
    pub fn gold_per_100(self, t: &SimTables) -> i64 {
        match self {
            TaxRate::None => t.econ.tax[0],
            TaxRate::Normal => t.econ.tax[1],
            TaxRate::Double => t.econ.tax[4],
        }
    }

    pub fn happiness(self, h: &HappinessConst) -> i64 {
        match self {
            TaxRate::None => h.tax_none,
            TaxRate::Normal => h.tax_fair,
            TaxRate::Double => h.tax_tyrannical,
        }
    }
}

/// Значение, которое со временем возвращается к нулю на `step` каждые `period_ms`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Drift {
    pub value: i64,
    acc_ms: u64,
}

impl Drift {
    pub fn add(&mut self, v: i64) {
        self.value += v;
    }

    pub fn set(&mut self, v: i64) {
        self.value = v;
        self.acc_ms = 0;
    }

    /// Шаг к нулю на |step| за каждый полный `period_ms`.
    pub fn decay(&mut self, dt_ms: u64, step: i64, period_ms: u64) {
        if self.value == 0 || period_ms == 0 || step == 0 {
            self.acc_ms = 0;
            return;
        }
        self.acc_ms += dt_ms;
        while self.acc_ms >= period_ms && self.value != 0 {
            self.acc_ms -= period_ms;
            let s = step.abs();
            self.value = if self.value > 0 {
                (self.value - s).max(0)
            } else {
                (self.value + s).min(0)
            };
        }
        if self.value == 0 {
            self.acc_ms = 0;
        }
    }
}

/// Династические события (`hconst dyn*`), порядок = [`HappinessConst::dynasty`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynastyEvent {
    KingDied,
    KingMarried,
    ChildDied,
    ChildMarried,
    HeirBorn,
}

/// Факторы уровня государства (действуют во всех его провинциях).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KingdomMood {
    pub war_exhaustion: Drift,
    war_acc_ms: u64,
    pub war_tax: Drift,
    pub dynasty: [Drift; 5],
}

impl KingdomMood {
    pub fn dynasty_event(&mut self, h: &HappinessConst, e: DynastyEvent) {
        let i = e as usize;
        self.dynasty[i].set(self.dynasty[i].value + h.dynasty[i].0);
    }

    pub fn dynasty_total(&self) -> i64 {
        self.dynasty.iter().map(|d| d.value).sum()
    }

    pub fn advance(&mut self, h: &HappinessConst, dt_ms: u64, at_war: bool) {
        if at_war {
            self.war_acc_ms += dt_ms;
            while self.war_acc_ms >= h.warexh_time {
                self.war_acc_ms -= h.warexh_time;
                self.war_exhaustion.value =
                    (self.war_exhaustion.value + h.warexh_val).max(h.warexh_cap);
            }
        } else {
            self.war_acc_ms = 0;
            self.war_exhaustion
                .decay(dt_ms, h.peaceexh_val, h.peaceexh_time);
        }
        self.war_tax.decay(dt_ms, h.war_tax_expire, h.war_tax_time);
        for (i, d) in self.dynasty.iter_mut().enumerate() {
            let (_, step, period) = h.dynasty[i];
            d.decay(dt_ms, step, period);
        }
    }
}

/// Факторы уровня провинции.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProvinceMood {
    pub plunder: Drift,
    pub battles: Drift,
    pub nostalgia: Drift,
    pub converting: bool,
    /// Сколько ещё игровых мс действует `RRLoyalists` (30 мин после завоевания чужой провинции).
    pub loyalists_ms: u64,
    /// За кого лоялисты (Q18): прежний владелец провинции — «старое королевство» правила ×8 и
    /// «исчезают, когда провинцию вернули»; ставит [`SimWorld::conquer`].
    #[serde(default)]
    pub loyal_patron: Option<usize>,
    /// Сколько ещё мс брать власть (`x:665750`, Q38): пока идёт — провинция не наша по праву и ничего не даёт.
    #[serde(default)]
    pub authority_ms: u64,
}

/// 30 минут лоялистов после завоевания (комментарий `rconst RRLoyalists`).
pub const LOYALISTS_MS: u64 = 30 * 60_000;

/// Власть в завоёванной провинции берётся за `RealmConvertGold` 6000 по `RealmConvertUpkeep` 100 за такт 5 с.
pub const AUTHORITY_MS: u64 = 5 * 60_000;

impl ProvinceMood {
    pub fn advance(&mut self, h: &HappinessConst, dt_ms: u64, at_peace: bool) {
        if at_peace {
            self.plunder.decay(dt_ms, h.peacepl_val, h.peacepl_time);
            self.battles
                .decay(dt_ms, h.peacebattle_val, h.peacebattle_time);
            self.nostalgia
                .decay(dt_ms, h.peacenostalgy_val, h.peacenostalgy_time);
        }
        self.loyalists_ms = self.loyalists_ms.saturating_sub(dt_ms);
        self.authority_ms = self.authority_ms.saturating_sub(dt_ms);
    }
}

/// Разбивка настроения провинции — строки окна «Настроение» (`Texts/economy/happiness.ini`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Happiness {
    pub war_exhaustion: i64,
    pub plunder: i64,
    pub battles: i64,
    pub nostalgia: i64,
    pub tax: i64,
    pub war_tax: i64,
    pub other_religion: i64,
    pub converting: i64,
    pub dynasty: i64,
    pub power: i64,
    pub buildings: i64,
    pub festivals: i64,
    pub governor: i64,
    /// «Знаменитый бунтарь» (группа «Мятежники», фактор 0x3c): сумма по армиям в провинции.
    pub famous_rebels: i64,
    /// Средство от беспорядков (Q5b; `TD*StartPower` → `EndPower`).
    pub remedy: i64,
}

impl Happiness {
    fn parts(&self) -> [i64; 15] {
        [
            self.war_exhaustion,
            self.plunder,
            self.battles,
            self.nostalgia,
            self.tax,
            self.war_tax,
            self.other_religion,
            self.converting,
            self.dynasty,
            self.power,
            self.buildings,
            self.festivals,
            self.governor,
            self.famous_rebels,
            self.remedy,
        ]
    }

    pub fn total(&self) -> i64 {
        self.parts().iter().sum()
    }

    /// Доля довольных, % (зелёные лица).
    pub fn happy_pct(&self) -> i64 {
        self.parts().iter().filter(|v| **v > 0).sum()
    }

    /// Доля недовольных, % (красные лица).
    pub fn unhappy_pct(&self) -> i64 {
        -self.parts().iter().filter(|v| **v < 0).sum::<i64>()
    }
}

/// Риск мятежа, % **со знаком**: −(Σ факторов державы + Σ факторов провинции), **без потолков** (Q23d, exe
/// `FUN_00657a80` = −провинция`[+0xec]`; ключи `rconst RR*` код не читает, разница вер и культур и
/// лоялисты отдельно не входят: вера — уже фактор настроения «Религия»). Отрицательный — запас
/// устойчивости (кадр 1.05 `124`: Бордо без налогов, настроение +5 → «Риск восстания. −5%», значок
/// зелёный). Окно показывает число как есть; шанс бунта — (риск + 1)/101 при риске ≥ 1.
pub fn revolt_risk(happiness: i64) -> i64 {
    -happiness
}

/// Риск с потолками `rconst RR*` (Q18, отчёт 540, mechanics §11.2, флаг `REVOLT_RISK_RCONST`):
/// каждый вклад ограничен — **счастье ±10** (все факторы настроения, кроме веры и Силы),
/// **Сила ±5**, **иная вера −3** (`RRDifReligion` — вместо −5 фактора настроения), **иная культура
/// −1** (`RRDifCulture`; в настроении культуры нет), **лоялисты −5** (`RRLoyalists`, пока идёт
/// 30-минутное окно после завоевания). Знаменитые бунтари и средства беспорядков входят в «счастье».
///
/// Ключи `RR*` — в соглашении настроения (отрицательный вклад повышает риск), риск = −Σ:
///
/// ```text
/// factors = clamp(hap − вера − Сила, RRHappinessMinCap…RRHappinessMaxCap)
///         + clamp(Сила, RRKPMinCap…RRKPMaxCap)
///         + (вера != ) ? RRDifReligion : 0
///         + (культура != ) ? RRDifCulture : 0
///         + (лоялисты) ? RRLoyalists : 0
/// risk = −factors
/// ```
pub fn revolt_risk_capped(
    h: &Happiness,
    r: &RebelConst,
    culture_diff: bool,
    loyalists: bool,
) -> i64 {
    // счастье без веры и Силы (они идут отдельными вкладиками)
    let mood = h.total() - h.other_religion - h.power;
    let mut factors = mood.clamp(r.rr_happiness_min, r.rr_happiness_max);
    factors += h.power.clamp(r.rr_kp_min, r.rr_kp_max);
    if h.other_religion != 0 {
        factors += r.rr_dif_religion;
    }
    if culture_diff {
        factors += r.rr_dif_culture;
    }
    if loyalists {
        factors += r.rr_loyalists;
    }
    -factors
}

/// Бросок бунта за проверку (Q23d, exe `FUN_00678470`: `Random(0, 100) > риск` → нет): шанс
/// (риск + 1)/101 при риске ≥ 1, при риске ≤ 0 — никогда.
pub fn rebels_roll(rng: &mut SimRng, risk: i64) -> bool {
    risk >= 1 && rng.below(101) as i64 <= risk
}

/// Риск для долей и полос: 0…100 % (отрицательный риск бунта не даёт).
pub fn risk_pct(risk: i64) -> i64 {
    risk.clamp(0, 100)
}

/// Сколько отрядов у бунтовщиков при риске `risk` % (None — риск ≤ 0).
pub fn rebel_squads(r: &RebelConst, risk: i64) -> Option<u32> {
    if risk <= 0 {
        return None;
    }
    r.spawn
        .iter()
        .find(|(perc, _)| risk <= *perc)
        .or(r.spawn.last())
        .map(|(_, n)| *n)
}

/// Сколько отрядов у лоялистов при «силе ностальгии» `pct` (таблица `SpawnLoyalists*`).
pub fn loyalist_squads(r: &RebelConst, pct: i64) -> Option<u32> {
    if pct <= 0 {
        return None;
    }
    r.spawn_loyalists
        .iter()
        .find(|(perc, _)| pct <= *perc)
        .or(r.spawn_loyalists.last())
        .map(|(_, n)| *n)
}

/// Армия бунтовщиков (абстрактно: армии на карте — M5/Q18).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RebelArmy {
    pub province: u16,
    /// Государство, в котором бунт (лоялисты — завоевавший державой провинции).
    pub kingdom: usize,
    pub squads: u32,
    pub loyalist: bool,
    pub famous: bool,
    /// Армия на карте (Q18, [`super::army::ArmyId`]); `None` — только запись учёта (головы нет).
    #[serde(default)]
    pub army: Option<super::army::ArmyId>,
}

/// Звёзды знаменитого мятежника: одна за `ExpNeededForLeavingKingdom` (800) опыта, не больше 10
/// (иначе «исчезновение 50 − 5 × звёзды» уходит в минус; флаг `REBEL_STARS`).
pub fn rebel_stars(xp: u32, need: u32) -> u32 {
    (xp / need.max(1)).min(10)
}

/// Учёт бунтов по Европе с лимитами `rconst`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RebelLedger {
    pub armies: Vec<RebelArmy>,
    /// По провинциям (индекс = id − 1): раньше этого игрового времени новых бунтовщиков нет.
    pub next_allowed_ms: Vec<u64>,
    /// По провинциям: время следующей проверки риска.
    pub next_check_ms: Vec<u64>,
    /// Опыт армий (индекс = индекс в `armies`; Q5b, [`super::unrest`]).
    pub experience: Vec<u32>,
    /// Q18: время следующей «мысли» бунтовщиков на карте (по армии).
    #[serde(default)]
    pub think_ms: std::collections::BTreeMap<super::army::ArmyId, u64>,
    /// Q18: по провинциям — время следующей проверки лоялистов (0 — не заведена).
    #[serde(default)]
    pub loyal_next_ms: Vec<u64>,
    /// Q18: выданные звёзды знаменитых (параллельно `experience`; за звезду — элита и бонус атаки).
    #[serde(default)]
    pub elite_stars: Vec<u8>,
}

impl RebelLedger {
    pub fn new(provinces: usize, r: &RebelConst, seed: u64) -> Self {
        let next_check_ms = (0..provinces)
            .map(|i| {
                let mut rng = SimRng::stream(seed, super::rng::Stream::RebelCheck, i as u64);
                rng.range(r.realms_check_min, r.realms_check_max)
            })
            .collect();
        Self {
            armies: Vec::new(),
            next_allowed_ms: vec![0; provinces],
            next_check_ms,
            experience: Vec::new(),
            think_ms: Default::default(),
            loyal_next_ms: vec![0; provinces],
            elite_stars: Vec::new(),
        }
    }

    /// Проверки лоялистов заведены (старое сохранение — пустой вектор).
    pub fn ensure_loyal(&mut self, provinces: usize) {
        if self.loyal_next_ms.len() < provinces {
            self.loyal_next_ms.resize(provinces, 0);
        }
    }

    pub fn in_province(&self, province: u16, loyalist: bool) -> u32 {
        self.armies
            .iter()
            .filter(|a| a.province == province && a.loyalist == loyalist)
            .count() as u32
    }

    pub fn in_kingdom(&self, kingdom: usize) -> u32 {
        self.armies
            .iter()
            .filter(|a| a.kingdom == kingdom && !a.loyalist)
            .count() as u32
    }

    fn in_europe(&self, loyalist: bool, famous: bool) -> u32 {
        self.armies
            .iter()
            .filter(|a| a.loyalist == loyalist && a.famous == famous)
            .count() as u32
    }

    /// Можно ли сейчас поднять бунт в провинции (лимиты и пауза после разгрома).
    pub fn can_spawn(
        &self,
        r: &RebelConst,
        province: u16,
        kingdom: usize,
        loyalist: bool,
        now_ms: u64,
    ) -> bool {
        let pi = province as usize - 1;
        if now_ms < self.next_allowed_ms[pi] {
            return false;
        }
        if loyalist {
            self.in_province(province, true) < r.max_loyalists_per_realm
                && self.in_europe(true, false) < r.loyalists_max
        } else {
            self.in_province(province, false) < r.max_rebels_per_realm
                && self.in_kingdom(kingdom) < r.max_rebels_per_kingdom
                && self.in_europe(false, false) < r.local_max
        }
    }

    /// Почему бунт не поднимается (для отладки и окна; `None` — можно).
    pub fn spawn_block(
        &self,
        r: &RebelConst,
        province: u16,
        kingdom: usize,
        loyalist: bool,
        now_ms: u64,
    ) -> Option<SpawnBlock> {
        let pi = province as usize - 1;
        if now_ms < self.next_allowed_ms[pi] {
            return Some(SpawnBlock::Pause {
                ready_ms: self.next_allowed_ms[pi],
            });
        }
        if loyalist {
            if self.in_province(province, true) >= r.max_loyalists_per_realm {
                return Some(SpawnBlock::Province);
            }
            if self.in_europe(true, false) >= r.loyalists_max {
                return Some(SpawnBlock::Europe);
            }
        } else {
            if self.in_province(province, false) >= r.max_rebels_per_realm {
                return Some(SpawnBlock::Province);
            }
            if self.in_kingdom(kingdom) >= r.max_rebels_per_kingdom {
                return Some(SpawnBlock::Kingdom);
            }
            if self.in_europe(false, false) >= r.local_max {
                return Some(SpawnBlock::Europe);
            }
        }
        None
    }

    pub fn spawn(&mut self, army: RebelArmy) {
        self.experience.resize(self.armies.len(), 0);
        self.elite_stars.resize(self.armies.len(), 0);
        self.armies.push(army);
        self.experience.push(0);
        self.elite_stars.push(0);
    }

    /// Индекс записи по армии на карте.
    pub fn index_of_army(&self, id: super::army::ArmyId) -> Option<usize> {
        self.armies.iter().position(|a| a.army == Some(id))
    }

    /// Армия разгромлена: следующая в этой провинции — не раньше `NextRebelsKillTime`.
    pub fn kill(&mut self, r: &RebelConst, index: usize, now_ms: u64) -> RebelArmy {
        let a = self.armies.remove(index);
        if index < self.experience.len() {
            self.experience.remove(index);
        }
        if index < self.elite_stars.len() {
            self.elite_stars.remove(index);
        }
        if let Some(id) = a.army {
            self.think_ms.remove(&id);
        }
        self.next_allowed_ms[a.province as usize - 1] = now_ms + r.next_rebels_kill_time;
        a
    }

    /// Разгром по армии на карте (`None` — записи нет).
    pub fn kill_by_army(
        &mut self,
        r: &RebelConst,
        id: super::army::ArmyId,
        now_ms: u64,
    ) -> Option<RebelArmy> {
        let i = self.index_of_army(id)?;
        Some(self.kill(r, i, now_ms))
    }

    /// Исчезла сама (бросок «исчезновения»): без паузы `NextRebelsKillTime`.
    pub fn disappear(&mut self, index: usize) -> Option<RebelArmy> {
        let a = self.armies.get(index)?;
        if let Some(id) = a.army {
            self.think_ms.remove(&id);
        }
        let a = self.armies.remove(index);
        if index < self.experience.len() {
            self.experience.remove(index);
        }
        if index < self.elite_stars.len() {
            self.elite_stars.remove(index);
        }
        Some(a)
    }

    /// Знаменитых по Европе меньше лимита (20)?
    pub fn famous_slot_free(&self, r: &RebelConst) -> bool {
        self.armies.iter().filter(|a| a.famous).count() < r.famous_max as usize
    }
}

/// Почему бунт не поднимается сейчас ([`RebelLedger::spawn_block`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnBlock {
    /// Пауза после разгрома (5 минут).
    Pause { ready_ms: u64 },
    /// Одна армия на провинцию.
    Province,
    /// Пять армий на королевство.
    Kingdom,
    /// Лимит Европы (50 местных / 50 лоялистских).
    Europe,
}
