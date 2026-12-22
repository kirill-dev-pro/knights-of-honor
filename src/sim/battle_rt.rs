//! Realtime-бой Q28: порт боевого движка оригинала (`docs/BATTLE-RT-SPEC.md`), headless и целочисленный.
//!
//! Два уровня, как в оригинале: **отряд** ([`RtSquad`], `CSquad` + скрипты `sq_*.s`) выбирает врага, идёт
//! центром, тратит выносливость и решает по морали; **боец** ([`Man`], `CUnit` + `u_march.s`) держит место в
//! строю и сам бьёт ближайшего врага. Тик — 100 мс ([`TICK_MS`]). Здесь только движок: он не знает о
//! `SimWorld`; мост (создание, поправки, исход, приказы игрока) — [`super::battle_rt_world`].
//!
//! Координаты — тысячные пикселя карты боя ([`PX`] = 1000), направления — векторы длины [`DIR`] = 1024.
//! Случайность — свой поток на тик (`Stream::BattleRt`), поэтому состояние RNG в сохранение не входит.
//!
//! Что вошло, что отличается от оригинала и почему — `docs/BATTLE-RT.md`.

use std::sync::{Arc, OnceLock};

use serde_json::Value;

use super::army::{ArmyId, Side, UnitId};
use super::battle::{BattleTables, MoraleKind, charge_pct, level_chance};
use super::battle_nav::{Nav, Pass};
use super::rng::{SimRng, Stream};

/// Период тика (`x:6032f0`, у `CBattle` 100 мс).
pub const TICK_MS: u64 = 100;
/// Пиксель карты боя.
pub const PX: i64 = 1000;
/// Длина вектора направления.
pub const DIR: i64 = 1024;
/// Запас выносливости (`STMNA` пуст → 1000).
pub const STAMINA: i32 = 1000;
/// Залп (`firerate`).
pub const FIRE_MS: u64 = 3000;
/// Сколько отряд пополняет стрелы в палатке (`sq_reload`), мс.
pub const RELOAD_MS: u64 = 6000;
/// Колчан, выстрелов на бойца.
pub const QUIVER: i64 = 20;
/// Радиус столкновения бойцов; своих с конницей и машинами — [`BODY_BIG`].
const BODY: i64 = 24 * PX;
const BODY_BIG: i64 = 36 * PX;
/// Бойцы одного отряда ближе этого не сходятся (в оригинале — та же проверка 24 px; строй 16 px её ломает).
const BODY_OWN: i64 = 13 * PX;
/// Дистанция удара бойца; стрелка врукопашную.
const REACH: i64 = 64 * PX;
const REACH_RANGED: i64 = 32 * PX;
const CELL: i64 = 64 * PX;
/// Ближе к врагу отряд без задачи не подходит: в VM маршал ИИ идёт позади строя примерно так.
const SUPPORT: i64 = 1500 * PX;
/// Перескок центра при новой прокладке пути к врагу (VM: 50–190 px, чаще 100, в среднем раз в 5 с): поход к
/// врагу идёт в полтора раза быстрее шага.
const LEAP: i64 = 100 * PX;
const LEAP_MS: u64 = 5000;
/// Область попадания стрелы: квадрат ±32 px вокруг точки падения (`x:557700`).
const SHOT_HALF: i64 = 32 * PX;
/// Скорость в воде, px/с.
const WATER_SPEED: i64 = 50;
/// Скорость на приставной лестнице, px/с (VM: отряд переваливает через стену секунд за десять).
const LADDER_SPEED: i64 = 20;
/// Стрелки сходят со стены, когда враг в городе ближе этого.
const POST_LEAVE: i64 = 500 * PX;
/// Шаг строя: пределы Widen / Narrow и сам шаг кнопки.
pub const SPACING: (i32, i32) = (16, 48);
pub const SPACING_STEP: i32 = 8;

// ---------------------------------------------------------------------------------------------
// геометрия
// ---------------------------------------------------------------------------------------------

/// Точка или вектор, тысячные пикселя.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct P {
    pub x: i64,
    pub y: i64,
}

impl P {
    pub const fn new(x: i64, y: i64) -> Self {
        Self { x, y }
    }

    /// Из целых пикселей.
    pub const fn px(x: i64, y: i64) -> Self {
        Self {
            x: x * PX,
            y: y * PX,
        }
    }

    pub fn norm(self) -> i64 {
        (self.x * self.x + self.y * self.y).isqrt()
    }

    pub fn dist(self, o: P) -> i64 {
        (self - o).norm()
    }

    /// Единичный вектор × [`DIR`]; нулевой — `None`.
    pub fn unit(self) -> Option<P> {
        let l = self.norm();
        (l > 0).then(|| P::new(self.x * DIR / l, self.y * DIR / l))
    }

    pub fn dot(self, o: P) -> i64 {
        self.x * o.x + self.y * o.y
    }

    /// Вектор длины `l` вдоль направления `self` (длины [`DIR`]).
    pub fn along(self, l: i64) -> P {
        P::new(self.x * l / DIR, self.y * l / DIR)
    }

    /// Поворот на 90° (вправо от направления, экранные оси: y вниз).
    pub fn right(self) -> P {
        P::new(-self.y, self.x)
    }

    /// Поворот на 45°·`k`.
    pub fn turned(self, k: i32) -> P {
        // cos 45° = 724 / 1024
        let mut v = self;
        for _ in 0..k.rem_euclid(8) {
            v = P::new((v.x - v.y) * 724 / DIR, (v.x + v.y) * 724 / DIR);
        }
        v.unit().unwrap_or(self)
    }
}

impl std::ops::Add for P {
    type Output = P;
    fn add(self, o: P) -> P {
        P::new(self.x + o.x, self.y + o.y)
    }
}

impl std::ops::Sub for P {
    type Output = P;
    fn sub(self, o: P) -> P {
        P::new(self.x - o.x, self.y - o.y)
    }
}

/// Сторона листа спрайтов (как `view::strat::dir8`): 0 — юг, дальше по часовой на экране: 1 — юго-запад,
/// 2 — запад … 7 — юго-восток.
pub fn dir8(v: P) -> u8 {
    let (ax, ay) = (v.x.abs(), v.y.abs());
    if ax == 0 && ay == 0 {
        return 0;
    }
    // tan 22,5° = 0,4142
    let diag = ax * 1000 > ay * 414 && ay * 1000 > ax * 414;
    match (diag, v.x > 0, v.y > 0) {
        (true, false, true) => 1,
        (true, false, false) => 3,
        (true, true, false) => 5,
        (true, true, true) => 7,
        (false, right, down) => {
            if ay >= ax {
                if down { 0 } else { 4 }
            } else if right {
                6
            } else {
                2
            }
        }
    }
}

/// Направление (вектор [`DIR`]) стороны листа.
pub fn dir_of8(d: u8) -> P {
    P::new(0, DIR).turned(d as i32)
}

// ---------------------------------------------------------------------------------------------
// данные юнитов
// ---------------------------------------------------------------------------------------------

/// Анимация: длина цикла и момент кадра действия, мс.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Anim {
    pub ms: u64,
    pub hit: u64,
}

/// Числа юнита для realtime-боя (`data/battle_units.json`, `web/prepare_battle_units.py`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtUnit {
    /// Лист спрайтов `units/<sheet>.png`.
    pub sheet: String,
    pub walk: i64,
    pub run: i64,
    pub charge: i64,
    pub mounted: bool,
    pub siege: bool,
    pub spacing: i32,
    pub form: u8,
    pub form_rnd: i64,
    pub battle_pos: u8,
    /// Запас HP машины (0 — обычный боец: удар убивает).
    pub hp: i32,
    pub ranged: bool,
    pub min_range: i64,
    pub max_range: i64,
    pub dispersion: i64,
    pub projectile: Projectile,
    pub shot_speed: i64,
    pub shot_radius: i64,
    pub shots: (u64, u64),
    pub fights: Vec<Anim>,
    pub shoot: Anim,
}

/// Снаряд (имя анимации листа `units/arrows`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Projectile {
    #[default]
    Arrow,
    Bolt,
    Stone,
}

impl Default for RtUnit {
    fn default() -> Self {
        Self {
            sheet: "swordsman".into(),
            walk: 30,
            run: 60,
            charge: 80,
            mounted: false,
            siege: false,
            spacing: 28,
            form: 1,
            form_rnd: 4,
            battle_pos: 0,
            hp: 0,
            ranged: false,
            min_range: 0,
            max_range: 0,
            dispersion: 0,
            projectile: Projectile::Arrow,
            shot_speed: 350,
            shot_radius: 16,
            shots: (1, 1),
            fights: vec![Anim { ms: 1000, hit: 500 }],
            shoot: Anim { ms: 1000, hit: 800 },
        }
    }
}

impl RtUnit {
    fn from_value(v: &Value) -> Self {
        let d = Self::default();
        let i = |k: &str| v[k].as_i64().unwrap_or(0);
        let anim = |k: &str| {
            let a = &v["anims"][k];
            Some(Anim {
                ms: a["ms"].as_u64()?.max(1),
                hit: a["hit"].as_u64()?,
            })
        };
        let fights: Vec<Anim> = ["fight", "fight1"].iter().filter_map(|k| anim(k)).collect();
        Self {
            sheet: v["sheet"].as_str().unwrap_or(&d.sheet).to_owned(),
            walk: i("walk").max(1),
            run: i("run").max(1),
            charge: i("charge").max(1),
            mounted: i("mounted") == 1,
            siege: i("siege") == 1,
            spacing: i("spacing").max(SPACING.0 as i64) as i32,
            form: i("form").clamp(1, 6) as u8,
            form_rnd: i("form_rnd"),
            battle_pos: i("battle_pos") as u8,
            hp: if i("hashealth") == 1 {
                (i("hp") as i32).max(1000)
            } else {
                0
            },
            ranged: i("ranged") == 1,
            min_range: i("min_range"),
            max_range: i("max_range"),
            dispersion: i("dispersion"),
            projectile: match v["projectile"].as_str() {
                Some("arrow_ballista") => Projectile::Bolt,
                Some("arrow_treb" | "treb_projectile") => Projectile::Stone,
                _ => Projectile::Arrow,
            },
            shot_speed: i("shot_speed").max(100),
            shot_radius: i("shot_radius").max(16),
            shots: (
                v["shots"][0].as_u64().unwrap_or(1).max(1),
                v["shots"][1].as_u64().unwrap_or(1).max(1),
            ),
            fights: if fights.is_empty() { d.fights } else { fights },
            shoot: anim("shoot").or(anim("fight")).unwrap_or(d.shoot),
        }
    }
}

fn rt_json() -> &'static Value {
    static V: OnceLock<Value> = OnceLock::new();
    V.get_or_init(|| {
        serde_json::from_str(include_str!("../../web/assets/data/battle_units.json"))
            .expect("battle_units.json")
    })
}

/// Числа юнита по id (`units.json`); юнита нет в данных — мечник.
pub fn rt_unit(id: &str) -> RtUnit {
    let v = &rt_json()[id];
    if v.is_null() {
        RtUnit::default()
    } else {
        RtUnit::from_value(v)
    }
}

// ---------------------------------------------------------------------------------------------
// строй
// ---------------------------------------------------------------------------------------------

/// Классы строя оригинала (`x:69b930`): 1 — квадрат, 2 — линия, 3 — клин, 5 / 6 — вольный.
pub const FORM_SQUARE: u8 = 1;
pub const FORM_LINE: u8 = 2;
pub const FORM_WEDGE: u8 = 3;
pub const FORM_FREE: u8 = 5;

/// Ряды строя: сколько бойцов в каждом (первый — передний).
pub fn form_rows(form: u8, n: usize) -> Vec<usize> {
    let mut left = n;
    let mut rows = Vec::new();
    let cols = match form {
        FORM_LINE => n.isqrt() * 2,
        _ => n.isqrt(),
    }
    .max(1);
    while left > 0 {
        let c = if form == FORM_WEDGE {
            rows.len() + 1
        } else {
            cols
        };
        rows.push(c.min(left));
        left -= c.min(left);
    }
    rows
}

/// Места строя: (поперёк вправо, вперёд) в тысячных px, передний ряд первым (`x:5bf2c0`): в глубину
/// −(ряд − перёд) × шаг; поперёк ±((кол − 1) / 2 + 1) × шаг, нечётные влево, + шаг / 2 при чётной ширине.
pub fn form_slots(form: u8, n: usize, spacing: i32, rnd: i64, salt: u32) -> Vec<(i32, i32)> {
    let rows = form_rows(form, n);
    let front = if form == FORM_WEDGE {
        (rows.len() / 2).min(4) as i64
    } else {
        0
    };
    let step = spacing as i64 * PX;
    let rnd = if form >= FORM_FREE { rnd.max(12) } else { rnd } * PX;
    let mut out = Vec::with_capacity(n);
    for (r, &c) in rows.iter().enumerate() {
        for k in 0..c as i64 {
            let side = if k == 0 {
                0
            } else {
                ((k - 1) / 2 + 1) * if k % 2 == 1 { -1 } else { 1 }
            };
            let mut x = side * step;
            if c % 2 == 0 {
                x += step / 2;
            }
            let y = -(r as i64 - front) * step;
            let h = hash2(out.len() as u32, salt);
            let j = |v: u32| (v as i64 % (2 * rnd + 1)) - rnd;
            out.push(((x + j(h & 0xffff)) as i32, (y + j(h >> 16)) as i32));
        }
    }
    out
}

fn hash2(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 13)
}

// ---------------------------------------------------------------------------------------------
// состояние
// ---------------------------------------------------------------------------------------------

