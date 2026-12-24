//! `SimWorld` — состояние кампании для экономики: провинции (город, зоны, особенности, настроение),
//! государства (казна, двор, налоги, Сила, товары), дипломатия (войны, торговые договоры) и бунты.
//!
//! Мир не держит ссылок на таблицы: каждый метод получает `&SimTables` (в Bevy это два ресурса).
//!
//! **Порядок такта** ([`SimWorld::tick`]):
//! 1. [`SimWorld::refresh`]: товары и преимущества → выход провинций → настроение и риск →
//!    книга баланса (проход 1: база и дань сюзерену; проход 2: вассальные подношения, религия,
//!    Сила, модификатор ИИ, расходы, инфляция) и книга благочестия;
//! 2. казна: золото += сальдо, благочестие и книги с потолком 1000;
//! 3. город: еда на склад (с потолком), молоты в стройку, рост населения, рост зон;
//! 4. часы настроения (усталость от войны, военный налог, династия, грабёж, бои, ностальгия);
//! 5. заморские товары в пути; 6. проверки бунтов по расписанию `RealmsCheckTime`.
//!
//! Все величины целые, случайность — только [`SimRng`] от зерна мира: один `seed` → один мир.

use std::collections::BTreeSet;

use crate::data::politmap::ProvinceId;
use crate::data::world::{Period, ProvinceInfo, WorldData};

use super::army::BattleKind;
use super::clock::SimClock;
use super::court::{Court, CourtError, Knight, KnightId, RoyalRole, hire_cost};
use super::economy::{Balance, PietyBook, ProvinceOutput, SimConfig, province_output};
use super::features::allocate;
use super::goods::{
    ExoticImport, PartnerStats, TradeMode, TradeRoute, advantages_for, exotic_upkeep, trade_income,
};
use super::happiness::{
    DynastyEvent, Happiness, KingdomMood, LOYALISTS_MS, ProvinceMood, RebelArmy, RebelLedger,
    TaxRate, revolt_risk, revolt_risk_capped,
};
use super::power::{self, KP_MAX, KP_MIN, KpLoss};
use super::rng::{SimRng, Stream};
use super::tables::{
    Advantage, AdvantageSet, BuildingId, Faith, FeatureSet, GoodId, GoodSet, Profession,
    ReligionState, SimTables, Yield, culture_family,
};
use super::town::{
    Availability, BuildCtx, Construction, Lock, POP_SCALE, Town, TownUpgrade, start_pop_range,
    wonder_cap, wonder_group,
};
use super::treasury::{Treasury, inflation_pct};
use super::unrest::{Remedy, Unrest};
use super::zones::{Zone, grow, start_zones};

/// Провинция в симуляции.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProvinceState {
    pub id: ProvinceId,
    pub key: String,
    /// Индекс государства в [`SimWorld::kingdoms`].
    pub owner: Option<usize>,
    /// Вера жителей (`religion_override` провинции, иначе вера владельца на старте).
    pub faith: Faith,
    /// Семья культур (`culture_family`), `None` — нейтральна.
    #[serde(with = "super::save::culture")]
    pub culture: Option<super::save::StaticStr>,
    pub town: Town,
    pub zones: Vec<Zone>,
    /// Прошло с последнего подъёма зоны (мс × скорость, `zones::grow`).
    #[serde(default)]
    pub zone_clock: u64,
    pub features: FeatureSet,
    pub governor: Option<KnightId>,
    pub mood: ProvinceMood,
    /// Последний расчёт (обновляет [`SimWorld::refresh`]).
    pub output: ProvinceOutput,
    pub happiness: Happiness,
    /// Риск мятежа, % со знаком (отрицательный — запас устойчивости, `happiness::revolt_risk`).
    pub risk: i64,
    /// Беспорядки в городе (Q5b, [`super::unrest`]).
    pub unrest: Unrest,
}

/// Государство в симуляции.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KingdomState {
    pub key: String,
    pub suzerain: Option<usize>,
    pub religion: ReligionState,
    #[serde(with = "super::save::culture")]
    pub culture: Option<super::save::StaticStr>,
    pub capital: Option<ProvinceId>,
    pub provinces: Vec<ProvinceId>,
    pub treasury: Treasury,
    pub court: Court,
    pub tax: TaxRate,
    /// Сила державы −5…+5.
    pub power: i64,
    /// Талант короля «Экономика», звёзды 0…3 (на старте 0: в `kings.json` таланта нет — флаг
    /// `KING_TALENTS_START`).
    pub king_economy: u8,
    pub mood: KingdomMood,
    /// Игровое время, с которого снова можно собрать военный налог.
    pub war_tax_ready_ms: u64,
    pub routes: Vec<TradeRoute>,
    pub imports: Vec<ExoticImport>,
    /// Товары державы (свои + по торговым путям + заморские), обновляет `refresh`.
    pub goods: GoodSet,
    pub advantages: AdvantageSet,
    pub balance: Balance,
    pub piety: PietyBook,
    /// Книги за такт.
    pub books: i64,
}

/// События такта (для UI и журнала).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimEvent {
    /// Q38: власть в завоёванной провинции игрока взята (`voice/messages/assimilation over`).
    AuthorityOver {
        province: ProvinceId,
    },
    BuildingDone {
        province: ProvinceId,
        building: BuildingId,
    },
    ZonesGrown {
        province: ProvinceId,
        count: u32,
    },
    ImportArrived {
        kingdom: usize,
        good: GoodId,
    },
    /// Q8: ввоз прекращён — провинция с адмиралтейством потеряна (`SimWorld::prune_imports`).
    ImportLost {
        kingdom: usize,
        good: GoodId,
        province: ProvinceId,
    },
    /// Q8: преимущество получено / утрачено (пересчёт товаров в `refresh`).
    AdvantageGained {
        kingdom: usize,
        advantage: Advantage,
    },
    AdvantageLost {
        kingdom: usize,
        advantage: Advantage,
    },
    /// Q8: у державы все десять преимуществ — предложение малой победы (`Texts/newsf/advantagescomplete`).
    MinorVictory {
        kingdom: usize,
    },
    RebelsRose {
        province: ProvinceId,
        kingdom: usize,
        squads: u32,
    },
    /// Q18: лоялисты подняли знамя за прежнего хозяина (провинция, завоевавший держава,
    /// покровитель, отрядов).
    LoyalistsRose {
        province: ProvinceId,
        kingdom: usize,
        patron: Option<usize>,
        squads: u32,
    },
    /// Q18: знаменитый мятежник взял город и основал государство с именем провинции.
    RebelKingdom {
        province: ProvinceId,
        kingdom: usize,
        army: super::army::ArmyId,
    },
    /// Q5b: город достиг нового уровня (подъём занимает `SimConfig::town_upgrade_ticks`).
    TownUpgraded {
        province: ProvinceId,
        level: u32,
    },
    /// Q5b: в городе беспорядки (`DISORDER_TRIGGER`: настроение ≤ `CapMin`, или консоль `disorder`).
    DisorderStarted {
        province: ProvinceId,
        kingdom: usize,
    },
    /// Q5b: беспорядки сняты средством (`remedy`) или кончилось честное слово (`None`).
    DisorderEnded {
        province: ProvinceId,
        kingdom: usize,
        remedy: Option<Remedy>,
    },
    /// Q5b: беспорядки дольше `TDRaiseIndTime` — провинция грозит отложиться
    /// (`msg;disorder_active_independance`), поднимаются бунтовщики.
    DisorderIndependence {
        province: ProvinceId,
        kingdom: usize,
    },
    /// Двор (Q9): найм, уровни, шпионы, пленники.
    Court(super::knights_world::CourtEvent),
    /// Королевская семья (Q10): рождения, браки, смерть короля и наследование, претензии.
    Family(super::family::FamilyEvent),
    /// Армии (Q14): поход, бой, голод, наёмники, корабли.
    Army(super::army::ArmyEvent),
    /// Вера (Q12): обращения, отлучения, папа, походы, автокефалия, джихад.
    Religion(super::religion::ReligionEvent),
    /// Шпионы (Q13): миссии, мятежи армий, марионетки.
    Spy(super::spies_world::SpyEvent),
    /// Осады (Q17): атрит, пролом, ворота, машины, вылазки, взятие города.
    Siege(super::siege::SiegeEvent),
}