/// Приказ отряда.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Order {
    /// `sq_idle`: стоит на месте, сам берёт близкого врага.
    #[default]
    None,
    /// `sq_move`: к точке, там развернуться в `face`.
    Move { to: P, face: P },
    /// `sq_fight` по приказу: сближаться и бить отряд.
    Attack { squad: u16 },
    /// `sq_reload`: к своей палатке, там [`RELOAD_MS`] — и назад с полным колчаном. `back` — место на подходе
    /// к палатке (300 px), `until` — когда колчан полон (0 — ещё идут).
    Reload { back: P, until: u64 },
}

/// Статус отряда (поле 0xe8 оригинала; исчезнувшие — отдельно).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Status {
    #[default]
    Idle,
    Moving,
    Engaging,
    Fighting,
    /// Отход по морали: временный, на [`super::battle::BattleTables::nearby_range`] px.
    Retreating,
    /// Бегство с поля вместе с армией.
    Fleeing,
    Surrendered,
    /// Ушёл с поля.
    Gone,
    Dead,
}

impl Status {
    /// На поле и подчиняется (не бежит, не сдался, жив).
    pub fn active(self) -> bool {
        matches!(
            self,
            Status::Idle
                | Status::Moving
                | Status::Engaging
                | Status::Fighting
                | Status::Retreating
        )
    }

    pub fn on_field(self) -> bool {
        self.active() || self == Status::Fleeing
    }
}

/// Ход отряда (поле 0x150).
pub const GAIT_WALK: u8 = 0;
pub const GAIT_RUN: u8 = 1;
pub const GAIT_CHARGE: u8 = 2;
pub const GAIT_RETREAT: u8 = 3;

/// Поправки отряда от моста (навыки маршала, вера, вожди…), обновляются раз в секунду.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SquadCtx {
    /// Постоянная часть морали вместе с базой 10 и событиями всей стороны.
    pub morale: i64,
    pub attack_pct: i64,
    /// Множитель стороны по типу боя (`x:574030`): + % к шансу, нападение на лагерь +50.
    #[serde(default)]
    pub kind_pct: i64,
    pub ranged_pct: i64,
    /// Навык «запас стрел»: + % к колчану.
    pub arrows_pct: i64,
}

/// Отряд на поле. Номер = номер бойца `Fight::fighters`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RtSquad {
    pub side: Side,
    pub unit: UnitId,
    pub level: u8,
    pub army: Option<ArmyId>,
    /// Ведёт игрок (иначе — ИИ).
    pub player: bool,
    /// Гвардия маршала: последний боец — сам маршал.
    pub guard: bool,
    pub king: bool,
    pub prince: bool,
    /// Башня: не ходит, её не бьют.
    pub tower: bool,
    /// Машина: не считается силой стороны.
    pub engine: bool,
    /// Первый боец в `RtBattle::men` и сколько их было.
    pub first: u32,
    pub n0: u32,
    pub alive: u32,
    pub pos: P,
    /// Куда смотрит строй.
    pub face: P,
    pub form: u8,
    pub spacing: i32,
    /// Места живых: (вправо, вперёд).
    pub slots: Vec<(i32, i32)>,
    pub order: Order,
    pub status: Status,
    pub gait: u8,
    pub enemy: Option<u16>,
    /// Точка отхода / бегства.
    pub away: P,
    /// Куда вернуться после самовольной схватки.
    pub home: P,
    pub home_face: P,
    /// Обход: сперва сюда.
    pub detour: Option<P>,
    /// Своя палатка в лагере (место входа).
    #[serde(default)]
    pub tent: Option<P>,
    /// Отряд в палатке или на пути к ней (поле 0x13c): не стреляет, врага не ищет, бьют его вдвое.
    #[serde(default)]
    pub camped: bool,
    /// Пост на стене: место каждого бойца; пусто — отряд на земле.
    #[serde(default)]
    pub post: Vec<P>,
    /// Путь в обход домов и стен (точки поворота), куда он ведёт и когда проложен.
    #[serde(default)]
    pub path: Vec<P>,
    #[serde(default)]
    pub path_to: P,
    #[serde(default)]
    pub path_ms: u64,
    pub stamina: i32,
    /// Запас натиска после контакта (0 — контакта не было).
    pub charge: i32,
    pub charge_ms: u64,
    pub arrows: i32,
    pub arrows_max: i32,
    pub next_volley: u64,
    pub next_think: u64,
    pub moved_ms: u64,
    /// Последний раз кто-то из бойцов бился, мс.
    pub contact_ms: u64,
    pub run_ms: u64,
    pub morale: i64,
    pub ctx: SquadCtx,
    /// Времена потерь (фактор `loses` — за 30 с).
    pub losses: Vec<u64>,
    /// События `range`: (вид, значение, до какого времени).
    pub mods: Vec<(MoraleKind, i64, u64)>,
    pub stand: bool,
    pub hold: bool,
    pub regroup: bool,
    pub surrender_ms: u64,
    /// Когда быстрый отряд ИИ встал ждать пехоту (0 — ещё не ждал).
    pub held_ms: u64,
    /// Когда путь к врагу прокладывается заново.
    pub leap_ms: u64,
    pub kills: u32,
    pub kill_xp: u32,
    /// Кто убил последнего бойца.
    pub last_by: Option<u16>,
}

impl RtSquad {
    /// В палатке, колчаны наполняют.
    pub fn reloading(&self) -> bool {
        matches!(self.order, Order::Reload { until, .. } if until > 0)
    }

    pub fn right(&self) -> P {
        self.face.right()
    }

    /// Место строя `k` в координатах поля.
    pub fn slot_pos(&self, k: usize) -> P {
        let Some(&(r, f)) = self.slots.get(k) else {
            return self.pos;
        };
        self.pos + self.right().along(r as i64) + self.face.along(f as i64)
    }

    /// Полуширина занятого места — «радиус» отряда.
    pub fn radius(&self) -> i64 {
        (self.alive as i64).isqrt().max(1) * self.spacing as i64 * PX / 2
    }

    pub fn targetable(&self) -> bool {
        self.status.on_field() && !self.tower && self.alive > 0
    }
}

/// Что делает боец (имена анимаций листа).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Act {
    #[default]
    Stand,
    Walk,
    Run,
    Charge,
    /// Столкнулся: ждёт до `until`.
    Hold,
    Fight,
    Shoot,
    Die,
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Man {
    pub squad: u16,
    pub slot: u16,
    pub pos: P,
    /// Скорость последнего тика (упреждение стрелков, вид).
    pub vel: P,
    pub face: u8,
    pub act: Act,
    /// Начало действия и его конец, мс боя.
    pub t0: u64,
    pub until: u64,
    /// Момент удара / выстрела (0 — уже был).
    pub hit: u64,
    pub target: u32,
    /// Какая из анимаций `fight*`.
    pub var: u8,
    pub hp: i32,
    pub marshal: bool,
    /// Обход угла: куда идёт и когда выбрал.
    #[serde(default)]
    pub way: P,
    #[serde(default)]
    pub way_ms: u64,
}

impl Man {
    pub fn alive(&self) -> bool {
        !matches!(self.act, Act::Die | Act::Gone)
    }

    fn busy(&self, now: u64) -> bool {
        matches!(self.act, Act::Fight | Act::Shoot | Act::Hold) && now < self.until
    }

    fn set(&mut self, act: Act, now: u64) {
        if self.act != act {
            self.act = act;
            self.t0 = now;
        }
    }
}

/// Снаряд в полёте.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Shot {
    pub from: P,
    pub to: P,
    pub t0: u64,
    pub land: u64,
    pub by: u16,
    pub kind: Projectile,
    /// Камень по стене: людей не бьёт.
    pub wall: bool,
}

/// Проход в стене.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OpeningKind {
    Gate,
    Breach,
    /// Лестница: только пешие, медленно.
    Ladder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Opening {
    pub pos: P,
    /// Наружу от города, вектор [`DIR`].
    pub out: P,
    pub half: i64,
    pub kind: OpeningKind,
}

/// Стена города: само кольцо — у карты ([`super::battle_nav::castle`]), здесь — что с ним стало.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Wall {
    /// Ворота, на которые идёт штурм, и сторона наружу.
    pub gate: P,
    pub gate_out: P,
    pub openings: Vec<Opening>,
    /// Куда бьют машины, пока стена цела.
    pub bombard: Option<P>,
}

/// Сетка проходимости: выводится из карты и стены, в сохранение и сравнение не входит.
#[derive(Debug, Clone, Default)]
pub struct NavCache {
    nav: Option<Arc<Nav>>,
    /// Для каких проходов построена (`None` — ещё не строилась).
    built: Option<Option<Vec<Opening>>>,
}

impl PartialEq for NavCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for NavCache {}

/// Заметка для вида (звук, сообщение).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RtNote {
    Clash,
    ChargeFailed,
    Exhausted,
    Retreat,
    FallBack,
    Surrender,
    Flee,
    Destroyed,
    NoArrows,
    Volley,
    /// Колчаны полны, отряд идёт от палатки назад.
    Reloaded,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RtBattle {
    pub tick: u64,
    /// Сторона поля, тысячные px.
    pub size: P,
    /// Карта боя (`BattleMap::slug`); пусто — голое поле тестов.
    #[serde(default)]
    pub map: String,
    /// Поле — ромб, вписанный в квадрат `size` (так лежат карты боёв оригинала, `docs/BATTLE-RT.md`).
    #[serde(default)]
    pub diamond: bool,
    pub squads: Vec<RtSquad>,
    pub men: Vec<Man>,
    pub shots: Vec<Shot>,
    pub wall: Option<Wall>,
    /// Река: полоса по y (тысячные px), скорость 50 px/с.
    pub river: Option<(i64, i64)>,
    /// Откуда смотрит атакующий (от него к защитнику).
    pub axis: P,
    /// ИИ этой стороны держит место, пока враг не подойдёт (штурм, лагерь, переправа).
    pub defends: Option<Side>,
    /// Заметки вида, новые в конце (хвост).
    pub notes: Vec<(u64, u16, RtNote)>,
    /// Исход решён: (победитель, когда закрыть).
    pub ended: Option<(Side, u64)>,
    #[serde(skip)]
    pub nav: NavCache,
}

/// Обстановка тика от моста.
pub struct RtEnv<'a> {
    pub bt: &'a BattleTables,
    pub seed: u64,
    pub battle: u32,
    pub forest: bool,
    /// Защитник выше атакующего на столько (−150…150).
    pub height: i64,
}

const NOTES_CAP: usize = 64;

// ---------------------------------------------------------------------------------------------
// сетка соседей
// ---------------------------------------------------------------------------------------------

struct Grid {
    w: i64,
    h: i64,
    head: Vec<u32>,
    next: Vec<u32>,
}

const NONE: u32 = u32::MAX;

impl Grid {
    fn build(size: P, men: &[Man]) -> Self {
        let (w, h) = (size.x / CELL + 1, size.y / CELL + 1);
        let mut g = Self {
            w,
            h,
            head: vec![NONE; (w * h) as usize],
            next: vec![NONE; men.len()],
        };
        for (i, m) in men.iter().enumerate().rev() {
            if m.alive() {
                let c = g.cell(m.pos);
                g.next[i] = g.head[c];
                g.head[c] = i as u32;
            }
        }
        g
    }

    fn cell(&self, p: P) -> usize {
        let x = (p.x / CELL).clamp(0, self.w - 1);
        let y = (p.y / CELL).clamp(0, self.h - 1);
        (y * self.w + x) as usize
    }