/// Почему действие не выполнено.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionError {
    NoProvince,
    NotOwner,
    NoGold {
        need: i64,
    },
    NoFood {
        need: i64,
    },
    NoPiety {
        need: i64,
    },
    NoBooks {
        need: i64,
    },
    Unavailable(Availability),
    /// Уже идёт стройка / импорт / путь занят.
    Busy,
    NothingToDo,
    MaxLevel,
    Cooldown {
        ready_ms: u64,
    },
    CourtFull,
    NoKnight,
    WrongProfession,
    NoAgreement,
    AtWar,
    NeedAdmiralty,
    NotExotic,
    AlreadyHave,
    /// Q5b: нужна постройка (например, таверна для «Пива»).
    NeedBuilding(BuildingId),
    /// Q5b: ручного подъёма уровня города в 1.05 нет (`SimConfig::manual_town_upgrade` выключен).
    NoManualUpgrade,
}

/// Состояние кампании.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SimWorld {
    pub period: Period,
    pub seed: u64,
    pub config: SimConfig,
    pub clock: SimClock,
    /// Сколько экономических тактов отыграно.
    pub ticks_done: u64,
    /// Держава игрока (без модификатора дохода ИИ).
    pub player: Option<usize>,
    /// Индекс = id − 1.
    pub provinces: Vec<ProvinceState>,
    pub kingdoms: Vec<KingdomState>,
    /// Пары (меньший, больший индекс).
    pub wars: BTreeSet<(usize, usize)>,
    pub trade_agreements: BTreeSet<(usize, usize)>,
    pub rebels: RebelLedger,
    /// Дипломатия Q11: отношения, договоры и сроки, правители, слухи ([`super::diplomacy`]).
    #[serde(default)]
    pub diplomacy: super::diplomacy::Diplomacy,
    /// Армии, гарнизоны, лагеря наёмников, бои (Q14, [`super::army`]).
    #[serde(default)]
    pub armies: super::army::ArmyWorld,
    /// ИИ королевств (Q21, [`super::ai`]): таймеры ходов, миссии армий, счётчики.
    #[serde(default)]
    pub ai: super::ai::AiState,
    /// Граф карты для армий — данные карты, не состояние: не сохраняется, ставит Bevy-слой
    /// ([`SimWorld::set_army_map`]).
    #[serde(skip)]
    pub army_map: super::army_map::MapRef,
    /// Выборы императора Q19: титул, текущие и последние выборы ([`super::elections`]).
    #[serde(default)]
    pub elections: super::elections::Elections,
    /// Вера Q12: обращения, счета отлучения, папа, походы, патриархи, джихады ([`super::religion`]).
    #[serde(default)]
    pub religion: super::religion::Religion,
    /// Шпионская служба Q13: готовность, таймеры ИИ, пытки, журнал ([`super::spies`]).
    #[serde(default)]
    pub spies: super::spies::SpyBook,
    /// Авторасчёт боя Q15: идущие бои, мораль армий, отчёты ([`super::battle`]).
    #[serde(default)]
    pub combat: super::battle::Combat,
    /// Осады и штурм Q17: работы у стен, атрит, вылазки, взятые города ([`super::siege`]).
    #[serde(default)]
    pub sieges: super::siege::Sieges,
    /// Концовки и счёт Q22: итог партии, статистика `CGameStatistic`, срок автосохранения
    /// ([`super::endgame`]).
    #[serde(default)]
    pub endgame: super::endgame::Endgame,
    /// Не сохраняется: события такта забирает UI (`take_events`).
    #[serde(skip)]
    pub events: Vec<SimEvent>,
}