    /// Бойцы в клетках вокруг `p` (радиус поиска ≤ [`CELL`]).
    fn near(&self, p: P, mut f: impl FnMut(u32)) {
        let (cx, cy) = (p.x / CELL, p.y / CELL);
        for y in (cy - 1).max(0)..=(cy + 1).min(self.h - 1) {
            for x in (cx - 1).max(0)..=(cx + 1).min(self.w - 1) {
                let mut i = self.head[(y * self.w + x) as usize];
                while i != NONE {
                    f(i);
                    i = self.next[i as usize];
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// движок
// ---------------------------------------------------------------------------------------------

/// Новый отряд для [`RtBattle::add_squad`].
#[derive(Debug, Clone)]
pub struct NewSquad {
    pub side: Side,
    pub unit: UnitId,
    pub level: u8,
    pub men: u32,
    pub army: Option<ArmyId>,
    pub player: bool,
    pub guard: bool,
    pub king: bool,
    pub prince: bool,
    pub tower: bool,
    pub engine: bool,
    pub pos: P,
    pub face: P,
    pub ctx: SquadCtx,
}

impl RtBattle {
    pub fn new(size_px: i64) -> Self {
        Self {
            tick: 0,
            size: P::px(size_px, size_px),
            map: String::new(),
            diamond: false,
            squads: Vec::new(),
            men: Vec::new(),
            shots: Vec::new(),
            wall: None,
            river: None,
            axis: P::new(DIR, 0),
            defends: None,
            notes: Vec::new(),
            ended: None,
            nav: NavCache::default(),
        }
    }

    /// Сетка под нынешние карту и стену (заново — лишь когда открылся проход).
    pub fn nav_sync(&mut self) {
        let want = self.wall.as_ref().map(|w| w.openings.clone());
        if self.nav.built.as_ref() != Some(&want) {
            self.nav.nav = Nav::build(&self.map, self.wall.as_ref()).map(Arc::new);
            self.nav.built = Some(want);
        }
    }

    /// Проходимость; на голом поле тестов — `None`.
    pub fn ground(&self) -> Option<&Nav> {
        self.nav.nav.as_deref()
    }

    /// Как ходит отряд `i`.
    fn pass_of(&self, bt: &BattleTables, i: usize) -> Pass {
        let s = &self.squads[i];
        let u = bt.rt(s.unit);
        if s.side == Side::Defender && self.wall.is_some() {
            Pass::Town
        } else if u.mounted || u.siege {
            Pass::Heavy
        } else {
            Pass::Foot
        }
    }

    pub fn now(&self) -> u64 {
        self.tick * TICK_MS
    }

    pub fn note(&mut self, i: usize, n: RtNote) {
        let now = self.now();
        self.notes.push((now, i as u16, n));
        if self.notes.len() > NOTES_CAP {
            self.notes.remove(0);
        }
    }

    pub fn add_squad(&mut self, bt: &BattleTables, n: NewSquad) -> usize {
        let u = bt.rt(n.unit);
        let i = self.squads.len();
        let now = self.now();
        let arrows = if u.ranged {
            (n.men as i64 * QUIVER * (100 + n.ctx.arrows_pct) / 100) as i32
        } else {
            0
        };
        let first = self.men.len() as u32;
        let mut s = RtSquad {
            side: n.side,
            unit: n.unit,
            level: n.level,
            army: n.army,
            player: n.player,
            guard: n.guard,
            king: n.king,
            prince: n.prince,
            tower: n.tower,
            engine: n.engine,
            first,
            n0: n.men,
            alive: n.men,
            pos: n.pos,
            face: n.face,
            form: u.form,
            spacing: u.spacing,
            slots: Vec::new(),
            order: Order::None,
            status: Status::Idle,
            gait: GAIT_WALK,
            enemy: None,
            away: n.pos,
            home: n.pos,
            home_face: n.face,
            detour: None,
            tent: None,
            camped: false,
            post: Vec::new(),
            path: Vec::new(),
            path_to: n.pos,
            path_ms: 0,
            stamina: if u.hp > 0 { 0 } else { STAMINA },
            charge: 0,
            charge_ms: 0,
            arrows,
            arrows_max: arrows,
            next_volley: now,
            next_think: now,
            moved_ms: 0,
            contact_ms: 0,
            run_ms: 0,
            morale: n.ctx.morale,
            ctx: n.ctx,
            losses: Vec::new(),
            mods: Vec::new(),
            stand: false,
            hold: false,
            regroup: false,
            surrender_ms: 0,
            held_ms: 0,
            leap_ms: 0,
            kills: 0,
            kill_xp: 0,
            last_by: None,
        };
        s.slots = form_slots(s.form, n.men as usize, s.spacing, u.form_rnd, i as u32);
        for k in 0..n.men {
            self.men.push(Man {
                squad: i as u16,
                slot: k as u16,
                pos: s.slot_pos(k as usize),
                vel: P::default(),
                face: dir8(n.face),
                act: Act::Stand,
                t0: now,
                until: 0,
                hit: 0,
                target: NONE,
                var: 0,
                hp: u.hp,
                marshal: n.guard && k == 0,
                way: P::default(),
                way_ms: 0,
            });
        }
        self.squads.push(s);
        self.reform(bt, i);
        // на поле бойцы встают сразу в строй
        self.snap(i);
        i
    }

    fn men_of(&self, i: usize) -> std::ops::Range<usize> {
        let s = &self.squads[i];
        s.first as usize..(s.first + s.n0) as usize
    }

    /// Поставить бойцов на места без хода (расстановка).
    fn snap(&mut self, i: usize) {
        let face = dir8(self.squads[i].face);
        let nav = self.nav.nav.clone();
        for m in self.men_of(i) {
            if self.men[m].alive() {
                let p = self.squads[i].slot_pos(self.men[m].slot as usize);
                // место в доме или за стеной — ближайшее свободное у своих
                self.men[m].pos = match &nav {
                    Some(n) if self.squads[i].post.is_empty() => {
                        let zone = n.zone(self.squads[i].pos, Pass::Heavy);
                        n.near(p, Pass::Heavy, zone, None).unwrap_or(p)
                    }
                    _ => p,
                };
                self.men[m].face = face;
            }
        }
    }

    /// Поставить отряд на стену: `at` — места бойцов, `face` — наружу.
    pub fn set_post(&mut self, i: usize, at: Vec<P>, face: P) {
        let n = at.len().max(1) as i64;
        let sum = at.iter().fold(P::default(), |a, &p| a + p);
        let s = &mut self.squads[i];
        s.pos = P::new(sum.x / n, sum.y / n);
        s.face = face;
        s.home = s.pos;
        s.home_face = face;
        let right = s.right();
        s.slots = at
            .iter()
            .map(|&p| {
                let d = p - s.pos;
                ((d.dot(right) / DIR) as i32, (d.dot(face) / DIR) as i32)
            })
            .collect();
        s.post = at;
        for (k, m) in self.men_of(i).enumerate() {
            self.men[m].slot = k as u16;
        }
        self.snap(i);
    }

    /// Сойти со стены в город.
    fn leave_post(&mut self, bt: &BattleTables, i: usize) {
        if self.squads[i].post.is_empty() {
            return;
        }
        self.squads[i].post.clear();
        let from = self.squads[i].pos;
        let p = self
            .ground()
            .and_then(|n| n.near(from, Pass::Town, 0, Some(true)))
            .unwrap_or(from);
        let s = &mut self.squads[i];
        s.pos = p;
        s.home = p;
        s.next_think = 0;
        self.reform(bt, i);
    }

    /// Перестроить отряд под живых: места заново, бойцы — на ближайшие (`x:5c06e0`: обмен парами, до 100
    /// проходов). Маршал — в середине среднего ряда.
    pub fn reform(&mut self, bt: &BattleTables, i: usize) {
        // на стене места не меняются
        if !self.squads[i].post.is_empty() {
            return;
        }
        let u = bt.rt(self.squads[i].unit);
        let mut men: Vec<usize> = self.men_of(i).filter(|&m| self.men[m].alive()).collect();
        let s = &mut self.squads[i];
        s.slots = form_slots(s.form, men.len(), s.spacing, u.form_rnd, i as u32);
        if men.is_empty() {
            return;
        }
        let s = &self.squads[i];
        let (right, face) = (s.right(), s.face);
        // ряды спереди назад, в ряду слева направо: раскладка без пересечений
        let mut slots: Vec<usize> = (0..s.slots.len()).collect();
        let rows = form_rows(s.form, s.slots.len());
        if let Some(mk) = men.iter().position(|&m| self.men[m].marshal) {
            let m = men.remove(mk);
            let mid = rows.len() / 2;
            // место 0 ряда — его середина
            let k: usize = rows[..mid].iter().sum();
            slots.retain(|&x| x != k);
            self.men[m].slot = k as u16;
        }
        men.sort_by_key(|&m| (-(self.men[m].pos - s.pos).dot(face), m));
        let mut at = 0;
        let mut pairs: Vec<(usize, usize)> = Vec::with_capacity(men.len());
        let mut start = 0;
        for &c in &rows {
            let mut row: Vec<usize> = slots
                .iter()
                .copied()
                .filter(|k| (start..start + c).contains(k))
                .collect();
            start += c;
            row.sort_by_key(|&k| s.slots[k].0);
            let mut part: Vec<usize> = men[at..at + row.len()].to_vec();
            at += row.len();
            part.sort_by_key(|&m| ((self.men[m].pos - s.pos).dot(right), m));
            pairs.extend(part.into_iter().zip(row));
        }
        let cost = |m: usize, k: usize| {
            let d = self.men[m].pos - s.slot_pos(k);
            (d.x / PX).pow(2) + (d.y / PX).pow(2)
        };
        for _ in 0..100 {
            let mut swapped = false;
            for a in 0..pairs.len() {
                for b in a + 1..pairs.len() {
                    let ((ma, ka), (mb, kb)) = (pairs[a], pairs[b]);
                    if cost(ma, kb) + cost(mb, ka) < cost(ma, ka) + cost(mb, kb) {
                        pairs[a].1 = kb;
                        pairs[b].1 = ka;
                        swapped = true;
                    }
                }
            }
            if !swapped {
                break;
            }
        }
        for (m, k) in pairs {
            self.men[m].slot = k as u16;
        }
    }

    // -----------------------------------------------------------------------------------------
    // приказы
    // -----------------------------------------------------------------------------------------

    fn commandable(&self, i: usize) -> bool {
        self.squads
            .get(i)
            .is_some_and(|s| s.status.active() && !s.tower && s.alive > 0)
    }

    fn clamp(&self, p: P) -> P {
        self.inside(p, 48 * PX)
    }

    /// Точка поля не ближе `m` к краю: в квадрате — по осям, в ромбе — к центру.
    pub fn inside(&self, p: P, m: i64) -> P {
        if !self.diamond {
            return P::new(p.x.clamp(m, self.size.x - m), p.y.clamp(m, self.size.y - m));
        }
        let c = self.size.x / 2;
        let (dx, dy) = (p.x - c, p.y - c);
        let (d, max) = (dx.abs() + dy.abs(), c - m);
        if d <= max {
            return p;
        }
        P::new(c + dx * max / d, c + dy * max / d)
    }

    /// Расстояние до края поля (в ромбе — по осям).
    fn to_edge(&self, p: P) -> i64 {
        if self.diamond {
            let c = self.size.x / 2;
            c - (p.x - c).abs() - (p.y - c).abs()
        } else {
            p.x.min(p.y).min(self.size.x - p.x).min(self.size.y - p.y)
        }
    }

    /// Где луч из `p` по `dir` выходит за край поля.
    fn edge_from(&self, p: P, dir: P) -> P {
        let (mut lo, mut hi) = (0, self.size.x.max(self.size.y));
        while hi - lo > PX {
            let mid = (lo + hi) / 2;
            if self.to_edge(p + dir.along(mid)) > 0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        self.clamp_field(p + dir.along(hi))
    }

    /// Развернуть строй: на 45° и больше — раздать места заново.
    fn turn(&mut self, bt: &BattleTables, i: usize, face: P) {
        let old = self.squads[i].face;
        self.squads[i].face = face;
        if old.dot(face) < 724 * DIR {
            self.reform(bt, i);
        }
    }

    /// Идти к точке (ПКМ), там встать лицом `face` (перетаскивание) или по ходу.
    pub fn order_move(&mut self, bt: &BattleTables, i: usize, to: P, face: Option<P>, run: bool) {
        if !self.commandable(i) {
            return;
        }
        self.leave_post(bt, i);
        self.squads[i].camped = false;
        let to = self.clamp(to);
        let s = &self.squads[i];
        let go = (to - s.pos).unit().unwrap_or(s.face);
        let face = face.and_then(P::unit).unwrap_or(go);
        let s = &mut self.squads[i];
        s.order = Order::Move { to, face };
        s.status = Status::Moving;
        s.gait = if run && s.stamina > 0 {
            GAIT_RUN
        } else {
            GAIT_WALK
        };
        s.enemy = None;
        s.detour = None;
        s.charge = 0;
        s.home = to;
        s.home_face = face;
        s.next_think = 0;
        self.turn(bt, i, go);
    }

    /// Бить отряд врага; `run` — натиск (ближний бой) или бегом (стрелки).
    pub fn order_attack(&mut self, bt: &BattleTables, i: usize, target: usize, run: bool) {
        if !self.commandable(i)
            || self
                .squads
                .get(target)
                .is_none_or(|t| !t.targetable() || t.side == self.squads[i].side)
        {
            return;
        }
        self.leave_post(bt, i);
        self.squads[i].camped = false;
        let ranged = bt.rt(self.squads[i].unit).ranged;
        let now = self.now();
        let s = &mut self.squads[i];
        let same = s.order
            == Order::Attack {
                squad: target as u16,
            };
        s.order = Order::Attack {
            squad: target as u16,
        };
        s.enemy = Some(target as u16);
        s.status = Status::Engaging;
        s.next_think = 0;
        if !same {
            s.detour = None;
        }
        s.gait = match (run, ranged) {
            _ if s.stamina <= 0 => GAIT_WALK,
            (true, false) => GAIT_CHARGE,
            (true, true) => GAIT_RUN,
            _ => GAIT_WALK,
        };
        if s.gait == GAIT_CHARGE {
            s.charge = 0;
            s.charge_ms = now;
        }
        let d = self.squads[target].pos - self.squads[i].pos;
        if let Some(f) = d.unit() {
            self.turn(bt, i, f);
        }
    }

    /// Остановиться.
    pub fn order_halt(&mut self, i: usize) {
        if !self.commandable(i) {
            return;
        }
        let s = &mut self.squads[i];
        s.camped = false;
        s.order = Order::None;
        s.status = Status::Idle;
        s.enemy = None;
        s.detour = None;
        s.gait = GAIT_WALK;
        s.home = s.pos;
        s.home_face = s.face;
    }

    /// Поставить отряд в его палатку (лагерь, застигнутый врасплох).
    pub fn camp(&mut self, bt: &BattleTables, i: usize, tent: P, face: P) {
        self.place(bt, i, tent, Some(face));
        let s = &mut self.squads[i];
        s.tent = Some(tent);
        s.camped = true;
    }

    /// Пополнить стрелы у своей палатки (`sq_reload`). `false` — нечего или негде.
    pub fn order_reload(&mut self, bt: &BattleTables, i: usize) -> bool {
        if !self.commandable(i) || !self.can_reload(i) {
            return false;
        }
        self.leave_post(bt, i);
        let s = &mut self.squads[i];
        s.order = Order::Reload {
            back: s.pos,
            until: 0,
        };
        s.camped = true;
        s.status = Status::Moving;
        s.gait = GAIT_WALK;
        s.enemy = None;
        s.detour = None;
        s.charge = 0;
        s.next_think = 0;
        true
    }

    /// Стрелкам с палаткой есть что пополнить.
    pub fn can_reload(&self, i: usize) -> bool {
        self.squads.get(i).is_some_and(|s| {
            s.tent.is_some() && s.arrows < s.arrows_max && !matches!(s.order, Order::Reload { .. })
        })
    }

    /// `sq_reload` и `sq_idle` с палаткой: дойти, встать; пополнение — сразу весь колчан.
    fn camp_think(&mut self, bt: &BattleTables, i: usize, now: u64) {
        let Some(tent) = self.squads[i].tent else {
            self.squads[i].camped = false;
            return;
        };
        let near = self.squads[i].pos.dist(tent) <= 32 * PX;
        let Order::Reload { back, until } = self.squads[i].order else {
            if near {
                self.squads[i].status = Status::Idle;
            } else {
                self.squads[i].status = Status::Moving;
                self.advance(bt, i, tent, now, false);
            }
            return;
        };
        if until == 0 {
            self.squads[i].status = Status::Moving;
            let arrived = self.advance(bt, i, tent, now, false);
            let s = &mut self.squads[i];
            let far = back.dist(tent) > 300 * PX;
            let back = if far && s.pos.dist(tent) <= 300 * PX {
                s.pos
            } else {
                back
            };
            let until = if arrived || near { now + RELOAD_MS } else { 0 };
            s.order = Order::Reload { back, until };
        } else if now >= until {
            self.squads[i].arrows = self.squads[i].arrows_max;
            self.note(i, RtNote::Reloaded);
            self.order_move(bt, i, back, None, false);
        } else {
            self.squads[i].status = Status::Idle;
        }
    }

    pub fn set_form(&mut self, bt: &BattleTables, i: usize, form: u8) {
        if self.commandable(i) && self.squads[i].form != form {
            self.squads[i].form = form;
            self.reform(bt, i);
        }
    }

    /// Widen / Narrow: шаг строя ±8 px в пределах 16…48.
    pub fn set_spacing(&mut self, bt: &BattleTables, i: usize, by: i32) {
        if self.commandable(i) {
            let v = (self.squads[i].spacing + by).clamp(SPACING.0, SPACING.1);
            if v != self.squads[i].spacing {
                self.squads[i].spacing = v;
                self.reform(bt, i);
            }
        }
    }

    /// Разворот на 45°·`k`.
    pub fn wheel(&mut self, bt: &BattleTables, i: usize, k: i32) {
        if self.commandable(i) {
            let f = self.squads[i].face.turned(k);
            self.squads[i].home_face = f;
            self.turn(bt, i, f);
            self.reform(bt, i);
        }
    }

    /// Расстановка до боя: отряд сразу на месте.
    pub fn place(&mut self, bt: &BattleTables, i: usize, to: P, face: Option<P>) {
        if !self.commandable(i) {
            return;
        }
        self.leave_post(bt, i);
        let mut to = self.clamp(to);
        if let Some(n) = self.ground() {
            let who = self.pass_of(bt, i);
            to = n.near(to, who, 0, None).unwrap_or(to);
        }
        let s = &mut self.squads[i];
        s.pos = to;
        s.face = face.and_then(P::unit).unwrap_or(s.face);
        s.home = to;
        s.home_face = s.face;
        self.reform(bt, i);
        self.snap(i);
    }

    /// Армия покидает поле (`CArmy::LeaveBattle`): её отряды бегут к своему краю.
    pub fn army_leaves(&mut self, army: ArmyId) {
        for i in 0..self.squads.len() {
            if self.squads[i].army == Some(army) {
                self.flee(i);
            }
        }
    }

    pub fn flee(&mut self, i: usize) {
        if !self.squads[i].status.active() {
            return;
        }
        let s = &self.squads[i];
        let back = match s.side {
            Side::Attacker => P::default() - self.axis,
            Side::Defender => self.axis,
        };
        // до края поля по своей стороне
        let to = self.edge_from(s.pos, back);
        let s = &mut self.squads[i];
        s.post.clear();
        s.camped = false;
        s.away = to;
        s.status = Status::Fleeing;
        s.order = Order::None;
        s.enemy = None;
        s.detour = None;
        s.gait = GAIT_RETREAT;
        self.note(i, RtNote::Flee);
    }

    // -----------------------------------------------------------------------------------------
    // тик
    // -----------------------------------------------------------------------------------------

    pub fn step(&mut self, env: &RtEnv) {
        self.nav_sync();
        self.tick += 1;
        let now = self.now();
        let mut rng = SimRng::stream(
            env.seed,
            Stream::BattleRt,
            (env.battle as u64) << 32 | self.tick,
        );
        self.strikes(env, now, &mut rng);
        self.land_shots(env, now, &mut rng);
        for i in 0..self.squads.len() {
            self.squad_upkeep(env, i, now, &mut rng);
        }
        if self.tick.is_multiple_of(10) {
            self.ai(env, now);
            self.spread_idle(now);
        }
        for i in 0..self.squads.len() {
            self.squad_think(env, i, now, &mut rng);
        }
        self.men_step(env, now, &mut rng);
    }

    // --- удары и выстрелы ---------------------------------------------------------------------

    fn strikes(&mut self, env: &RtEnv, now: u64, rng: &mut SimRng) {
        for m in 0..self.men.len() {
            let x = &self.men[m];
            if x.hit == 0 || now < x.hit || !x.alive() {
                continue;
            }
            let (act, tg) = (x.act, x.target);
            self.men[m].hit = 0;
            match act {
                Act::Fight => {
                    let t = &self.men[tg as usize];
                    // цель пала или отошла
                    if t.alive() && t.pos.dist(self.men[m].pos) <= REACH + BODY {
                        let c = self.melee_chance(env, m, tg as usize);
                        self.wound(env, tg as usize, c, self.men[m].squad, now, rng);
                    }
                }
                Act::Shoot => self.launch(env, m, now, rng),
                _ => {}
            }
        }
    }

    /// Нанести удар с шансом `c` ‰: бойца убивает, у машины снимает HP.
    fn wound(&mut self, env: &RtEnv, tg: usize, c: i64, by: u16, now: u64, rng: &mut SimRng) {
        if self.men[tg].hp > 0 {
            self.men[tg].hp -= (c as i32).min(self.men[tg].hp);
            if self.men[tg].hp == 0 {
                self.kill(env, tg, by, now);
            }
        } else if (rng.below(1000) as i64) < c {
            self.kill(env, tg, by, now);
        }
    }

    fn kill(&mut self, env: &RtEnv, tg: usize, by: u16, now: u64) {
        let i = self.men[tg].squad as usize;
        let slot = self.men[tg].slot as usize;
        let m = &mut self.men[tg];
        m.act = Act::Die;
        m.t0 = now;
        m.until = 0;
        m.hit = 0;
        m.vel = P::default();
        let s = &mut self.squads[i];
        s.alive -= 1;
        s.losses.push(now);
        s.last_by = Some(by);
        let enemy = self.squads[by as usize].side != self.squads[i].side;
        if enemy {
            let b = &mut self.squads[by as usize];
            b.kills += 1;
            b.kill_xp += env.bt.xp.kill;
        }
        let s = &self.squads[i];
        if s.alive == 0 {
            if s.status.on_field() {
                self.squads[i].status = Status::Dead;
                self.note(i, RtNote::Destroyed);
            }
            return;
        }
        // малый отряд перестраивается целиком, большой смыкает колонну
        if s.alive <= 10 {
            self.reform(env.bt, i);
        } else if s.post.is_empty() {
            self.close_file(i, slot);
        }
    }

    /// Место убитого занимает боец ряда сзади, его место — следующий (`x:6a1520`).
    fn close_file(&mut self, i: usize, mut slot: usize) {
        let range = self.men_of(i);
        loop {
            let s = &self.squads[i];
            let Some(&(r, f)) = s.slots.get(slot) else {
                return;
            };
            let step = s.spacing as i64 * PX;
            let next = range
                .clone()
                .filter(|&m| self.men[m].alive() && !self.men[m].marshal)
                .filter_map(|m| {
                    let &(r2, f2) = s.slots.get(self.men[m].slot as usize)?;
                    let back = (f - f2) as i64;
                    let side = (r - r2).abs() as i64;
                    (back > step / 2 && back < step * 3 / 2 && side <= step * 3 / 4)
                        .then_some((side, m))
                })
                .min();
            let Some((_, m)) = next else { return };
            let free = self.men[m].slot as usize;
            self.men[m].slot = slot as u16;
            slot = free;
        }
    }

    /// Шанс удара бойца `a` по бойцу `tg`, ‰ (`x:6bd140`, спека §5).
    pub fn melee_chance(&self, env: &RtEnv, a: usize, tg: usize) -> i64 {
        let (ia, it) = (self.men[a].squad as usize, self.men[tg].squad as usize);
        let (sa, st) = (&self.squads[ia], &self.squads[it]);
        let bt = env.bt;
        let eff = bt.eff_melee[sa.unit as usize][st.unit as usize];
        let mut c = level_chance(eff, sa.level, st.level);
        if sa.gait == GAIT_RETREAT {
            c /= 2;
        }
        if sa.gait == GAIT_CHARGE && sa.enemy == Some(it as u16) {
            let v = if sa.charge > 0 { sa.charge } else { sa.stamina };
            c = c * charge_pct(v as i64) / 100;
        }
        // отряды сошлись вплотную — сторона по самому бойцу
        let from = if sa.pos.dist(st.pos) > 32 * PX {
            sa.pos
        } else {
            self.men[a].pos
        };
        c = c * quarter_pct(from - st.pos, st.face) / 100;
        // застали в палатках
        if st.camped {
            c *= 2;
        }
        c = c * (100 + sa.ctx.attack_pct) / 100;
        c = c * (100 + sa.ctx.kind_pct) / 100;
        if env.forest {
            let (ua, ut) = (bt.unit(sa.unit).special, bt.unit(st.unit).special);
            if ut.defence_low_in_forest {
                c = c * 13 / 10;
            }
            if ut.defence_hi_in_forest {
                c = c * 10 / 13;
            }
            if ua.attack_hi_in_forest {
                c = c * 13 / 10;
            }
            if ua.attack_low_in_forest {
                c = c * 10 / 13;
            }
        }
        c.max(0)
    }

    /// Шанс попадания снаряда отряда `by` в бойца, ‰ (спека §6).
    pub fn ranged_chance(&self, env: &RtEnv, by: usize, tg: usize) -> i64 {
        let it = self.men[tg].squad as usize;
        let (sa, st) = (&self.squads[by], &self.squads[it]);
        let bt = env.bt;
        let eff = bt.eff_ranged[sa.unit as usize][st.unit as usize];
        let mut c = level_chance(eff, sa.level, st.level);
        c = c * (100 + sa.ctx.attack_pct + sa.ctx.ranged_pct) / 100;
        c = c * (100 + sa.ctx.kind_pct) / 100;
        if env.forest {
            c /= 2;
        }
        // высота: только обычные стрелки
        if env.height != 0 && !bt.unit(sa.unit).machine {
            let d = match sa.side {
                Side::Defender => env.height,
                Side::Attacker => -env.height,
            }
            .clamp(-150, 150);
            c = if d > 0 {
                c * (100 + d / 3) / 100
            } else {
                c * (100 + d / 6) / 100
            };
        }
        if self.on_wall(it) {
            c = c * 40 / 100;
        }
        c.max(0)
    }

    /// Отряд на стене.
    pub fn on_wall(&self, i: usize) -> bool {
        !self.squads[i].post.is_empty()
    }

    fn launch(&mut self, env: &RtEnv, m: usize, now: u64, rng: &mut SimRng) {
        let i = self.men[m].squad as usize;
        let u = env.bt.rt(self.squads[i].unit);
        if self.squads[i].arrows <= 0 {
            return;
        }
        let from = self.men[m].pos;
        let tg = self.men[m].target;
        let bombard = self.wall.as_ref().and_then(|w| w.bombard);
        let (aim, vel, wall) = if tg != NONE {
            let t = &self.men[tg as usize];
            (t.pos, t.vel, false)
        } else if let Some(p) = bombard {
            (p, P::default(), true)
        } else {
            return;
        };
        self.squads[i].arrows -= 1;
        if self.squads[i].arrows == 0 {
            self.note(i, RtNote::NoArrows);
        }
        let n = rng.range(u.shots.0, u.shots.1);
        for _ in 0..n {
            let fly = |to: P| (from.dist(to) / PX) as u64 * 1000 / u.shot_speed as u64;
            // упреждение: куда цель дойдёт за время полёта
            let t = fly(aim) as i64;
            let mut to = aim + P::new(vel.x * t / TICK_MS as i64, vel.y * t / TICK_MS as i64);
            let d = u.dispersion.max(0) as u64;
            let mut r = || (rng.below(2 * d + 1) as i64 - d as i64) * PX;
            to = to + P::new(r(), r());
            self.shots.push(Shot {
                from,
                to,
                t0: now,
                land: now + fly(to).max(TICK_MS),
                by: i as u16,
                kind: u.projectile,
                wall,
            });
        }
    }

    fn land_shots(&mut self, env: &RtEnv, now: u64, rng: &mut SimRng) {
        if self.shots.iter().all(|s| s.land > now) {
            return;
        }
        let (due, fly): (Vec<Shot>, Vec<Shot>) = std::mem::take(&mut self.shots)
            .into_iter()
            .partition(|s| s.land <= now);
        self.shots = fly;
        let grid = Grid::build(self.size, &self.men);
        for s in due.iter().filter(|s| !s.wall) {
            let u = env.bt.rt(self.squads[s.by as usize].unit);
            let r = u.shot_radius * PX;
            let mut hit: Vec<(i64, u32)> = Vec::new();
            grid.near(s.to, |j| {
                let m = &self.men[j as usize];
                let v = m.pos - s.to;
                let d = v.norm();
                let near = if s.kind == Projectile::Stone {
                    d <= r
                } else {
                    v.x.abs().max(v.y.abs()) <= SHOT_HALF
                };
                if near && m.alive() && !self.squads[m.squad as usize].tower {
                    hit.push((d, j));
                }
            });
            hit.sort_unstable();
            // стрела — в ближайшего (и в своего), камень — во всех под ударом
            if s.kind != Projectile::Stone {
                hit.truncate(1);
            }
            for (_, j) in hit {
                let c = self.ranged_chance(env, s.by as usize, j as usize);
                self.wound(env, j as usize, c, s.by, now, rng);
            }
        }
    }

    // --- отряд: выносливость, мораль ------------------------------------------------------------

    fn squad_upkeep(&mut self, env: &RtEnv, i: usize, now: u64, rng: &mut SimRng) {
        let s = &self.squads[i];
        if !s.status.on_field() || s.tower {
            return;
        }
        let u = env.bt.rt(s.unit);
        // выносливость (`x:6a09f0`)
        if u.hp == 0 {
            let moved = now.saturating_sub(s.moved_ms) <= TICK_MS && s.moved_ms > 0;
            let contact = s.contact_ms > 0 && now.saturating_sub(s.contact_ms) <= 1000;
            let d = match s.gait {
                GAIT_CHARGE if moved || contact => -8,
                GAIT_RUN | GAIT_RETREAT if moved => -5,
                _ if contact => -2,
                _ if s.status == Status::Fighting => -1,
                _ if moved => 1,
                _ if s.camped => 4,
                _ => 2,
            };
            let s = &mut self.squads[i];
            let before = s.stamina;
            s.stamina = (s.stamina + d).clamp(0, STAMINA);
            if s.gait == GAIT_RUN || s.gait == GAIT_CHARGE {
                s.run_ms = now;
            }
            if s.gait == GAIT_CHARGE {
                if s.charge > 0 {
                    s.charge -= 8;
                    if s.charge <= 0 {
                        s.charge = 0;
                        s.gait = GAIT_WALK;
                    }
                } else if contact && s.contact_ms >= s.charge_ms {
                    // контакт: запас натиска — сколько разбега потрачено
                    if s.stamina > STAMINA / 2 {
                        s.charge = (STAMINA - s.stamina).max(1);
                        self.note(i, RtNote::Clash);
                    } else {
                        s.gait = GAIT_RUN;
                    }
                } else if !moved && now.saturating_sub(s.moved_ms.max(s.charge_ms)) >= 500 {
                    s.gait = GAIT_WALK;
                    self.note(i, RtNote::ChargeFailed);
                }
            }
            let s = &mut self.squads[i];
            if s.stamina == 0 && before > 0 && s.gait != GAIT_RETREAT {
                s.gait = GAIT_WALK;
                self.note(i, RtNote::Exhausted);
            }
        }
        // у палатки стрелы подвозят понемногу: четверть выстрела на бойца за 10 тиков (`x:6a09f0`)
        let s = &mut self.squads[i];
        if s.camped && s.arrows < s.arrows_max && self.tick.is_multiple_of(10) {
            let k = (self.tick / 10) as i32;
            let n = s.alive as i32;
            s.arrows = (s.arrows + n * k / 4 - n * (k - 1) / 4).min(s.arrows_max);
        }
        // мораль и решения — раз в секунду, у каждого отряда свой тик
        if (self.tick + i as u64).is_multiple_of(10) {
            self.squad_morale(env, i, now, rng);
        }
    }

    /// Мораль отряда сейчас (`x:691650`): постоянная часть, потери за 30 с, перевес, события `range`, бег.
    pub fn morale_of(&self, bt: &BattleTables, i: usize, now: u64) -> i64 {
        let s = &self.squads[i];
        let mut m = s.ctx.morale;
        let l = bt.ev(MoraleKind::Loses);
        let lost = s.losses.iter().filter(|&&t| t + l.time_ms > now).count() as i64;
        m += l.clamp(l.max * lost / s.n0.max(1) as i64);
        // перевес сил: линейно, втрое больше — край ±2
        let (mut mine, mut theirs) = (0i64, 0i64);
        for x in &self.squads {
            if x.status.active() && !x.engine && !x.tower {
                if x.side == s.side {
                    mine += x.alive as i64;
                } else {
                    theirs += x.alive as i64;
                }
            }
        }
        if mine > 0 && theirs > 0 {
            let o = bt.ev(MoraleKind::Outnumber);
            let (pct, edge) = if mine >= theirs {
                (mine * 100 / theirs, o.max)
            } else {
                (theirs * 100 / mine, o.min)
            };
            m += edge * (pct.min(300) - 100) / 200;
        }
        let r = bt.ev(MoraleKind::Running);
        if s.run_ms > 0 && s.run_ms + r.time_ms > now {
            m += r.value();
        }
        for k in [
            MoraleKind::RetreatFriend,
            MoraleKind::RetreatEnemy,
            MoraleKind::SurrenderFriend,
            MoraleKind::SurrenderEnemy,
        ] {
            let sum: i64 = s
                .mods
                .iter()
                .filter(|x| x.0 == k && x.2 > now)
                .map(|x| x.1)
                .sum();
            m += bt.ev(k).capped(sum);
        }
        m
    }

    fn squad_morale(&mut self, env: &RtEnv, i: usize, now: u64, rng: &mut SimRng) {
        let bt = env.bt;
        let keep = bt.ev(MoraleKind::Loses).time_ms;
        let s = &mut self.squads[i];
        s.losses.retain(|&t| t + keep > now);
        s.mods.retain(|m| m.2 > now);
        let m = self.morale_of(bt, i, now);
        let lv = bt.levels;
        let s = &mut self.squads[i];
        s.morale = m;
        if s.engine || !s.status.active() {
            return;
        }
        // Regroup
        if m <= 5 || s.stamina <= 100 {
            s.regroup = true;
        } else if s.stamina >= STAMINA {
            s.regroup = false;
        }
        if m <= lv.surrender && self.surrenders(i, now, rng) {
            self.surrender(bt, i, now);
            return;
        }
        let s = &self.squads[i];
        let recent = s
            .losses
            .last()
            .is_some_and(|&t| now.saturating_sub(t) < 2000);
        let again = s.status != Status::Retreating;
        if m <= lv.retreat && !s.stand && again && (recent || s.contact_ms + 5000 > now) {
            self.retreat(bt, i, now);
        }
    }

    /// Сдаётся ли отряд при морали ≤ 0: обычный — да, маршал — по броску `x:696380` (раз в 30 с).
    fn surrenders(&mut self, i: usize, now: u64, rng: &mut SimRng) -> bool {
        let s = &self.squads[i];
        if !s.guard {
            return true;
        }
        if s.surrender_ms > now {
            return false;
        }
        let (mut mine, mut theirs) = (0, 0);
        let mut sides = [false; 4];
        for x in &self.squads {
            if !x.targetable() || x.pos.dist(s.pos) > 1000 * PX {
                continue;
            }
            if x.side == s.side {
                mine += x.alive;
            } else {
                theirs += x.alive;
                sides[quarter(x.pos - s.pos, s.face) as usize] = true;
            }
        }
        let mut pct = 10;
        if theirs >= mine * 2 {
            pct += 20;
        }
        if sides.iter().filter(|x| **x).count() >= 3 {
            pct += 30;
        }
        pct -= if s.king {
            30
        } else if s.prince {
            10
        } else {
            0
        };
        self.squads[i].surrender_ms = now + 30_000;
        rng.chance_pct(pct)
    }

    /// Сдались: отряд ничей и бегом уходит с поля к своему краю (в VM: ход 3, армии нет, статус 7).
    fn surrender(&mut self, bt: &BattleTables, i: usize, now: u64) {
        self.flee(i);
        self.squads[i].status = Status::Surrendered;
        self.squads[i].order = Order::None;
        self.squads[i].enemy = None;
        for m in self.men_of(i) {
            if self.men[m].alive() {
                self.men[m].act = Act::Stand;
                self.men[m].hit = 0;
                self.men[m].vel = P::default();
                self.men[m].t0 = now;
            }
        }
        self.note(i, RtNote::Surrender);
        self.broadcast(
            bt,
            i,
            MoraleKind::SurrenderFriend,
            MoraleKind::SurrenderEnemy,
            now,
        );
    }

    /// Событие `range`: своим и врагам в 1000 px.
    fn broadcast(
        &mut self,
        bt: &BattleTables,
        i: usize,
        friend: MoraleKind,
        enemy: MoraleKind,
        now: u64,
    ) {
        let (pos, side) = (self.squads[i].pos, self.squads[i].side);
        let r = bt.nearby_range * PX;
        for (j, x) in self.squads.iter_mut().enumerate() {
            if j == i || !x.status.active() {
                continue;
            }
            let d = x.pos - pos;
            if d.x.abs().max(d.y.abs()) > r {
                continue;
            }
            let k = if x.side == side { friend } else { enemy };
            let e = bt.ev(k);
            x.mods.push((k, e.value(), now + e.time_ms));
        }
    }

    /// Временный отход (`x:69bdd0`): от врагов вокруг на 1000 px. Врагов рядом нет — отхода нет.
    fn retreat(&mut self, bt: &BattleTables, i: usize, now: u64) {
        let s = &self.squads[i];
        let r = bt.nearby_range * PX;
        let mut away = P::default();
        for x in &self.squads {
            if x.side != s.side && x.targetable() && x.pos.dist(s.pos) <= r {
                away = away + (s.pos - x.pos).unit().unwrap_or(P::default() - s.face);
            }
        }
        let Some(dir) = away.unit() else { return };
        // в тесноте — сколько пустят дома и стена; некуда — стоят
        let far = (1..=5)
            .rev()
            .map(|k| self.clamp(s.pos + dir.along(r * k / 5)));
        // защитники города отходят в город, а не за стену
        let nav = self.ground().filter(|_| self.pass_of(bt, i) == Pass::Town);
        let Some(to) = far
            .into_iter()
            .filter_map(|p| nav.map_or(Some(p), |n| n.near(p, Pass::Town, 0, Some(true))))
            .find(|&p| self.reaches(bt, i, p))
        else {
            return;
        };
        let s = &mut self.squads[i];
        s.post.clear();
        s.camped = false;
        s.away = to;
        s.status = Status::Retreating;
        s.gait = GAIT_RETREAT;
        s.order = Order::None;
        s.enemy = None;
        s.detour = None;
        s.charge = 0;
        self.note(i, RtNote::Retreat);
        self.broadcast(
            bt,
            i,
            MoraleKind::RetreatFriend,
            MoraleKind::RetreatEnemy,
            now,
        );
    }

    // --- отряд: враг и ход центра --------------------------------------------------------------

    /// Просвет между отрядами: расстояние центров без их «радиусов».
    pub fn gap(&self, a: usize, b: usize) -> i64 {
        let (x, y) = (&self.squads[a], &self.squads[b]);
        (x.pos.dist(y.pos) - x.radius() - y.radius()).max(0)
    }

    fn nearest_enemy(&self, i: usize, range: i64) -> Option<usize> {
        (0..self.squads.len())
            .filter(|&j| self.squads[j].side != self.squads[i].side && self.squads[j].targetable())
            .filter(|&j| self.squads[j].status != Status::Fleeing)
            .map(|j| (self.gap(i, j), j))
            .filter(|&(d, j)| d <= range && !self.walled_off(i, j))
            .min()
            .map(|(_, j)| j)
    }

    /// К отряду `j` не пройти: стена без прохода.
    fn walled_off(&self, i: usize, j: usize) -> bool {
        // без таблиц: конница мерит путь как пехота — лестница рядом с ней найдётся и так
        let Some(n) = self.ground() else { return false };
        let who = if self.squads[i].side == Side::Defender && self.wall.is_some() {
            Pass::Town
        } else {
            Pass::Foot
        };
        goal(
            n,
            self.squads[j].pos,
            who,
            n.zone(self.squads[i].pos, who),
            true,
        )
        .is_none()
    }

    /// Дойдёт ли отряд до точки.
    fn reaches(&self, bt: &BattleTables, i: usize, to: P) -> bool {
        let Some(n) = self.ground() else { return true };
        let who = self.pass_of(bt, i);
        let zone = n.zone(self.squads[i].pos, who);
        zone == 0 || goal(n, to, who, zone, true).is_some()
    }

    /// Цель стрелков: приказанная в дальности, иначе ближайшая между min и max.
    fn shoot_target(&self, bt: &BattleTables, i: usize) -> Option<usize> {
        let s = &self.squads[i];
        let u = bt.rt(s.unit);
        let (lo, hi) = (u.min_range * PX, u.max_range * PX);
        let ok = |j: usize| {
            let x = &self.squads[j];
            let d = x.pos.dist(s.pos);
            x.side != s.side && x.targetable() && x.status != Status::Fleeing && d >= lo && d <= hi
        };
        if let Order::Attack { squad } = s.order
            && ok(squad as usize)
        {
            return Some(squad as usize);
        }
        (0..self.squads.len())
            .filter(|&j| ok(j))
            .min_by_key(|&j| (self.squads[j].pos.dist(s.pos), j))
    }

    fn squad_think(&mut self, env: &RtEnv, i: usize, now: u64, rng: &mut SimRng) {
        let bt = env.bt;
        let s = &self.squads[i];
        if s.status == Status::Surrendered && s.alive > 0 {
            let to = s.away;
            if self.advance(bt, i, to, now, true) {
                self.squads[i].away = self.squads[i].pos;
            }
            return;
        }
        if !s.status.on_field() || s.alive == 0 {
            return;
        }
        let u = bt.rt(s.unit);
        if u.ranged {
            self.volley(env, i, now, rng);
        }
        if self.squads[i].tower {
            return;
        }
        if !self.squads[i].post.is_empty() {
            // на стене стоят, пока враг не в городе
            let at = self.squads[i].pos;
            let foe = self.ground().is_some_and(|n| {
                self.squads.iter().any(|x| {
                    x.side != self.squads[i].side
                        && x.targetable()
                        && !x.engine
                        && x.pos.dist(at) < POST_LEAVE
                        && n.inside(x.pos)
                })
            });
            if foe {
                self.leave_post(bt, i);
            } else {
                self.squads[i].status = Status::Idle;
                return;
            }
        }
        match self.squads[i].status {
            Status::Fleeing => {
                let to = self.squads[i].away;
                if self.advance(bt, i, to, now, true) {
                    self.squads[i].away = self.squads[i].pos;
                }
                return;
            }
            Status::Retreating => {
                let to = self.squads[i].away;
                if self.advance(bt, i, to, now, true) {
                    let m = self.morale_of(bt, i, now);
                    let s = &self.squads[i];
                    let recent = s
                        .losses
                        .last()
                        .is_some_and(|&t| now.saturating_sub(t) < 2000);
                    if m <= bt.levels.retreat && recent && !s.stand {
                        self.retreat(bt, i, now);
                    }
                    let s = &mut self.squads[i];
                    if s.status == Status::Retreating && s.away == to {
                        s.status = Status::Idle;
                        s.gait = GAIT_WALK;
                        s.home = s.pos;
                        self.note(i, RtNote::FallBack);
                        // разворот к врагу
                        if let Some(j) = self.nearest_enemy(i, 2000 * PX)
                            && let Some(f) = (self.squads[j].pos - self.squads[i].pos).unit()
                        {
                            self.squads[i].home_face = f;
                            self.turn(bt, i, f);
                        }
                        self.reform(bt, i);
                    }
                }
                return;
            }
            _ => {}
        }
        if self.squads[i].camped {
            self.camp_think(bt, i, now);
            return;
        }
        // приказ
        match self.squads[i].order {
            Order::Move { to, face } => {
                self.squads[i].status = Status::Moving;
                if self.advance(bt, i, to, now, false) {
                    let s = &mut self.squads[i];
                    s.order = Order::None;
                    s.status = Status::Idle;
                    s.gait = GAIT_WALK;
                    s.next_think = now + 1000;
                    self.turn(bt, i, face);
                    self.reform(bt, i);
                }
            }
            Order::Attack { squad } => {
                let t = &self.squads[squad as usize];
                if !t.targetable() || t.status == Status::Fleeing {
                    self.order_halt(i);
                    self.reform(bt, i);
                    return;
                }
                self.squads[i].enemy = Some(squad);
                self.engage(bt, i, squad as usize, now);
            }
            Order::None | Order::Reload { .. } => self.idle(bt, i, now),
        }
    }

    /// `sq_idle`: ближайший враг в радиусе — в бой; врага нет — на своё место.
    fn idle(&mut self, bt: &BattleTables, i: usize, now: u64) {
        let u = bt.rt(self.squads[i].unit);
        if u.siege {
            self.squads[i].status = Status::Idle;
            return;
        }
        let s = &self.squads[i];
        let range = if s.stand || now < 10_000 && !s.player {
            16
        } else if s.player {
            100
        } else {
            300
        } * PX;
        let leash = range + 200 * PX;
        if now >= s.next_think {
            self.squads[i].next_think = now + 1000;
            let cur = self.squads[i].enemy.map(|e| e as usize).filter(|&e| {
                self.squads[e].targetable()
                    && self.squads[e].status != Status::Fleeing
                    && self.gap(i, e) <= leash
                    && self.squads[i].pos.dist(self.squads[i].home) <= 600 * PX
            });
            // стрелки со стрелами стоят и бьют залпами: врукопашную — только вплотную
            let shoots = u.ranged && self.squads[i].arrows > 0 && !self.squads[i].hold;
            let r = if shoots { 16 * PX } else { range };
            let e = cur.or_else(|| self.nearest_enemy(i, r));
            self.squads[i].enemy = e.map(|e| e as u16);
        }
        if let Some(e) = self.squads[i].enemy {
            if self.squads[i].stand {
                // держит место: бойцы бьют сами
                self.squads[i].status = Status::Fighting;
            } else {
                self.engage(bt, i, e as usize, now);
            }
            return;
        }
        let (home, face) = (self.squads[i].home, self.squads[i].home_face);
        if !self.squads[i].stand && self.squads[i].pos.dist(home) > 24 * PX {
            self.squads[i].status = Status::Moving;
            self.squads[i].gait = GAIT_WALK;
            if self.advance(bt, i, home, now, false) {
                // место занято домом — встали рядом
                self.squads[i].home = self.squads[i].pos;
                self.turn(bt, i, face);
                self.reform(bt, i);
            }
        } else if self.squads[i].status != Status::Idle {
            self.squads[i].status = Status::Idle;
            self.squads[i].gait = GAIT_WALK;
            self.turn(bt, i, face);
            self.reform(bt, i);
        }
    }

    /// `sq_fight`: сблизиться и биться. Стрелки со стрелами встают на дальности.
    fn engage(&mut self, bt: &BattleTables, i: usize, e: usize, now: u64) {
        let u = bt.rt(self.squads[i].unit);
        let d = self.squads[e].pos.dist(self.squads[i].pos);
        if u.ranged && self.squads[i].arrows > 0 && !self.squads[i].hold {
            if d <= u.max_range * PX - 24 * PX {
                // дошёл на дальность — SQ_FIGHTING (`sq_fight`): стрельба тоже утомляет, −1 за тик
                self.squads[i].status = Status::Fighting;
                self.squads[i].gait = GAIT_WALK;
                if let Some(f) = (self.squads[e].pos - self.squads[i].pos).unit() {
                    self.turn(bt, i, f);
                }
                return;
            }
        } else if u.siege {
            return;
        }
        if let Some(p) = self.squads[i].detour {
            self.squads[i].status = Status::Engaging;
            if self.advance(bt, i, p, now, false) || d < 300 * PX {
                self.squads[i].detour = None;
            }
            return;
        }
        let contact = {
            let s = &self.squads[i];
            s.contact_ms > 0 && now.saturating_sub(s.contact_ms) <= 1000
        };
        self.squads[i].status = if contact || d <= 16 * PX {
            Status::Fighting
        } else {
            Status::Engaging
        };
        // своей полосой: отряды, идущие на одного врага, не ложатся друг на друга
        let to = self.lane(i, e);
        let l = self.squads[i].pos.dist(to);
        if l > 16 * PX {
            self.advance(bt, i, to, now, false);
        }
        // дальний враг: путь прокладывается заново, и центр перескакивает вперёд, бойцы догоняют бегом
        let s = &mut self.squads[i];
        if s.leap_ms == 0 {
            s.leap_ms = now + hash2(i as u32, 5) as u64 % LEAP_MS;
        } else if now >= s.leap_ms {
            s.leap_ms = now + LEAP_MS;
            if s.gait == GAIT_WALK
                && l > 600 * PX
                && self.sees(i, to)
                && let Some(dir) = (to - self.squads[i].pos).unit()
            {
                self.squads[i].pos = self.squads[i].pos + dir.along(LEAP);
            }
        }
    }

    /// Прямая от отряда до точки свободна.
    fn sees(&self, i: usize, to: P) -> bool {
        self.ground()
            .is_none_or(|n| n.clear(self.squads[i].pos, to, Pass::Heavy))
    }

    /// Точка у врага `e` против нынешней полосы отряда `i`: вбок не дальше половины радиуса врага.
    fn lane(&self, i: usize, e: usize) -> P {
        let t = &self.squads[e];
        let r = t.face.right();
        let half = t.radius() / 2;
        let off = (self.squads[i].pos - t.pos).dot(r) / DIR;
        t.pos + r.along(off.clamp(-half, half))
    }

    /// Шаг центра к точке. `true` — дошёл. Центр ждёт бойцов, если они отстали в среднем больше чем на два
    /// шага строя (в схватке их держат удары), — кроме отхода и бегства.
    fn advance(&mut self, bt: &BattleTables, i: usize, to: P, now: u64, flight: bool) -> bool {
        let u = bt.rt(self.squads[i].unit);
        let s = &self.squads[i];
        if !flight && self.lag(i) > 2 * s.spacing as i64 * PX {
            return false;
        }
        let mut v = match s.gait {
            GAIT_WALK => u.walk,
            GAIT_RUN | GAIT_CHARGE => u.run,
            _ => u.charge,
        };
        if self.in_water(s.pos) {
            v = v.min(WATER_SPEED);
        }
        let (mut way, mut end) = self.squad_way(bt, i, to, now);
        if way.is_none() {
            if flight {
                return true;
            }
            // стена без прохода: к воротам — рубить их
            let Some(w) = self
                .wall
                .as_ref()
                .filter(|_| self.squads[i].side == Side::Attacker)
            else {
                return false;
            };
            let k = hash2(i as u32, 11) as i64 % 161 - 80;
            let gate = w.gate + w.gate_out.along(150 * PX) + w.gate_out.right().along(k * PX);
            way = self.squad_way(bt, i, gate, now).0;
            end = false;
        }
        let Some(way) = way else {
            return false;
        };
        let s = &self.squads[i];
        let step = v * PX * TICK_MS as i64 / 1000;
        let d = way - s.pos;
        let l = d.norm();
        if l > 0 {
            let dir = d.unit().unwrap_or(s.face);
            // лицом по ходу: поворот не больше 45° за тик
            let want = dir8(dir);
            let cur = dir8(s.face);
            let face = if want == cur {
                dir
            } else {
                dir_of8(turn8(cur, want))
            };
            let s = &mut self.squads[i];
            s.pos = if l <= step {
                way
            } else {
                s.pos + dir.along(step)
            };
            s.moved_ms = now;
            if l > 4 * PX {
                self.turn(bt, i, face);
            }
        }
        end && l <= step
    }

    /// Среднее отставание бойцов от мест.
    fn lag(&self, i: usize) -> i64 {
        let s = &self.squads[i];
        let sum: i64 = self
            .men_of(i)
            .filter(|&m| self.men[m].alive())
            .map(|m| self.men[m].pos.dist(s.slot_pos(self.men[m].slot as usize)))
            .sum();
        sum / s.alive.max(1) as i64
    }

    pub fn in_water(&self, p: P) -> bool {
        self.river.is_some_and(|(a, b)| p.y >= a && p.y <= b)
    }

    /// Ближайшая точка пути центра отряда: прямо, а мимо домов и стен — по сетке. Второе — точка конечная.
    /// `None` — прохода нет.
    fn squad_way(&mut self, bt: &BattleTables, i: usize, to: P, now: u64) -> (Option<P>, bool) {
        let Some(nav) = self.nav.nav.clone() else {
            return (Some(to), true);
        };
        let who = self.pass_of(bt, i);
        let from = self.squads[i].pos;
        let zone = nav.zone(from, who);
        if zone == 0 {
            // со стены — в город, из тесноты — на улицу
            return (
                nav.near(from, who, 0, (who == Pass::Town).then_some(true)),
                false,
            );
        }
        let Some(to) = goal(&nav, to, who, zone, true) else {
            return (None, false);
        };
        let s = &mut self.squads[i];
        if nav.clear(from, to, who) {
            s.path.clear();
            return (Some(to), true);
        }
        let age = now.saturating_sub(s.path_ms);
        let stale = s.path.is_empty()
            || s.path_to.dist(to) > 100 * PX && age >= 1000
            || age >= 5000
            || !nav.clear(from, s.path[0], who);
        if stale {
            s.path = nav.path(from, to, who, usize::MAX);
            s.path_to = to;
            s.path_ms = now;
        }
        while s.path.len() > 1
            && (from.dist(s.path[0]) <= 4 * PX || nav.clear(from, s.path[1], who))
        {
            s.path.remove(0);
        }
        (s.path.first().copied(), false)
    }

    /// Куда шагнуть бойцу `m`, чтобы прийти в `to`: прямо или в обход угла (обход выбирается на 0,7 с).
    fn man_way(&mut self, bt: &BattleTables, m: usize, to: P, now: u64) -> Option<P> {
        let Some(nav) = self.nav.nav.clone() else {
            return Some(to);
        };
        let i = self.men[m].squad as usize;
        if !self.squads[i].post.is_empty() {
            return Some(to);
        }
        let who = self.pass_of(bt, i);
        let (from, center) = (self.men[m].pos, self.squads[i].pos);
        let zone = nav.zone(from, who);
        if zone == 0 {
            let z = nav.zone(center, who);
            return nav
                .near(
                    from,
                    who,
                    z,
                    (who == Pass::Town && nav.on_wall(from)).then_some(true),
                )
                .or_else(|| nav.near(from, who, 0, None));
        }
        // место строя на стене — с той её стороны, где отряд
        let inner = nav.on_wall(center) || nav.inside(center);
        let to =
            goal(&nav, to, who, zone, inner).or_else(|| goal(&nav, center, who, zone, inner))?;
        if nav.clear(from, to, who) {
            return Some(to);
        }
        let x = &self.men[m];
        if x.way_ms > 0 && now < x.way_ms + 700 {
            if x.way == from {
                return None;
            }
            if x.way.dist(from) > 4 * PX && nav.clear(from, x.way, who) {
                return Some(x.way);
            }
        }
        let way = nav.path(from, to, who, 4000).first().copied();
        let x = &mut self.men[m];
        x.way = way.unwrap_or(from);
        x.way_ms = now;
        way
    }

    /// Праздные свои отряды ближе 100 px расходятся (`x:69e8f0`).
    fn spread_idle(&mut self, now: u64) {
        let idle = |s: &RtSquad| {
            s.status == Status::Idle
                && s.order == Order::None
                && s.enemy.is_none()
                && !s.tower
                && !s.stand
                && now > 1000
        };
        for i in 0..self.squads.len() {
            for j in i + 1..self.squads.len() {
                let (a, b) = (&self.squads[i], &self.squads[j]);
                if a.side != b.side || !idle(a) || !idle(b) || a.home.dist(b.home) >= 60 * PX {
                    continue;
                }
                let dir = (b.home - a.home).unit().unwrap_or_else(|| a.face.right());
                let p = self.clamp(b.home + dir.along(40 * PX));
                self.squads[j].home = p;
            }
        }
    }

    // --- залп -----------------------------------------------------------------------------------

    fn volley(&mut self, env: &RtEnv, i: usize, now: u64, rng: &mut SimRng) {
        let s = &self.squads[i];
        let u = env.bt.rt(s.unit);
        if now < s.next_volley
            || s.arrows <= 0
            || s.hold
            || s.camped
            || matches!(s.status, Status::Retreating | Status::Fleeing)
            || (s.moved_ms > 0 && now.saturating_sub(s.moved_ms) < 300)
        {
            return;
        }
        let bombard = s.engine
            && u.projectile == Projectile::Stone
            && self.wall.as_ref().is_some_and(|w| w.bombard.is_some());
        let target = if bombard {
            None
        } else {
            match self.shoot_target(env.bt, i) {
                Some(t) => Some(t),
                None => return,
            }
        };
        let (lo, hi) = (u.min_range * PX, u.max_range * PX);
        let foes: Vec<usize> = target.map_or(Vec::new(), |t| {
            self.men_of(t)
                .filter(|&m| self.men[m].alive() && !self.shielded(m))
                .collect()
        });
        let mut shot = false;
        for m in self.men_of(i) {
            if !self.men[m].alive() || self.men[m].busy(now) {
                continue;
            }
            let from = self.men[m].pos;
            let mut tg = NONE;
            if !bombard {
                let mut best = i64::MAX;
                let mut ties = 0;
                for &f in &foes {
                    let d = self.men[f].pos.dist(from);
                    if d < lo || d > hi {
                        continue;
                    }
                    let q = (d / PX).pow(2) / 2500;
                    if q < best {
                        (best, ties, tg) = (q, 1, f as u32);
                    } else if q == best {
                        ties += 1;
                        if rng.below(ties) == 0 {
                            tg = f as u32;
                        }
                    }
                }
                if tg == NONE {
                    continue;
                }
            }
            let aim = if tg == NONE {
                self.wall.as_ref().and_then(|w| w.bombard).unwrap_or(from)
            } else {
                self.men[tg as usize].pos
            };
            let x = &mut self.men[m];
            x.act = Act::Shoot;
            x.t0 = now;
            x.hit = now + u.shoot.hit.max(1);
            x.until = now + u.shoot.ms;
            x.target = tg;
            x.face = dir8(aim - from);
            x.vel = P::default();
            shot = true;
        }
        if shot {
            self.squads[i].next_volley = now + FIRE_MS.max(u.shoot.ms);
            self.note(i, RtNote::Volley);
        }
    }

    /// Маршала не бьют, пока с ним есть гвардия (`CanAttack`).
    fn shielded(&self, m: usize) -> bool {
        self.men[m].marshal && self.squads[self.men[m].squad as usize].alive > 1
    }

    // --- боец -----------------------------------------------------------------------------------

    fn men_step(&mut self, env: &RtEnv, now: u64, rng: &mut SimRng) {
        let grid = Grid::build(self.size, &self.men);
        for m in 0..self.men.len() {
            if !self.men[m].alive() || self.men[m].busy(now) {
                continue;
            }
            let i = self.men[m].squad as usize;
            let s = &self.squads[i];
            let prisoner = s.status == Status::Surrendered;
            if !s.status.on_field() && !prisoner || s.tower {
                self.men[m].set(Act::Stand, now);
                continue;
            }
            let u = env.bt.rt(s.unit);
            let running = matches!(s.status, Status::Retreating | Status::Fleeing) || prisoner;
            let melee = env.bt.unit(s.unit);
            let can = !running && !u.siege && !melee.machine;
            let foe = can.then(|| self.man_enemy(m, &grid, now)).flatten();
            let slot = s.slot_pos(self.men[m].slot as usize);
            let reach = if u.ranged { REACH_RANGED } else { REACH };
            if let Some(f) = foe {
                let fp = self.men[f as usize].pos;
                let d = fp.dist(self.men[m].pos);
                if d <= reach {
                    self.begin_strike(u, m, f, now, rng);
                    continue;
                }
                self.man_move(env, m, fp, u.run, now, &grid);
                continue;
            }
            // бежавший дошёл до края — ушёл с поля
            if (s.status == Status::Fleeing || prisoner)
                && (self.at_edge(self.men[m].pos)
                    || s.pos.dist(s.away) <= PX && slot.dist(self.men[m].pos) <= 2 * PX)
            {
                self.man_gone(m);
                continue;
            }
            let v = if running || s.form >= FORM_FREE {
                let (a, b) = (u.run.min(u.charge), u.run.max(u.charge));
                a + (hash2(m as u32, 3) as i64) % (b - a + 1)
            } else if s.gait == GAIT_WALK {
                u.run
            } else {
                u.charge
            };
            if slot.dist(self.men[m].pos) > 2 * PX {
                self.man_move(env, m, slot, v, now, &grid);
            } else {
                let want = dir8(self.squads[i].face);
                let x = &mut self.men[m];
                x.vel = P::default();
                x.face = turn8(x.face, want);
                x.set(Act::Stand, now);
            }
        }
    }

    fn at_edge(&self, p: P) -> bool {
        self.to_edge(p) <= 40 * PX
    }

    fn man_gone(&mut self, m: usize) {
        self.men[m].act = Act::Gone;
        let i = self.men[m].squad as usize;
        if self.squads[i].status != Status::Surrendered
            && self.men_of(i).all(|k| !self.men[k].alive())
        {
            self.squads[i].status = Status::Gone;
        }
    }

    /// Враг бойца (`x:6bd380`): ближайший в 32 + ¾ шага строя; далеко от места и отряд шёл — лишь из
    /// отряда-цели.
    fn man_enemy(&self, m: usize, grid: &Grid, now: u64) -> Option<u32> {
        let me = &self.men[m];
        let s = &self.squads[me.squad as usize];
        let r = 32 * PX + s.spacing as i64 * PX * 3 / 4;
        let away = me.pos.dist(s.slot_pos(me.slot as usize)) > s.spacing as i64 * PX
            && now.saturating_sub(s.moved_ms) < 500
            && s.enemy.is_some();
        let nav = self.ground();
        let mut best: Option<(i64, u32)> = None;
        grid.near(me.pos, |j| {
            let x = &self.men[j as usize];
            let t = &self.squads[x.squad as usize];
            if t.side == s.side || !t.targetable() || !x.alive() || self.shielded(j as usize) {
                return;
            }
            if away && s.enemy != Some(x.squad) {
                return;
            }
            let d = x.pos.dist(me.pos);
            // сквозь стену и дом не бьют
            if d <= r
                && best.is_none_or(|b| (d, j) < b)
                && nav.is_none_or(|n| n.clear(me.pos, x.pos, Pass::Foot))
            {
                best = Some((d, j));
            }
        });
        if let Some(b) = best {
            return Some(b.1);
        }
        // передний ряд (у клина — и края) идёт в отряд-цель, когда отряды сошлись (`x:623820`, `6940c0`)
        let e = s.enemy? as usize;
        if !self.front(m) || s.stand || !self.squads[e].targetable() {
            return None;
        }
        if s.pos.dist(self.squads[e].pos) > 32 * PX + s.radius() {
            return None;
        }
        self.men_of(e)
            .filter(|&j| self.men[j].alive() && !self.shielded(j))
            .map(|j| (self.men[j].pos.dist(me.pos), j as u32))
            .min()
            .map(|b| b.1)
    }

    /// Боец на краю строя, который первым встречает врага: ряд 0, у клина — ещё и концы рядов. Остаток
    /// отряда (до 10) дерётся весь: иначе колонна в одного бойца билась бы по очереди.
    fn front(&self, m: usize) -> bool {
        let me = &self.men[m];
        let s = &self.squads[me.squad as usize];
        if s.alive <= 10 {
            return true;
        }
        let mut k = me.slot as usize;
        for (r, c) in form_rows(s.form, s.slots.len()).into_iter().enumerate() {
            if k < c {
                return r == 0 || s.form == FORM_WEDGE && k + 2 >= c;
            }
            k -= c;
        }
        false
    }

    fn begin_strike(&mut self, u: &RtUnit, m: usize, f: u32, now: u64, rng: &mut SimRng) {
        let var = rng.below(u.fights.len() as u64) as usize;
        let a = u.fights[var];
        let jitter = rng.below(21);
        let to = self.men[f as usize].pos;
        let (i, fi) = (self.men[m].squad, self.men[f as usize].squad);
        let x = &mut self.men[m];
        x.act = Act::Fight;
        x.var = var as u8;
        x.t0 = now;
        x.hit = (now + a.hit + jitter).saturating_sub(10).max(now + 1);
        x.until = now + a.ms.max(TICK_MS);
        x.target = f;
        x.face = dir8(to - x.pos);
        x.vel = P::default();
        self.squads[i as usize].contact_ms = now;
        if self.squads[i as usize].enemy.is_none() && self.squads[i as usize].order == Order::None {
            self.squads[i as usize].enemy = Some(fi);
        }
    }

    /// Шаг бойца к точке: поворот 45° за тик, столкновения (`x:622c10`…).
    fn man_move(&mut self, env: &RtEnv, m: usize, to: P, v: i64, now: u64, grid: &Grid) {
        let me = &self.men[m];
        let i = me.squad as usize;
        let u = env.bt.rt(self.squads[i].unit);
        let v = if self.in_water(me.pos) {
            v.min(WATER_SPEED)
        } else if self.ground().is_some_and(|n| n.ladder(me.pos)) {
            v.min(LADDER_SPEED)
        } else {
            v
        };
        let way = self.man_way(env.bt, m, to, now);
        let me = &self.men[m];
        let Some(way) = way else {
            self.men[m].vel = P::default();
            self.men[m].set(Act::Stand, now);
            return;
        };
        let d = way - me.pos;
        let l = d.norm();
        let Some(dir) = d.unit() else { return };
        let full = v * PX * TICK_MS as i64 / 1000;
        let mut step = if l <= full { d } else { dir.along(full) };
        match self.collide(env, m, me.pos + step, grid, now) {
            Hit::Free => {}
            Hit::Own => {
                // свой: обойти сбоку
                let k = if hash2(m as u32, (now / 500) as u32) & 1 == 0 {
                    2
                } else {
                    -2
                };
                step = dir.turned(k).along(full.min(l));
                if !matches!(
                    self.collide(env, m, self.men[m].pos + step, grid, now),
                    Hit::Free
                ) {
                    self.wait(m, now, 200);
                    return;
                }
            }
            Hit::Push(j) => {
                // другого отодвинуть до радиуса
                let p = self.men[m].pos + step;
                let other = &self.men[j as usize];
                let r = self.body(env, i, other.squad as usize) + PX;
                let out = (other.pos - p).unit().unwrap_or(dir.right());
                let q = p + out.along(r);
                self.men[j as usize].pos = self.keep_side(other.pos, self.clamp(q));
            }
            Hit::Stop => {
                self.wait(m, now, 500);
                return;
            }
        }
        let was = self.men[m].pos;
        let mut p = self.clamp_field(was + step);
        if let Some(n) = self.ground() {
            // вдоль дома, а не в него
            let who = self.pass_of(env.bt, i);
            if n.free(was, who) && !n.free(p, who) {
                let slide = [P::new(p.x, was.y), P::new(was.x, p.y)];
                match slide.into_iter().find(|&q| q != was && n.free(q, who)) {
                    Some(q) => p = q,
                    None => {
                        self.wait(m, now, 200);
                        return;
                    }
                }
            }
        }
        let x = &mut self.men[m];
        x.vel = p - x.pos;
        x.pos = p;
        x.face = turn8(x.face, dir8(step));
        let speed = step.norm() * 1000 / (PX * TICK_MS as i64);
        let s = &self.squads[i];
        let act = if s.gait == GAIT_CHARGE && speed > u.walk * 5 / 4 {
            Act::Charge
        } else if speed > u.walk * 5 / 4 {
            Act::Run
        } else {
            Act::Walk
        };
        self.men[m].set(act, now);
    }

    fn clamp_field(&self, p: P) -> P {
        self.inside(p, 0)
    }

    /// Толчок не заносит в дом и за стену.
    fn keep_side(&self, from: P, to: P) -> P {
        match self.ground() {
            Some(n) if !n.clear(from, to, Pass::Foot) => from,
            _ => to,
        }
    }

    fn wait(&mut self, m: usize, now: u64, ms: u64) {
        let x = &mut self.men[m];
        x.vel = P::default();
        x.act = Act::Hold;
        x.t0 = now;
        x.until = now + ms;
    }

    fn body(&self, env: &RtEnv, i: usize, j: usize) -> i64 {
        let big = |k: usize| {
            let u = env.bt.rt(self.squads[k].unit);
            u.mounted || u.siege
        };
        if self.squads[i].side == self.squads[j].side && (big(i) || big(j)) {
            BODY_BIG
        } else {
            BODY
        }
    }

    fn collide(&self, env: &RtEnv, m: usize, p: P, grid: &Grid, now: u64) -> Hit {
        let me = &self.men[m];
        let i = me.squad as usize;
        let s = &self.squads[i];
        let mut res = Hit::Free;
        if matches!(
            s.status,
            Status::Fleeing | Status::Retreating | Status::Surrendered
        ) {
            return res;
        }
        let mut best = i64::MAX;
        grid.near(me.pos, |j| {
            if j as usize == m {
                return;
            }
            let x = &self.men[j as usize];
            let k = x.squad as usize;
            let t = &self.squads[k];
            if !x.alive() || !t.status.active() || t.tower {
                return;
            }
            let (was, d) = (x.pos.dist(me.pos), x.pos.dist(p));
            // считается лишь сближение
            if d >= was || d >= best {
                return;
            }
            let hit = if k == i {
                if d < BODY_OWN { Hit::Own } else { return }
            } else {
                if d >= self.body(env, i, k) {
                    return;
                }
                // чужие отряды сталкиваются, только если кто-то в бою
                if t.side == s.side && s.enemy.is_none() && t.enemy.is_none() {
                    return;
                }
                // своего отодвигают и из ожидания (`x:6bd670` не смотрит на состояние), но не из удара;
                // иначе обходят сбоку
                if t.side != s.side {
                    Hit::Stop
                } else if (!x.busy(now) || x.act == Act::Hold)
                    && hash2(m as u32 ^ j, (now / 500) as u32) & 1 == 0
                {
                    Hit::Push(j)
                } else {
                    Hit::Own
                }
            };
            best = d;
            res = hit;
        });
        res
    }

    // --- ИИ («RAKIA», спека §10) ----------------------------------------------------------------

    fn ai(&mut self, env: &RtEnv, now: u64) {
        for side in [Side::Attacker, Side::Defender] {
            self.ai_side(env, side, now);
        }
    }

    fn ai_side(&mut self, env: &RtEnv, side: Side, now: u64) {
        let bt = env.bt;
        let mine: Vec<usize> = (0..self.squads.len())
            .filter(|&i| {
                let s = &self.squads[i];
                s.side == side && !s.player && !s.tower && s.alive > 0 && s.status.active()
            })
            .filter(|&i| {
                self.squads[i].status != Status::Retreating && !bt.rt(self.squads[i].unit).siege
            })
            .collect();
        if mine.is_empty() {
            return;
        }
        // оборона: ждать на месте, пока враг не подойдёт
        let holds = self.defends == Some(side);
        let mut tasks: Vec<(i64, usize)> = (0..self.squads.len())
            .filter(|&j| self.squads[j].side != side && self.squads[j].targetable())
            .filter(|&j| self.squads[j].status != Status::Fleeing && !self.squads[j].engine)
            .map(|j| {
                let d = mine.iter().map(|&i| self.gap(i, j)).min().unwrap_or(0);
                // маршал первым; иначе по расстоянию до ближайшего своего
                (if self.squads[j].guard { d / 4 } else { d }, j)
            })
            .collect();
        tasks.sort_unstable();
        // раздача (`x:6a8470`): задача набирает отряды до квоты — сперва ничьих, потом прежних своих, потом
        // ближних. Первый ближний и первый стрелковый уходят из общего списка, остальные — запас: их может
        // забрать следующая задача
        let mut pool = mine.clone();
        let mut task: Vec<Option<usize>> = vec![None; self.squads.len()];
        let mut nth = vec![0usize; self.squads.len()];
        let mut assigned = 0;
        for &(_, j) in &tasks {
            // таблица `0x867b28`: ближних, стрелковых, всего
            let (melee, shooters, total) = if self.squads[j].guard {
                (5, 3, 8)
            } else {
                (3, 3, 3)
            };
            let mut can: Vec<_> = pool
                .iter()
                .copied()
                .filter(|&i| {
                    let s = &self.squads[i];
                    // свой маршал и Regroup идут, лишь пока назначено не больше двух отрядов
                    let late = (s.guard || s.regroup) && assigned > 2;
                    // натиск цели не меняет
                    let bound = s.gait == GAIT_CHARGE
                        && s.enemy.is_some_and(|e| {
                            e as usize != j && self.squads[e as usize].targetable()
                        });
                    let far = holds && self.gap(i, j) > bt.rt(s.unit).max_range.max(500) * PX;
                    !late && !bound && !far && !self.screened(i, j)
                })
                .map(|i| {
                    let s = &self.squads[i];
                    let was = s.order == Order::Attack { squad: j as u16 };
                    (
                        (
                            s.guard || s.regroup,
                            task[i].is_some(),
                            !was,
                            self.gap(i, j),
                        ),
                        i,
                    )
                })
                .collect();
            can.sort_unstable();
            let mut n = [0; 2];
            for (_, i) in can {
                let r = bt.rt(self.squads[i].unit).ranged as usize;
                if n[r] >= [melee, shooters][r] || n[0] + n[1] >= total {
                    continue;
                }
                n[r] += 1;
                if task[i].is_none() {
                    assigned += 1;
                }
                if task[i].is_some() || n[r] == 1 {
                    pool.retain(|&x| x != i);
                }
                task[i] = Some(j);
                nth[i] = n[0] + n[1] - 1;
            }
        }
        let front: Vec<usize> = mine
            .iter()
            .copied()
            .filter(|&i| task[i].is_some())
            .collect();
        for &i in &mine {
            match task[i] {
                Some(j) => self.ai_attack(env, i, j, nth[i], now),
                None => {
                    // без задачи — за своими (`GetSupportPos`)
                    if matches!(self.squads[i].order, Order::Attack { .. }) {
                        self.order_halt(i);
                    }
                    if !holds
                        && self.squads[i].enemy.is_none()
                        && let Some(p) = self.support_pos(i, &front)
                    {
                        self.squads[i].home = p;
                    }
                }
            }
        }
    }

    /// Место за своими (`x:6967f0`, `6a9800`): по прямой к ближайшему своему отряду с задачей клетками 256 px,
    /// до первой, где уже есть враг ([`SUPPORT`] от него); пришли — 256 px.
    fn support_pos(&self, i: usize, front: &[usize]) -> Option<P> {
        let s = &self.squads[i];
        let &k = front
            .iter()
            .min_by_key(|&&k| (self.squads[k].pos.dist(s.pos), k))?;
        let to = self.squads[k].pos;
        let (l, dir) = (s.pos.dist(to), (to - s.pos).unit()?);
        let foe = |p: P| {
            self.squads
                .iter()
                .any(|x| x.side != s.side && x.targetable() && x.pos.dist(p) < SUPPORT)
        };
        let mut best = None;
        let mut d = 256 * PX;
        while d <= l - 256 * PX {
            let p = s.pos + dir.along(d);
            if foe(p) {
                break;
            }
            best = Some(self.clamp(p));
            d += 256 * PX;
        }
        best
    }

    /// Цель за чужим строем (`x:6a7e80`, `6aab40`): в 200…1500 px на прямой к ней (шаг 100) другой вражеский
    /// отряд ближе 300 px и ближе самой цели.
    fn screened(&self, i: usize, j: usize) -> bool {
        let (a, b) = (self.squads[i].pos, self.squads[j].pos);
        let l = a.dist(b);
        if !(200 * PX..=1500 * PX).contains(&l) {
            return false;
        }
        let Some(dir) = (b - a).unit() else {
            return false;
        };
        (0..=l / (100 * PX)).any(|k| {
            let p = a + dir.along(k * 100 * PX);
            let own = p.dist(b);
            self.squads.iter().enumerate().any(|(k, s)| {
                k != j && s.side == self.squads[j].side && s.targetable() && {
                    let d = s.pos.dist(p);
                    d <= 300 * PX && d < own
                }
            })
        })
    }

    /// Через сколько отряд дойдёт до врага нынешним ходом, мс (`x:629070`); стоит — 0.
    fn arrival(&self, bt: &BattleTables, i: usize, now: u64) -> i64 {
        let s = &self.squads[i];
        let Order::Attack { squad } = s.order else {
            return 0;
        };
        if s.moved_ms == 0 || now.saturating_sub(s.moved_ms) > 1000 {
            return 0;
        }
        self.march_ms(bt, i, squad as usize)
    }

    fn march_ms(&self, bt: &BattleTables, i: usize, j: usize) -> i64 {
        let u = bt.rt(self.squads[i].unit);
        let v = match self.squads[i].gait {
            GAIT_WALK => u.walk,
            _ => u.run,
        };
        self.squads[i].pos.dist(self.squads[j].pos) / v.max(1)
    }

    /// «Hold ...» (`x:694bb0`, `694960`): быстрый отряд (бег ≥ 100) ждёт медленных, идущих на врага не дальше
    /// 1000 px от его цели, если пришёл бы раньше них: путь × 4/3 < их путь − 5 с (стрелки 10 с).
    fn waits_for_slow(&self, bt: &BattleTables, i: usize, j: usize, now: u64) -> bool {
        let u = bt.rt(self.squads[i].unit);
        let mine = self.march_ms(bt, i, j);
        if u.run < 100 || mine <= 15_000 {
            return false;
        }
        let first = (0..self.squads.len())
            .filter(|&k| {
                let s = &self.squads[k];
                k != i
                    && s.side == self.squads[i].side
                    && s.status.active()
                    && !s.engine
                    && bt.rt(s.unit).run < 100
            })
            .filter(|&k| match self.squads[k].order {
                Order::Attack { squad } => {
                    let e = self.squads[squad as usize].pos;
                    e.dist(self.squads[j].pos) <= 1000 * PX
                }
                _ => false,
            })
            .map(|k| self.arrival(bt, k, now))
            .min();
        let spare = if u.ranged { 10_000 } else { 5000 };
        first.is_some_and(|t| t >= spare && mine * 4 / 3 < t - spare)
    }

    fn ai_attack(&mut self, env: &RtEnv, i: usize, j: usize, nth: usize, now: u64) {
        let bt = env.bt;
        let u = bt.rt(self.squads[i].unit);
        let gap = self.gap(i, j);
        // ждёт один раз и недолго: стоящий отряд пути не имеет, и на следующем круге идёт (в VM — около 3 с)
        if self.squads[i].held_ms == 0 && self.waits_for_slow(bt, i, j, now) {
            self.squads[i].held_ms = now;
        }
        let held = self.squads[i].held_ms;
        if held > 0 && now < held + 3000 {
            if self.squads[i].order != Order::None {
                self.order_halt(i);
            }
            return;
        }
        let same = self.squads[i].order == Order::Attack { squad: j as u16 };
        let fresh = !same || self.squads[i].status == Status::Idle;
        // натиск: до контакта меньше 15 с нынешним ходом (`x:629070`), выносливость > 749, не стрелок; в VM пехота
        // срывается с 470 px, конница — с 650
        let charge = !u.ranged
            && self.squads[i].stamina > 749
            && gap < (u.walk * 15).min(650) * PX
            && self.squads[i].gait != GAIT_CHARGE
            && now.saturating_sub(self.squads[i].contact_ms) > 5000;
        if fresh || charge {
            self.order_attack(bt, i, j, charge);
        }
        // обход: фланг стоящей цели, вторым и дальше
        let still = now.saturating_sub(self.squads[j].moved_ms) > 1000;
        if fresh && !u.ranged && nth >= 1 && still && gap > 300 * PX && gap < 1500 * PX && u.mounted
        {
            let t = &self.squads[j];
            let k = if (self.squads[i].pos - t.pos).dot(t.face.right()) >= 0 {
                1
            } else {
                -1
            };
            let side = t.face.right().along(k * 400 * PX);
            let p = self.clamp(t.pos + side);
            if self.sees(i, p) {
                self.squads[i].detour = Some(p);
            }
        }
    }
}

/// Куда можно прийти, чтобы быть у `to`, из области `zone`: сама точка, у дома — ближайшее место, у стены —
/// место внутри города. `None` — туда не пройти.
fn goal(n: &Nav, to: P, who: Pass, zone: u16, inner: bool) -> Option<P> {
    match n.zone(to, who) {
        z if z == zone && z != 0 => return Some(to),
        0 => {}
        _ => return None,
    }
    let p = n.near(to, who, 0, n.on_wall(to).then_some(inner))?;
    (n.zone(p, who) == zone).then_some(p)
}

enum Hit {
    Free,
    /// Свой боец: обойти.
    Own,
    /// Боец другого своего отряда уступает.
    Push(u32),
    Stop,
}

/// Поворот стороны листа `a` к `b` на один шаг (45°).
fn turn8(a: u8, b: u8) -> u8 {
    match (b as i32 - a as i32).rem_euclid(8) {
        0 => a,
        1..=4 => (a + 1) % 8,
        _ => (a + 7) % 8,
    }
}

/// Четверть вокруг отряда, откуда идёт удар (`x:690c90`): 0 — фронт, 1 — тыл, 2 — лево, 3 — право.
pub fn quarter(from: P, face: P) -> u8 {
    let f = from.dot(face);
    let r = from.dot(face.right());
    if f.abs() >= r.abs() {
        if f >= 0 { 0 } else { 1 }
    } else if r < 0 {
        2
    } else {
        3
    }
}

/// Множитель стороны: фланг × 1,1, тыл × 1,2.
pub fn quarter_pct(from: P, face: P) -> i64 {
    match quarter(from, face) {
        0 => 100,
        1 => 120,
        _ => 110,
    }
}