fn pair(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

const EVENTS_CAP: usize = 4096;

impl SimWorld {
    /// Стартовый мир эпохи: города, зоны и особенности генерируются от `seed`.
    pub fn new(
        world: &WorldData,
        t: &SimTables,
        period: Period,
        seed: u64,
        config: SimConfig,
    ) -> Self {
        let setup = world.period(period);
        let dev = t.devlevel(period);
        let features = allocate(&world.provinces, seed, config.features);
        let kingdoms: Vec<KingdomState> = setup
            .kingdoms
            .iter()
            .map(|k| {
                let faith = Faith::parse(&k.religion).unwrap_or(Faith::Catholic);
                let mut court = Court::default();
                // король при дворе — маршал из королевской семьи, без жалованья; остальной стартовый
                // двор движок генерирует сам, в данных его нет (флаг `START_COURT`)
                let _ = court.add(Knight {
                    royal: true,
                    royal_role: Some(RoyalRole::King),
                    ..Knight::new(Profession::Marshal, 0)
                });
                KingdomState {
                    key: k.key.clone(),
                    suzerain: k.suzerain,
                    religion: ReligionState::initial(faith),
                    culture: t
                        .kingdom_culture
                        .get(&k.key)
                        .and_then(|c| culture_family(c)),
                    capital: k.capital,
                    provinces: k.provinces.clone(),
                    treasury: Treasury::new(t),
                    court,
                    tax: TaxRate::Normal,
                    power: 0,
                    king_economy: 0,
                    mood: KingdomMood::default(),
                    war_tax_ready_ms: 0,
                    routes: Vec::new(),
                    imports: Vec::new(),
                    goods: GoodSet::default(),
                    advantages: AdvantageSet::default(),
                    balance: Balance::default(),
                    piety: PietyBook::default(),
                    books: 0,
                }
            })
            .collect();
        let mut provinces = Vec::with_capacity(world.provinces.len());
        for (i, p) in world.provinces.iter().enumerate() {
            debug_assert_eq!(p.id as usize, i + 1, "провинции по порядку id");
            let owner = setup.owner_index(p.id);
            let faith = p
                .religion
                .as_deref()
                .and_then(Faith::parse)
                .or_else(|| owner.map(|k| kingdoms[k].religion.faith()))
                .unwrap_or(Faith::Catholic);
            let build_faith = owner.map_or(faith, |k| kingdoms[k].religion.faith());
            let fs = features[i];
            let town = start_town(t, p, period, build_faith, fs, seed);
            let mut zrng = SimRng::stream(seed, Stream::ZoneLevels, p.id as u64);
            provinces.push(ProvinceState {
                id: p.id,
                key: p.key.clone(),
                owner,
                faith,
                culture: t
                    .province_culture
                    .get(&p.key)
                    .and_then(|c| culture_family(c)),
                town,
                zones: start_zones(&p.rural, dev, &mut zrng),
                zone_clock: 0,
                features: fs,
                governor: None,
                mood: ProvinceMood::default(),
                output: ProvinceOutput::default(),
                happiness: Happiness::default(),
                risk: 0,
                unrest: Unrest::default(),
            });
        }
        let mut w = Self {
            period,
            seed,
            clock: SimClock::new(config.tick_ms),
            config,
            ticks_done: 0,
            player: setup.default_player(),
            rebels: RebelLedger::new(provinces.len(), &t.rebels, seed),
            provinces,
            kingdoms,
            wars: BTreeSet::new(),
            trade_agreements: BTreeSet::new(),
            diplomacy: Default::default(),
            armies: Default::default(),
            ai: Default::default(),
            army_map: Default::default(),
            elections: Default::default(),
            religion: Default::default(),
            spies: Default::default(),
            combat: Default::default(),
            sieges: Default::default(),
            endgame: Default::default(),
            events: Vec::new(),
        };
        w.init_garrisons();
        w.refresh(t);
        // Q8: стартовые преимущества — не «получены», события начального пересчёта не нужны
        w.events.clear();
        w
    }

    // -----------------------------------------------------------------------------------------
    // доступ
    // -----------------------------------------------------------------------------------------

    pub fn province(&self, id: ProvinceId) -> Option<&ProvinceState> {
        self.provinces.get((id as usize).checked_sub(1)?)
    }

    pub(crate) fn province_mut(
        &mut self,
        id: ProvinceId,
    ) -> Result<&mut ProvinceState, ActionError> {
        let i = (id as usize)
            .checked_sub(1)
            .ok_or(ActionError::NoProvince)?;
        self.provinces.get_mut(i).ok_or(ActionError::NoProvince)
    }

    pub fn province_by_key(&self, key: &str) -> Option<&ProvinceState> {
        self.provinces
            .iter()
            .find(|p| p.key.eq_ignore_ascii_case(key))
    }

    pub fn kingdom_index(&self, key: &str) -> Option<usize> {
        self.kingdoms
            .iter()
            .position(|k| k.key.eq_ignore_ascii_case(key))
    }

    /// Вассалы государства.
    pub fn vassals_of(&self, k: usize) -> Vec<usize> {
        (0..self.kingdoms.len())
            .filter(|&v| self.kingdoms[v].suzerain == Some(k))
            .collect()
    }

    pub fn at_war(&self, a: usize, b: usize) -> bool {
        self.wars.contains(&pair(a, b))
    }

    pub(crate) fn in_any_war(&self, k: usize) -> bool {
        self.wars.iter().any(|&(a, b)| a == k || b == k)
    }

    /// Население державы: сумма целых жителей провинций (exe: книга `[0x4c]`).
    pub fn population(&self, k: usize) -> i64 {
        self.owned(k).map(|p| p.town.population()).sum::<i64>()
    }

    /// Провинции державы по номерам.
    pub fn provinces_of(&self, k: usize) -> Vec<ProvinceId> {
        (1..=self.provinces.len() as ProvinceId)
            .filter(|&p| self.province(p).is_some_and(|x| x.owner == Some(k)))
            .collect()
    }

    fn owned(&self, k: usize) -> impl Iterator<Item = &ProvinceState> {
        self.provinces.iter().filter(move |p| p.owner == Some(k))
    }

    /// Сколько чудес группы постройки `b` построено или строится по Европе.
    pub fn wonders_in_europe(&self, t: &SimTables, b: BuildingId) -> u32 {
        let Some(g) = wonder_group(t, b) else {
            return 0;
        };
        let same = |x: BuildingId| wonder_group(t, x) == Some(g);
        self.provinces
            .iter()
            .map(|p| {
                p.town.built.iter().filter(|&&x| same(x)).count() as u32
                    + p.town
                        .construction
                        .as_ref()
                        .is_some_and(|c| same(c.building)) as u32
            })
            .sum()
    }

    /// Можно ли строить `b` в провинции (окно города, Q6).
    pub fn availability(&self, t: &SimTables, id: ProvinceId, b: BuildingId) -> Availability {
        let Some(p) = self.province(id) else {
            return Availability::Never(Vec::new());
        };
        let faith = p
            .owner
            .map_or(p.faith, |k| self.kingdoms[k].religion.faith());
        let count = |x: BuildingId| self.wonders_in_europe(t, x);
        let ctx = BuildCtx {
            features: p.features,
            faith,
            wonders_in_europe: &count,
        };
        p.town.availability(t, b, &ctx)
    }

    /// Q5b: доступность для закладки сейчас — [`Self::availability`] плюс [`Availability::Blocked`] с
    /// [`Lock::Busy`] (идёт другая стройка) и [`Lock::NoGold`] (в казне меньше цены). Окно города берёт её.
    pub fn build_availability(&self, t: &SimTables, id: ProvinceId, b: BuildingId) -> Availability {
        let a = self.availability(t, id, b);
        if a != Availability::Available {
            return a;
        }
        let Some(p) = self.province(id) else {
            return a;
        };
        let mut locks = Vec::new();
        if p.town.construction.is_some() {
            locks.push(Lock::Busy);
        }
        let gold = p.owner.map_or(0, |k| self.kingdoms[k].treasury.gold);
        if t.buildings[b].cost_gold > gold {
            locks.push(Lock::NoGold);
        }
        if locks.is_empty() {
            a
        } else {
            Availability::Blocked(locks)
        }
    }

    /// Сумма военного налога сейчас (Q23a: 50 × население).
    pub fn war_tax_amount(&self, t: &SimTables, k: usize) -> i64 {
        self.population(k) * t.econ.war_taxes_per_villager
    }

    /// Цена следующей ступени Силы: (благочестие, золото).
    pub fn power_cost(&self, t: &SimTables, k: usize) -> (i64, i64) {
        let kd = &self.kingdoms[k];
        let faith = kd.religion.faith();
        let (mut n, mut rel, mut cul) = (0, 0, 0);
        for p in self.owned(k) {
            n += 1;
            rel += (p.faith != faith) as i64;
            cul += (p.culture.is_some() && kd.culture.is_some() && p.culture != kd.culture) as i64;
        }
        power::raise_cost(t, n, rel, cul, kd.king_economy)
    }

    // -----------------------------------------------------------------------------------------
    // расчёт
    // -----------------------------------------------------------------------------------------

    /// Пересчитать товары, выход провинций, настроение и книги баланса (без изменения казны).
    pub fn refresh(&mut self, t: &SimTables) {
        let nk = self.kingdoms.len();
        // Q8: ввоз без своего адмиралтейства прекращается сразу (`goods::prune_imports`)
        self.prune_imports(t);
        // 1. товары: свои → по путям → заморские; преимущества
        let mut produced = vec![GoodSet::default(); nk];
        for p in &self.provinces {
            if let Some(k) = p.owner {
                for &b in &p.town.built {
                    if let Some(g) = t.buildings[b].produces {
                        produced[k].insert(g);
                    }
                }
            }
        }
        for k in 0..nk {
            let mut goods = produced[k];
            for r in &self.kingdoms[k].routes {
                if let TradeMode::Import(g) = r.mode
                    && self.trade_agreements.contains(&pair(k, r.partner))
                    && produced[r.partner].has(g)
                {
                    goods.insert(g);
                }
            }
            for i in &self.kingdoms[k].imports {
                if i.active() {
                    goods.insert(i.good);
                }
            }
            let before = self.kingdoms[k].advantages;
            self.kingdoms[k].goods = goods;
            self.kingdoms[k].advantages = advantages_for(t, goods);
            // Q8: получено / утрачено / все десять
            self.advantage_events(k, before, self.kingdoms[k].advantages);
        }

        // 2–3. провинции: выход, настроение, риск
        let works = self.working_provinces();
        let h = &t.happiness;
        let now = self.tick_time_ms();
        for pi in 0..self.provinces.len() {
            let Some(k) = self.provinces[pi].owner else {
                let p = &mut self.provinces[pi];
                p.output = ProvinceOutput::default();
                p.happiness = Happiness::default();
                p.risk = 0;
                continue;
            };
            let kd = &self.kingdoms[k];
            let p = &self.provinces[pi];
            let gov = p.governor.and_then(|id| kd.court.get(id));
            let mut out = province_output(t, &self.config, &p.town, &p.zones, kd.advantages, gov);
            if !works[pi] {
                out.yield_ = Yield::ZERO;
                out.piety = PietyBook::default();
            }
            let other_religion = p.faith != kd.religion.faith();
            // код 1.05: чужая или языческая вера провинции — благочестия нет вовсе
            if other_religion || p.faith == Faith::Pagan {
                out.piety = PietyBook::default();
                out.yield_.piety = 0;
            }
            let festivals = if kd.advantages.has(Advantage::SpringFestival) {
                let prm = &t.advantage(Advantage::SpringFestival).params;
                let inn = p.town.has_id(t, "inn") as i64 * prm.first().copied().unwrap_or(2);
                let hostel = p.town.has_id(t, "hostel") as i64 * prm.get(1).copied().unwrap_or(5);
                inn + hostel
            } else {
                0
            };
            let hap = Happiness {
                war_exhaustion: kd.mood.war_exhaustion.value,
                plunder: p.mood.plunder.value,
                battles: p.mood.battles.value,
                nostalgia: p.mood.nostalgia.value,
                tax: kd.tax.happiness(h),
                war_tax: kd.mood.war_tax.value,
                other_religion: if other_religion { h.rel_different } else { 0 },
                converting: if p.mood.converting {
                    h.rel_converting
                } else {
                    0
                },
                dynasty: kd.mood.dynasty_total(),
                power: power::happiness(t, kd.power),
                buildings: p.town.happiness_from_buildings(t),
                festivals,
                governor: out.governor_happiness,
                // Q5b: фактор 0x3c — армии знаменитых бунтарей в провинции
                famous_rebels: self.rebels.famous_rows(p.id as u16).iter().sum(),
                remedy: p.unrest.remedy.value(now),
            };
            // риск мятежа: Q23d (exe `FUN_00657a80`) — −Σ факторов; Q18 — потолки `rconst RR*`
            // (счастье ±10, Сила ±5, вера −3, культура −1, лоялисты −5), флаг `REVOLT_RISK_RCONST`
            let loyalists = p.mood.loyalists_ms > 0;
            let culture_diff =
                p.culture.is_some() && kd.culture.is_some() && p.culture != kd.culture;
            let risk = if self.config.rebels.risk_caps {
                revolt_risk_capped(&hap, &t.rebels, culture_diff, loyalists)
            } else {
                revolt_risk(hap.total())
            };
            let p = &mut self.provinces[pi];
            p.output = out;
            p.happiness = hap;
            p.risk = risk;
        }

        // 4. баланс, проход 1: база без вассалов и дань сюзерену
        let mut base0 = vec![0i64; nk];
        let mut tribute = vec![0i64; nk];
        let mut books_raw = vec![0i64; nk];
        let mut piety_raw = vec![PietyBook::default(); nk];
        let mut balances = vec![Balance::default(); nk];
        let mut payers_milli = vec![0i64; nk];
        let mut towns = vec![0i64; nk];
        let mut working = vec![0i64; nk];
        for (pi, p) in self.provinces.iter().enumerate() {
            let Some(k) = p.owner else { continue };
            towns[k] += 1;
            if !works[pi] {
                continue;
            }
            working[k] += 1;
            // Q23d: налоги = Tax[ставка] × население / 100, целые жители, от риска не зависят
            // (exe `FUN_005f9480`, флаг `TAX_PAYERS`)
            payers_milli[k] += p.town.population() * POP_SCALE;
            balances[k].town_tributes += p.output.yield_.gold;
            books_raw[k] += p.output.yield_.books;
            piety_raw[k].add(&p.output.piety);
        }
        for k in 0..nk {
            let kd = &self.kingdoms[k];
            let b = &mut balances[k];
            b.taxes = payers_milli[k] * kd.tax.gold_per_100(t) / (100 * POP_SCALE);
            b.trade = self.trade_line(t, k);
            b.king = t.king_economy.town_gold(kd.king_economy) * working[k];
            base0[k] = b.base();
            let rel = t.religion_mod(kd.religion).gold_pct;
            let income0 =
                base0[k] + base0[k] * rel / 100 + base0[k] * power::income_pct(t, kd.power) / 100;
            if kd.suzerain.is_some() && towns[k] > 0 {
                tribute[k] = income0.max(0) * self.config.vassal_tribute_pct / 100;
            }
        }
        // проход 2: подношения вассалов, проценты, ИИ, расходы, инфляция
        let hq_owner = self
            .province_by_key(self.config.orthodox_hq_province)
            .and_then(|p| p.owner);
        let ai_mod = t.difficulty(self.config.difficulty).ai_income_modifier;
        for k in 0..nk {
            let kd = &self.kingdoms[k];
            let mut b = balances[k];
            if towns[k] == 0 {
                self.kingdoms[k].balance = Balance::default();
                self.kingdoms[k].piety = PietyBook::default();
                self.kingdoms[k].books = 0;
                continue;
            }
            // Q23d (exe `FUN_005f79c0`): держава-вассал подношений своих вассалов не получает
            // (флаг `VASSAL_CHAIN`)
            b.vassals = if kd.suzerain.is_some() {
                0
            } else {
                (0..nk)
                    .filter(|&v| self.kingdoms[v].suzerain == Some(k))
                    .map(|v| tribute[v])
                    .sum()
            };
            if hq_owner == Some(k) && kd.religion.faith() == Faith::Orthodox {
                b.religion = (0..nk)
                    .filter(|&j| {
                        j != k && self.kingdoms[j].religion == ReligionState::OrthodoxDependent
                    })
                    .map(|j| base0[j].max(0) * t.econ.orthodox_hq_total_inc_perc / 100)
                    .sum();
            }
            let rm = t.religion_mod(kd.religion);
            b.finish_income(rm.gold_pct, kd.power, t.econ.kp_prod_mod);
            b.wages = kd.court.wages(t, self.config.traders_pay_wages);
            let active = kd.imports.iter().filter(|i| i.active()).count();
            b.exotics = exotic_upkeep(t, active, self.config.exotic_upkeep, kd.king_economy);
            b.tribute_out = tribute[k];
            b.finish(inflation_pct(t, kd.treasury.gold, b.income));
            // Q23d (exe `FUN_005f65f0`): модификатор ИИ 100/125/150 % умножает только положительный
            // прирост при зачислении в казну — в книге строки нет, в дань и инфляцию не входит
            if self.player != Some(k) && ai_mod != 100 && b.total > 0 {
                b.ai_bonus = b.total * (ai_mod - 100) / 100;
            }

            let mut pb = piety_raw[k];
            pb.clerics += self.config.clergy_base_piety;
            pb.religion_pct = rm.piety_pct;
            pb.religion = pb.base() * rm.piety_pct / 100;
            pb.total = pb.base() + pb.religion;
            // Q12: у язычников благочестия нет, в джихаде приход останавливается
            if self.piety_stopped(k) {
                pb.total = 0;
            }
            let books = books_raw[k] + books_raw[k] * rm.books_pct / 100;

            let kd = &mut self.kingdoms[k];
            kd.balance = b;
            kd.piety = pb;
            kd.books = books;
        }
    }

    /// Какие провинции кормят державу (`x:65d2e0`, Q38): не в беспорядках (`DISORDER_EFFECTS`), не в осаде и уже
    /// под властью хозяина. Остальные не дают ничего — ни налогов, ни товаров земли, ни работы на стройке.
    fn working_provinces(&self) -> Vec<bool> {
        let mut works: Vec<bool> = (self.provinces.iter())
            .map(|p| {
                p.mood.authority_ms == 0 && !(self.config.unrest.no_taxes && p.unrest.in_riot())
            })
            .collect();
        for b in self.armies.battles.values() {
            if matches!(b.kind, BattleKind::TownAssault | BattleKind::Siege)
                && let Some(w) = works.get_mut(b.province as usize - 1)
            {
                *w = false;
            }
        }
        works
    }

    /// Торговый потенциал державы: доход пути с купцом нулевого уровня («Экономика» чужой державы).
    pub fn trade_potential(&self, t: &SimTables, k: usize) -> i64 {
        trade_income(t, self.partner_stats(t, k), 0, false)
    }

    fn partner_stats(&self, t: &SimTables, k: usize) -> PartnerStats {
        let (market, guild) = (t.b("market"), t.b("merchant guild"));
        let mut s = PartnerStats::default();
        for p in self.owned(k) {
            s.towns += 1;
            s.town_levels_sum += p.town.level as i64;
            s.markets += p.town.has_or_upgrade(t, market) as i64;
            s.guilds += p.town.has(guild) as i64;
        }
        s
    }

    /// Доход за такт от торговли купца с державой `partner` (список «Торговать с…»).
    pub fn route_profit(&self, t: &SimTables, k: usize, partner: usize, stars: u8) -> i64 {
        let silk = self.kingdoms[k].advantages.has(Advantage::SilkRoute);
        trade_income(t, self.partner_stats(t, partner), stars, silk)
    }

    fn trade_line(&self, t: &SimTables, k: usize) -> i64 {
        let kd = &self.kingdoms[k];
        let silk = kd.advantages.has(Advantage::SilkRoute);
        kd.routes
            .iter()
            .filter(|r| r.mode == TradeMode::Gold)
            .filter(|r| self.trade_agreements.contains(&pair(k, r.partner)))
            .filter_map(|r| {
                let m = kd.court.get(r.merchant)?;
                (m.profession == Profession::Merchant)
                    .then(|| trade_income(t, self.partner_stats(t, r.partner), m.stars, silk))
            })
            .sum()
    }

    // -----------------------------------------------------------------------------------------
    // время
    // -----------------------------------------------------------------------------------------

    /// Прошло `real_ms` реального времени (с учётом скорости и паузы). Возвращает число тактов.
    /// Армии (Q14) шагают по [`super::army::ARMY_STEP_MS`] вперемешку с тактами: до конца каждого
    /// такта, затем такт, затем до текущего игрового времени — шаг не зависит от нарезки кадров.
    pub fn advance(&mut self, t: &SimTables, real_ms: u64) -> u64 {
        // Q34, «Боевая пауза»: мир стоит, пока игрок ведёт бой в боевом виде
        if let Some(bid) = self.battle_held() {
            self.hold_advance(t, bid, self.clock.scaled(real_ms));
            self.endgame_observe(t);
            return 0;
        }
        let n = self.clock.advance_real(real_ms);
        self.ticks_with_armies(t, n);
        n
    }

    /// Отыграть ровно `n` тактов (часы двигаются вместе).
    pub fn run_ticks(&mut self, t: &SimTables, n: u64) {
        let ticks = self.clock.advance_game(n * self.clock.tick_ms);
        self.ticks_with_armies(t, ticks);
    }

    fn ticks_with_armies(&mut self, t: &SimTables, n: u64) {
        // Q21: ходы ИИ встают между шагами армий (`ai_armies_to`)
        for _ in 0..n {
            let end = (self.ticks_done + 1) * self.clock.tick_ms;
            self.ai_armies_to(t, end);
            self.tick(t);
        }
        self.ai_armies_to(t, self.clock.game_ms);
        // Q22: события боёв приходят между тактами и уходят в UI в том же кадре
        self.endgame_observe(t);
    }

    /// Игровое время конца последнего отыгранного такта.
    pub fn tick_time_ms(&self) -> u64 {
        self.ticks_done * self.clock.tick_ms
    }

    /// Один экономический такт.
    pub fn tick(&mut self, t: &SimTables) {
        self.refresh(t);
        self.ticks_done += 1;
        let dt = self.clock.tick_ms;
        let now = self.tick_time_ms();
        let e = &t.econ;

        for kd in &mut self.kingdoms {
            if kd.provinces.is_empty() && kd.balance == Balance::default() {
                continue;
            }
            kd.treasury.gold += kd.balance.total + kd.balance.ai_bonus;
            kd.treasury.add_piety(kd.piety.total);
            kd.treasury.add_books(kd.books);
        }

        let mut events = Vec::new();
        for p in &mut self.provinces {
            if p.owner.is_none() {
                continue;
            }
            let out = &p.output;
            p.town.food = (p.town.food + out.yield_.food).clamp(0, out.food_storage.max(0));
            if let Some(b) = p.town.work(t, out.yield_.workers) {
                events.push(SimEvent::BuildingDone {
                    province: p.id,
                    building: b,
                });
            }
            // Q5b: подъём уровня города идёт тактами
            if let Some(level) = p.town.advance_upgrade() {
                events.push(SimEvent::TownUpgraded {
                    province: p.id,
                    level,
                });
            }
            // Q23d: +`GrowthRate` в накопитель за секунду игры, при `GrowthScale` — +1 житель:
            // +1 за 100 с (exe `FUN_0066fb70`, таймер 1000 мс); ×`Farmer3Birth` % у управляющего 3★
            let max = out.max_pop * POP_SCALE;
            let birth = POP_SCALE * e.growth_rate * dt as i64 * out.birth_pct
                / (1000 * e.growth_scale.max(1) * 100);
            if p.town.pop_milli < max {
                p.town.pop_milli = (p.town.pop_milli + birth).min(max);
            }
            let n = grow(
                &mut p.zones,
                &mut p.zone_clock,
                p.town.castle_level(),
                dt,
                out.zone_growth_pct,
            );
            if n > 0 {
                events.push(SimEvent::ZonesGrown {
                    province: p.id,
                    count: n,
                });
            }
        }

        let h = &t.happiness;
        let at_war: Vec<bool> = (0..self.kingdoms.len())
            .map(|k| self.in_any_war(k))
            .collect();
        for (k, kd) in self.kingdoms.iter_mut().enumerate() {
            kd.mood.advance(h, dt, at_war[k]);
            for i in &mut kd.imports {
                if i.remaining_ms > 0 {
                    // Q8: от срока прихода `due_ms` (до Q8 — вычитанием такта)
                    i.remaining_ms = if i.due_ms > 0 {
                        i.due_ms.saturating_sub(now)
                    } else {
                        i.remaining_ms.saturating_sub(dt)
                    };
                    if i.remaining_ms == 0 {
                        events.push(SimEvent::ImportArrived {
                            kingdom: k,
                            good: i.good,
                        });
                    }
                }
            }
        }
        for p in &mut self.provinces {
            let peace = p.owner.is_none_or(|k| !at_war[k]);
            let taking = p.mood.authority_ms > 0;
            p.mood.advance(h, dt, peace);
            // Q38 (`x:665750`): власть взята — провинция наша по праву
            if taking
                && p.mood.authority_ms == 0
                && let Some(h) = self.diplomacy.memory.home.get_mut(p.id as usize - 1)
            {
                *h = p.owner;
                if p.owner == self.player {
                    events.push(SimEvent::AuthorityOver { province: p.id });
                }
            }
        }
        // Q5b: беспорядки (порог, угроза отложиться, конец честного слова)
        self.unrest_tick(t, now, &mut events);

        // Q18: бунтовщики и лоялисты — проверки риска по провинциям (шанс (риск + 1)/101,
        // exe `FUN_00678470`, высокая сложность — ещё 50/50 у провинций ИИ), исчезновение,
        // лоялисты окна завоевания, мысли армий на карте и входы Q13 (`super::rebels`)
        self.rebels_tick(t, now);

        // Q8: достроенная постройка-производитель меняет товары и преимущества сразу, а не тактом позже
        let built = events.iter().any(|e| {
            matches!(
                e,
                SimEvent::BuildingDone { .. } | SimEvent::ImportArrived { .. }
            )
        });
        self.events.extend(events);
        if built {
            self.refresh(t);
        }
        // Q11: сроки договоров, короли, рейтинг Силы, ходы ИИ
        self.diplomacy_tick(t);
        // Q19: срок выборов по рейтингу Силы, ожидание игрока
        self.elections_tick(t);
        // Q12: обращения, соборы, отлучение, папа, походы, патриархи, джихад
        self.religion_tick(t);
        // Q22: статистика, пробы средних, условия концовок
        self.endgame_tick(t);
        if self.events.len() > EVENTS_CAP {
            self.events.drain(..self.events.len() - EVENTS_CAP / 2);
            self.endgame.cursor = self.events.len();
        }
    }

    /// Забрать накопленные события.
    pub fn take_events(&mut self) -> Vec<SimEvent> {
        self.endgame.cursor = 0;
        std::mem::take(&mut self.events)
    }

    // -----------------------------------------------------------------------------------------
    // действия: казна
    // -----------------------------------------------------------------------------------------

    pub fn set_tax_rate(&mut self, t: &SimTables, k: usize, rate: TaxRate) {
        self.kingdoms[k].tax = rate;
        self.refresh(t);
    }

    /// Военный налог: разово 50 × население, −5 счастья (+1 в минуту), −1 Сила; не чаще раза в
    /// `WarTaxesRecoveryTime` (5 мин). Возвращает собранное.
    pub fn levy_war_tax(&mut self, t: &SimTables, k: usize) -> Result<i64, ActionError> {
        let now = self.clock.game_ms;
        let ready = self.kingdoms[k].war_tax_ready_ms;
        if now < ready {
            return Err(ActionError::Cooldown { ready_ms: ready });
        }
        let amount = self.war_tax_amount(t, k);
        let kd = &mut self.kingdoms[k];
        kd.treasury.gold += amount;
        kd.mood.war_tax.set(t.happiness.war_tax_val);
        kd.war_tax_ready_ms = now + t.econ.war_taxes_recovery_time;
        self.lose_power(t, k, KpLoss::WarTax);
        Ok(amount)
    }

    /// Поднять Силу на ступень за благочестие и золото.
    pub fn raise_power(&mut self, t: &SimTables, k: usize) -> Result<(i64, i64), ActionError> {
        if self.kingdoms[k].power >= KP_MAX {
            return Err(ActionError::MaxLevel);
        }
        let (piety, gold) = self.power_cost(t, k);
        let tr = &mut self.kingdoms[k].treasury;
        if tr.piety < piety {
            return Err(ActionError::NoPiety { need: piety });
        }
        if tr.gold < gold {
            return Err(ActionError::NoGold { need: gold });
        }
        tr.try_spend(gold, piety, 0);
        self.kingdoms[k].power += 1;
        self.refresh(t);
        Ok((piety, gold))
    }

    /// Потеря Силы (`KPD*`).
    pub fn lose_power(&mut self, t: &SimTables, k: usize, why: KpLoss) {
        let kd = &mut self.kingdoms[k];
        kd.power = (kd.power - why.amount(t)).clamp(KP_MIN, KP_MAX);
        self.refresh(t);
    }

    // -----------------------------------------------------------------------------------------
    // действия: город
    // -----------------------------------------------------------------------------------------

    fn owner_of(&self, id: ProvinceId) -> Result<usize, ActionError> {
        self.province(id)
            .ok_or(ActionError::NoProvince)?
            .owner
            .ok_or(ActionError::NotOwner)
    }

    /// Заложить постройку: золото сразу, молоты — потактово.
    pub fn start_building(
        &mut self,
        t: &SimTables,
        id: ProvinceId,
        b: BuildingId,
    ) -> Result<(), ActionError> {
        let k = self.owner_of(id)?;
        let cost = t.buildings[b].cost_gold;
        match self.build_availability(t, id, b) {
            Availability::Available => {}
            Availability::Blocked(l) if l.contains(&Lock::Busy) => return Err(ActionError::Busy),
            Availability::Blocked(_) => return Err(ActionError::NoGold { need: cost }),
            // стройка уже идёт (эта же) — тоже «занято»
            Availability::UnderConstruction => return Err(ActionError::Busy),
            other => return Err(ActionError::Unavailable(other)),
        }
        if !self.kingdoms[k].treasury.try_spend(cost, 0, 0) {
            return Err(ActionError::NoGold { need: cost });
        }
        self.province_mut(id)?.town.construction = Some(Construction {
            building: b,
            progress: 0,
        });
        self.refresh(t);
        Ok(())
    }

    /// Достроить за золото (Q23a: 30 × недостающие молоты). Возвращает цену.
    pub fn finish_instantly(&mut self, t: &SimTables, id: ProvinceId) -> Result<i64, ActionError> {
        let k = self.owner_of(id)?;
        let cost = self
            .province(id)
            .unwrap()
            .town
            .instant_cost(t)
            .ok_or(ActionError::NothingToDo)?;
        if !self.kingdoms[k].treasury.try_spend(cost, 0, 0) {
            return Err(ActionError::NoGold { need: cost });
        }
        let p = self.province_mut(id)?;
        let c = p.town.construction.take().unwrap();
        p.town.complete(t, c.building);
        self.events.push(SimEvent::BuildingDone {
            province: id,
            building: c.building,
        });
        self.refresh(t);
        Ok(cost)
    }

    /// Отменить стройку: Q23b — возвращается **всё золото**, вложенные молоты теряются. Возвращает
    /// сумму возврата.
    pub fn cancel_building(&mut self, t: &SimTables, id: ProvinceId) -> Result<i64, ActionError> {
        let k = self.owner_of(id)?;
        let p = self.province_mut(id)?;
        let c = p.town.construction.take().ok_or(ActionError::NothingToDo)?;
        let refund = t.buildings[c.building].cost_gold;
        self.kingdoms[k].treasury.gold += refund;
        self.refresh(t);
        Ok(refund)
    }

    /// Улучшить город (удобство ремейка: в 1.05 ручного подъёма нет, Q23d; без
    /// `SimConfig::manual_town_upgrade` — `NoManualUpgrade`): золото из казны, еда со склада города при
    /// заказе; новый уровень — через `SimConfig::town_upgrade_ticks` тактов (0 — сразу; флаг
    /// `TOWN_UPGRADE_TIME`). Возвращает уровень, который будет.
    pub fn upgrade_town(&mut self, t: &SimTables, id: ProvinceId) -> Result<u32, ActionError> {
        let k = self.owner_of(id)?;
        if !self.config.manual_town_upgrade {
            return Err(ActionError::NoManualUpgrade);
        }
        if self.province(id).unwrap().town.upgrade.is_some() {
            return Err(ActionError::Busy);
        }
        let next = self
            .province(id)
            .unwrap()
            .town
            .next_level(t)
            .ok_or(ActionError::MaxLevel)?
            .clone();
        if self.province(id).unwrap().town.food < next.cost_food {
            return Err(ActionError::NoFood {
                need: next.cost_food,
            });
        }
        if !self.kingdoms[k].treasury.try_spend(next.cost_gold, 0, 0) {
            return Err(ActionError::NoGold {
                need: next.cost_gold,
            });
        }
        let need = self.config.town_upgrade_ticks;
        let p = self.province_mut(id)?;
        p.town.food -= next.cost_food;
        if need == 0 {
            p.town.level = next.level;
            self.events.push(SimEvent::TownUpgraded {
                province: id,
                level: next.level,
            });
        } else {
            p.town.upgrade = Some(TownUpgrade {
                to: next.level,
                ticks: 0,
                need,
                paid_gold: next.cost_gold,
                paid_food: next.cost_food,
            });
        }
        self.refresh(t);
        Ok(next.level)
    }

    /// Отменить подъём уровня (Q5b): золото возвращается в казну, еда — на склад (не выше вместимости).
    /// Возвращает (золото, еда).
    pub fn cancel_town_upgrade(
        &mut self,
        t: &SimTables,
        id: ProvinceId,
    ) -> Result<(i64, i64), ActionError> {
        let k = self.owner_of(id)?;
        let p = self.province_mut(id)?;
        let u = p.town.upgrade.take().ok_or(ActionError::NothingToDo)?;
        let cap = p.output.food_storage.max(p.town.food);
        p.town.food = (p.town.food + u.paid_food).min(cap);
        self.kingdoms[k].treasury.gold += u.paid_gold;
        self.refresh(t);
        Ok((u.paid_gold, u.paid_food))
    }

    // Сноса готовой постройки в 1.05 нет (Q23b, вопрос 15): «Убрать» — только отмена стройки.

    // -----------------------------------------------------------------------------------------
    // действия: двор
    // -----------------------------------------------------------------------------------------

    /// Нанять рыцаря (`Hire*` = 1000).
    pub fn hire(
        &mut self,
        t: &SimTables,
        k: usize,
        profession: Profession,
        stars: u8,
    ) -> Result<KnightId, ActionError> {
        let cost = hire_cost(t, profession);
        let kd = &mut self.kingdoms[k];
        if kd.court.is_full() {
            return Err(ActionError::CourtFull);
        }
        if !kd.treasury.try_spend(cost, 0, 0) {
            return Err(ActionError::NoGold { need: cost });
        }
        let id = kd
            .court
            .add(Knight::new(profession, stars))
            .map_err(|e| match e {
                CourtError::Full => ActionError::CourtFull,
                CourtError::NoGold => ActionError::NoGold { need: cost },
            })?;
        kd.court.hires += 1;
        if profession == Profession::Marshal {
            kd.court.marshals_hired += 1;
        }
        self.refresh(t);
        Ok(id)
    }

    /// Уволить рыцаря: снимается с наместничества и торговых путей.
    pub fn dismiss(
        &mut self,
        t: &SimTables,
        k: usize,
        id: KnightId,
    ) -> Result<Knight, ActionError> {
        self.merchant_recalled(t, k, id);
        let knight = self.kingdoms[k]
            .court
            .remove(id)
            .ok_or(ActionError::NoKnight)?;
        for p in &mut self.provinces {
            if p.owner == Some(k) && p.governor == Some(id) {
                p.governor = None;
            }
        }
        self.refresh(t);
        Ok(knight)
    }

    /// Назначить наместника (рыцарь владельца при дворе, не маршал и не шпион; одна провинция на
    /// рыцаря). Кандидаты — [`SimWorld::governor_candidates`].
    pub fn appoint_governor(
        &mut self,
        t: &SimTables,
        id: ProvinceId,
        knight: Option<KnightId>,
    ) -> Result<(), ActionError> {
        let k = self.owner_of(id)?;
        if let Some(kn) = knight {
            let Some(who) = self.kingdoms[k].court.get(kn) else {
                return Err(ActionError::NoKnight);
            };
            if matches!(who.profession, Profession::Marshal | Profession::Spy) {
                return Err(ActionError::WrongProfession);
            }
            if !who.at_court() {
                return Err(ActionError::Busy);
            }
            for p in &mut self.provinces {
                if p.governor == Some(kn) && p.owner == Some(k) {
                    p.governor = None;
                }
            }
        }
        self.province_mut(id)?.governor = knight;
        self.refresh(t);
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // действия: дипломатия, торговля, заморские товары
    // -----------------------------------------------------------------------------------------

    pub fn sign_trade_agreement(
        &mut self,
        t: &SimTables,
        a: usize,
        b: usize,
    ) -> Result<(), ActionError> {
        if self.at_war(a, b) {
            return Err(ActionError::AtWar);
        }
        self.trade_agreements.insert(pair(a, b));
        self.refresh(t);
        Ok(())
    }

    /// Объявить войну: договор и пути между сторонами рвутся.
    pub fn declare_war(&mut self, t: &SimTables, a: usize, b: usize) {
        self.wars.insert(pair(a, b));
        self.trade_agreements.remove(&pair(a, b));
        self.diplomacy_on_war(t, a, b);
        self.religion_on_war(a, b);
        self.kingdoms[a].routes.retain(|r| r.partner != b);
        self.kingdoms[b].routes.retain(|r| r.partner != a);
        self.refresh(t);
    }

    pub fn make_peace(&mut self, t: &SimTables, a: usize, b: usize) {
        if self.wars.remove(&pair(a, b)) {
            self.diplomacy_on_peace(t, a, b);
            self.religion_on_peace(a, b);
        }
        self.refresh(t);
    }

    /// Открыть торговый путь: купец при дворе, договор с партнёром, один путь на купца.
    pub fn open_trade_route(
        &mut self,
        t: &SimTables,
        k: usize,
        partner: usize,
        merchant: KnightId,
        mode: TradeMode,
    ) -> Result<(), ActionError> {
        if !self.trade_agreements.contains(&pair(k, partner)) {
            return Err(ActionError::NoAgreement);
        }
        let kd = &self.kingdoms[k];
        let m = kd.court.get(merchant).ok_or(ActionError::NoKnight)?;
        if m.profession != Profession::Merchant {
            return Err(ActionError::WrongProfession);
        }
        if kd.routes.iter().any(|r| r.merchant == merchant) {
            return Err(ActionError::Busy);
        }
        self.kingdoms[k].routes.push(TradeRoute {
            partner,
            merchant,
            mode,
        });
        self.refresh(t);
        Ok(())
    }

    /// Заказать заморский товар через адмиралтейство провинции: 3000 золота, 30 с в пути, затем
    /// содержание за такт. Скидка таланта «Экономика» — и к цене, и к содержанию (флаг
    /// `IMPORT_DISCOUNT`). Одно адмиралтейство — один товар.
    pub fn order_exotic(
        &mut self,
        t: &SimTables,
        k: usize,
        good: GoodId,
        id: ProvinceId,
    ) -> Result<i64, ActionError> {
        if self.owner_of(id)? != k {
            return Err(ActionError::NotOwner);
        }
        let gdef = t.goods.get(good as usize).ok_or(ActionError::NotExotic)?;
        if !gdef.exotic {
            return Err(ActionError::NotExotic);
        }
        // Q8: и улучшение — береговая охрана (в Q5 `has_id` её не видел)
        if !self.has_admiralty(t, id) {
            return Err(ActionError::NeedAdmiralty);
        }
        let kd = &self.kingdoms[k];
        if kd.imports.iter().any(|i| i.province == id as u16) {
            return Err(ActionError::Busy);
        }
        if kd.imports.iter().any(|i| i.good == good) {
            return Err(ActionError::AlreadyHave);
        }
        let cost = gdef.cost_gold * (100 - t.king_economy.import_discount(kd.king_economy)) / 100;
        if !self.kingdoms[k].treasury.try_spend(cost, 0, 0) {
            return Err(ActionError::NoGold { need: cost });
        }
        self.kingdoms[k].imports.push(ExoticImport {
            good,
            province: id as u16,
            remaining_ms: gdef.import_ms,
            due_ms: self.clock.game_ms + gdef.import_ms,
        });
        self.refresh(t);
        Ok(cost)
    }

    pub fn cancel_exotic(
        &mut self,
        t: &SimTables,
        k: usize,
        good: GoodId,
    ) -> Result<(), ActionError> {
        let before = self.kingdoms[k].imports.len();
        self.kingdoms[k].imports.retain(|i| i.good != good);
        if before == self.kingdoms[k].imports.len() {
            return Err(ActionError::NothingToDo);
        }
        self.refresh(t);
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // события мира (их вызывают война, династия, M5)
    // -----------------------------------------------------------------------------------------

    /// Завоевание: ностальгия −10, лоялисты 30 мин, наместник снят.
    pub fn conquer(
        &mut self,
        t: &SimTables,
        id: ProvinceId,
        new_owner: usize,
    ) -> Result<(), ActionError> {
        let old = self.province(id).ok_or(ActionError::NoProvince)?.owner;
        if old == Some(new_owner) {
            return Err(ActionError::NothingToDo);
        }
        self.dipl_homes();
        if let Some(o) = old {
            self.kingdoms[o].provinces.retain(|&x| x != id);
        }
        self.kingdoms[new_owner].provinces.push(id);
        let h = t.happiness.nostalgy_val;
        let p = self.province_mut(id)?;
        p.owner = Some(new_owner);
        p.governor = None;
        // Q14: гарнизон прежнего владельца не переходит к новому
        if let Some(g) = self.armies.garrisons.get_mut(id as usize - 1) {
            g.squads.clear();
        }
        let p = self.province_mut(id)?;
        p.mood.nostalgia.set(h);
        p.mood.loyalists_ms = LOYALISTS_MS;
        p.mood.authority_ms = super::happiness::AUTHORITY_MS;
        // Q18: за кого лоялисты (прежний владелец) и первая проверка — сразу
        p.mood.loyal_patron = old;
        if let Some(o) = old {
            self.diplomacy_on_capture(t, id, new_owner, o);
        }
        self.religion_on_capture(t, id, new_owner, old);
        // Q38 (`x:65c3c0`): вернул своё — власть брать не надо
        if self.home_of(id) == Some(new_owner) {
            let mood = &mut self.provinces[id as usize - 1].mood;
            (mood.loyalists_ms, mood.authority_ms) = (0, 0);
        }
        // Q18: лоялисты исчезают, когда провинция сменила владельца
        self.rebels_dismiss_loyalists(id, old);
        self.rebels.ensure_loyal(self.provinces.len());
        self.rebels.loyal_next_ms[id as usize - 1] = 0;
        self.refresh(t);
        Ok(())
    }

    pub fn plunder(&mut self, t: &SimTables, id: ProvinceId) -> Result<(), ActionError> {
        let v = t.happiness.plunder_val;
        self.province_mut(id)?.mood.plunder.add(v);
        self.refresh(t);
        Ok(())
    }

    pub fn battle(&mut self, t: &SimTables, id: ProvinceId, won: bool) -> Result<(), ActionError> {
        let v = if won {
            t.happiness.battle_win
        } else {
            t.happiness.battle_lost
        };
        self.province_mut(id)?.mood.battles.add(v);
        self.refresh(t);
        Ok(())
    }

    pub fn dynasty_event(&mut self, t: &SimTables, k: usize, e: DynastyEvent) {
        self.kingdoms[k].mood.dynasty_event(&t.happiness, e);
        self.refresh(t);
    }

    /// Бунтовщики разгромлены (индекс в `rebels.armies`): тело на карте уходит вместе с записью.
    pub fn kill_rebels(&mut self, t: &SimTables, index: usize) -> Option<RebelArmy> {
        (index < self.rebels.armies.len()).then(|| {
            let a = self.rebels.kill(&t.rebels, index, self.clock.game_ms);
            if let Some(id) = a.army {
                self.armies.armies.remove(&id);
            }
            a
        })
    }
}

// ---------------------------------------------------------------------------------------------
// стартовые города
// ---------------------------------------------------------------------------------------------

/// Шаблон города: по имени провинции (`town templates.ini`: `rome`, `paris`, `anglia`…), иначе
/// взвешенный выбор (`misery` 200, `small good` 400, `medium` 100; `small poor` с опечаткой
/// `iweight` — вес 0). Именной шаблон со списком `template` выбирает базовый по эпохе.
fn pick_template<'t>(
    t: &'t SimTables,
    p: &ProvinceInfo,
    period: Period,
    rng: &mut SimRng,
) -> (
    Option<&'t super::tables::TownTemplate>,
    &'t super::tables::TownTemplate,
) {
    let named = t.town_template(&p.key.to_lowercase()).or_else(|| {
        p.town
            .as_deref()
            .and_then(|n| t.town_template(&n.to_lowercase()))
    });
    if let Some(n) = named {
        if n.template.is_empty() {
            return (Some(n), n);
        }
        let name = &n.template[period.index().min(n.template.len() - 1)];
        if let Some(base) = t.town_template(name) {
            return (Some(n), base);
        }
    }
    let pool: Vec<&super::tables::TownTemplate> =
        t.town_templates.iter().filter(|x| x.weight > 0).collect();
    let weights: Vec<u64> = pool.iter().map(|x| x.weight).collect();
    (named, pool[rng.weighted(&weights)])
}

/// Поставить постройку со всеми требованиями (для шаблонов; флаг `TEMPLATE_ADD`). Город поднимается
/// до наименьшего уровня, на котором постройка доступна (замок c → town 3c − 2; Q23d: «уровень
/// поднимается до требований поставленных построек», флаг `START_TOWN_LEVEL`).
fn place_with_reqs(t: &SimTables, town: &mut Town, b: BuildingId, ctx: &BuildCtx, depth: u32) {
    if depth > 8 || town.has_or_upgrade(t, b) {
        return;
    }
    let def = &t.buildings[b];
    if town.castle_level() < def.castle_level {
        town.level = (3 * def.castle_level)
            .saturating_sub(2)
            .min(super::town::MAX_TOWN_LEVEL);
    }
    if let Some(prev) = def.upgrade_of {
        place_with_reqs(t, town, prev, ctx, depth + 1);
    }
    for &r in &def.requires {
        place_with_reqs(t, town, r, ctx, depth + 1);
    }
    if town.availability(t, b, ctx) == Availability::Available {
        town.complete(t, b);
    }
}

/// Стартовый город (Q23d): уровень и постройки — из шаблона `town templates.ini`, не из `devlevels.ini`
/// (его код не читает) и не из `realms.ini castle_level`. Кандидат `START_TOWN_LEVEL`, пока Q23e ищет
/// правило: город начинает с town1, поднимается до требований поставленных построек
/// ([`place_with_reqs`]), а при n постройках — не ниже 1 + случайное ⌊n/3⌋…⌊n/2⌋. Так выходит таблица
/// Q23d: `misery` (0 построек) → town1, `small good` (4) → town2–3, `medium` (5, плац требует замок 2)
/// → town4, Рим и Фракия → town10. Население — бросок `pop_level` по готовому уровню (exe 0x663f84).
fn start_town(
    t: &SimTables,
    p: &ProvinceInfo,
    period: Period,
    faith: Faith,
    features: FeatureSet,
    seed: u64,
) -> Town {
    let mut town = Town::new(1);

    let mut rng = SimRng::stream(seed, Stream::TownTemplate, p.id as u64);
    let (named, base) = pick_template(t, p, period, &mut rng);
    let no_wonders = |_: BuildingId| 0u32;
    let ctx = BuildCtx {
        features,
        faith,
        wonders_in_europe: &no_wonders,
    };
    let mut add: Vec<BuildingId> = base.add.clone();
    if let Some(n) = named
        && !std::ptr::eq(n, base)
    {
        for &b in &n.add {
            if !add.contains(&b) {
                add.push(b);
            }
        }
    }
    for b in add {
        place_with_reqs(t, &mut town, b, &ctx, 0);
    }
    let structures = named
        .filter(|n| !n.structures.is_empty())
        .map_or(&base.structures, |n| &n.structures);
    let n = structures
        .get(period.index().min(structures.len().saturating_sub(1)))
        .copied()
        .unwrap_or(0);
    for _ in 0..n {
        let cands: Vec<BuildingId> = (0..t.buildings.len())
            .filter(|&b| wonder_cap(t, b).is_none())
            .filter(|&b| town.availability(t, b, &ctx) == Availability::Available)
            .collect();
        if cands.is_empty() {
            break;
        }
        let b = cands[rng.below(cands.len() as u64) as usize];
        town.complete(t, b);
    }

    let mut rng = SimRng::stream(seed, Stream::TownLevel, p.id as u64);
    let built = town.built.len() as u64;
    let grown = 1 + rng.range(built / 3, built / 2) as u32;
    town.level = town.level.max(grown).min(super::town::MAX_TOWN_LEVEL);
    let (pop_min, pop_max) = start_pop_range(t, town.level);
    let pop = rng.range(pop_min as u64, pop_max.max(pop_min) as u64) as i64;
    town.food = town.base_food_storage(t);
    town.pop_milli = pop * POP_SCALE;
    town
}
