//! Realtime-бой Q28 в мире: мост между движком [`super::battle_rt`] и боем Q15 ([`super::battle::Fight`]).
//!
//! Realtime идёт только в бою, который игрок ведёт сам (`LeadChoice::Lead`, флаг `REALTIME_LEAD`): отряды
//! `Fight::fighters` встают на поле ([`RtBattle`], номер отряда = номер бойца `fighters`), каждые 100 мс — тик
//! движка вместо раундов, раз в секунду — поправки (мораль, навыки), стена и ворота Q17, сверка с армиями.
//! Потери, бегство, судьба маршала и исход идут обычной дорогой Q15: `write_back`, `marshal_falls`,
//! `fight_finish`. Описание — `docs/BATTLE-RT.md`.

use super::army::{ArmyId, Battle, BattleId, BattleKind, Fate, Side, Terrain};
use super::army_world::ArmyError;
use super::battle::{
    Density, FState, Fight, FormKind, Formation, LeadChoice, MoraleKind, Note, Src, TimedMod,
    other, side_index,
};
use super::battle_nav::{Castle, PIECE, PieceKind, bare, castle, tents};
use super::battle_rt::{
    DIR, FORM_LINE, FORM_SQUARE, FORM_WEDGE, NewSquad, Opening, OpeningKind, P, PX, Projectile,
    RtBattle, RtEnv, SPACING_STEP, SquadCtx, Status, TICK_MS, Wall,
};
use super::rng::{SimRng, Stream};
use super::tables::SimTables;
use super::world::SimWorld;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Отрядов в ряду расстановки и просвет между ними (`x:55a910`).
const ROW: usize = 6;
const GAP: i64 = 64 * PX;
/// Ближе этого, px, к чужому отряду подмогу не ставят.
const PLACE_FREE: i64 = 300;
/// Исход решён — бой закрывается через столько (`x:57f610`).
const CLOSE_MS: u64 = 5000;
/// Штурм: атакующие строятся в стольких px от стены, машины — ближе (осада уже идёт).
const ASSAULT_FROM: i64 = 1400;
const ENGINES_FROM: i64 = 700;
/// Переправа (`river crossing 2`, 8192 px): берег по y — севернее суша, южнее до края вода; центры армий в
/// стольких px от него.
const RIVER_SHORE: i64 = 5300;
const RIVER_FROM: i64 = 1000;
/// Лестницы у стены через столько (VM, `siege-idle-1`: 45-я секунда записи, а начата она на 13,5-й секунде боя), мс.
const LADDER_MS: u64 = 58_000;
/// Таран бьёт ворота не дальше этого от них.
const RAM_REACH: i64 = 200;
/// Пехота рубит ворота не дальше этого от стены.
const GATE_REACH: i64 = 300;

/// Карта-шаблон боя (`Maps/Templates/*/map/map.ini`, `web/prepare_battle_maps.py`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct BattleMap {
    pub name: String,
    /// Имя файлов карты в `web/assets/battle/maps/`.
    pub slug: String,
    /// Тип: `open field`, `camp attack`, …
    pub kind: String,
    pub arg: String,
    pub region: String,
    pub climate: String,
    pub level: i64,
    /// Сторона поля, px.
    pub size: i64,
    /// Есть ли рисованная карта.
    pub drawn: bool,
}

#[derive(serde::Deserialize)]
struct BattleMaps {
    maps: Vec<BattleMap>,
    /// Провинция → `palms` / `desert`.
    climate: BTreeMap<String, String>,
}

fn battle_maps_file() -> &'static BattleMaps {
    static V: OnceLock<BattleMaps> = OnceLock::new();
    V.get_or_init(|| {
        serde_json::from_str(include_str!("../../web/assets/data/battle_maps.json"))
            .expect("battle_maps.json")
    })
}

/// Все шаблоны карт боя.
pub fn battle_maps() -> &'static [BattleMap] {
    &battle_maps_file().maps
}

/// Выбор карты (`x:5d57d0`): тип, регион и климат провинции точно; не нашлось — карты без региона и климата;
/// дальше случайная. `size` — отрядов в лагере (у `camp attack,N` берём ближайший N), у города — его уровень
/// (`castle assault`: ближайший `level`; климат города не смотрят).
/// Регион провинции в наших данных один (`castle_w`), поэтому «арабской» считаем провинцию с климатом
/// `palms` / `desert` — у таких карт оригинала `region = arabic`.
pub fn pick_map(
    kind: BattleKind,
    province: &str,
    size: i64,
    rng: &mut SimRng,
) -> &'static BattleMap {
    let f = battle_maps_file();
    let want = match kind {
        BattleKind::CampAssault => "camp attack",
        BattleKind::FortifiedCampAssault => "fortified camp attack",
        BattleKind::RiverCross => "river crossing",
        BattleKind::TownAssault => "castle assault",
        _ => "open field",
    };
    let climate = f.climate.get(province).map_or("", String::as_str);
    let region = if climate.is_empty() { "" } else { "arabic" };
    let town = kind == BattleKind::TownAssault;
    let climate = if town { "" } else { climate };
    let of = |region: &str, climate: &str| -> Vec<&'static BattleMap> {
        f.maps
            .iter()
            .filter(|m| m.drawn && m.kind == want && m.region == region && m.climate == climate)
            .collect()
    };
    let mut list = of(region, climate);
    if list.is_empty() {
        list = of("", "");
    }
    let off = |m: &BattleMap| {
        let n = if town {
            m.level
        } else {
            m.arg.parse().unwrap_or(size)
        };
        (n - size).abs()
    };
    let best = list.iter().map(|m| off(m)).min().unwrap_or(0);
    list.retain(|m| off(m) == best);
    list[rng.below(list.len() as u64) as usize]
}

/// Приказ игрока отряду (боевой вид).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtOrder {
    /// К точке (px поля), лицом туда-то; бегом.
    Move {
        to: P,
        face: Option<P>,
        run: bool,
    },
    /// Бить отряд врага; `run` — натиск.
    Attack {
        target: usize,
        run: bool,
    },
    Halt,
    Form(FormKind),
    /// Widen (+) / Narrow (−), шагов по 8 px.
    Spacing(i32),
    /// Разворот на 45°·k.
    Wheel(i32),
    StandGround(bool),
    HoldFire(bool),
    /// К своей палатке за стрелами (лагерь).
    Reload,
}

pub fn form_code(k: FormKind) -> u8 {
    match k {
        FormKind::Square => FORM_SQUARE,
        FormKind::Line => FORM_LINE,
        FormKind::Wedge => FORM_WEDGE,
    }
}

fn form_kind(code: u8) -> FormKind {
    match code {
        FORM_LINE => FormKind::Line,
        FORM_WEDGE => FormKind::Wedge,
        _ => FormKind::Square,
    }
}

impl SimWorld {
    /// Realtime-бой `bid`, если он идёт.
    pub fn rt_battle(&self, bid: BattleId) -> Option<&RtBattle> {
        self.combat.fights.get(&bid)?.rt.as_deref()
    }

    /// Ведёт ли этот бой realtime-движок: игрок ответил «Веду сам», бой не морской и не гонка осады.
    fn rt_wanted(&self, b: &Battle) -> bool {
        self.combat.rules.realtime_lead
            && self.combat.lead.get(&b.id) == Some(&LeadChoice::Lead)
            && !b.kind.auto_only()
            && b.siege.is_none()
    }

    /// Бой идёт (или пойдёт с ближайшего шага) realtime-движком — для вида.
    pub fn rt_leads(&self, bid: BattleId) -> bool {
        self.combat.fights.get(&bid).is_some_and(|f| {
            f.rt.is_some()
                || (f.round == 0
                    && self
                        .armies
                        .battles
                        .get(&bid)
                        .is_some_and(|b| self.rt_wanted(b)))
        })
    }

    /// Собрать поле боя сразу, не дожидаясь шага ядра: вид открывает расстановку и на паузе.
    pub fn rt_begin(&mut self, t: &SimTables, bid: BattleId) {
        let idle = self
            .combat
            .fights
            .get(&bid)
            .is_some_and(|f| f.rt.is_none() && !f.deployed);
        if idle && self.rt_leads(bid) {
            self.rt_step(t, bid);
        }
    }

    /// Шаг realtime-боя (100 мс). `false` — бой идёт раундами Q15.
    pub(crate) fn rt_step(&mut self, t: &SimTables, bid: BattleId) -> bool {
        let Some(b) = self.armies.battles.get(&bid).cloned() else {
            return false;
        };
        let Some(f) = self.combat.fights.get(&bid) else {
            return false;
        };
        // раунды уже шли — бой остаётся на них
        if f.rt.is_none() && (f.round > 0 || !self.rt_wanted(&b)) {
            return false;
        }
        let fresh = f.rt.is_none();
        if fresh && b.kind == BattleKind::TownAssault && !self.sieges.works.contains_key(&bid) {
            self.siege_open(t, bid);
        }
        let mut f = self.combat.fights.remove(&bid).unwrap();
        if fresh {
            f.rt = Some(Box::new(self.rt_open(&b, &f)));
        }
        let second = f.rt.as_ref().unwrap().tick.is_multiple_of(10);
        if fresh || second {
            self.fight_sync(t, &b, &mut f);
            self.rt_sync(t, &b, &mut f);
        }
        if !f.deployed {
            self.rt_mirror(t, &mut f);
            self.combat.fights.insert(bid, f);
            return true;
        }
        let rt = f.rt.as_mut().unwrap();
        rt.step(&RtEnv {
            bt: &t.battle,
            seed: self.seed,
            battle: bid,
            forest: b.terrain == Terrain::Forest,
            height: match b.terrain {
                Terrain::Hills => self.combat.rules.hill_height,
                Terrain::Mountains => self.combat.rules.mountain_height,
                _ => 0,
            },
        });
        let (tick, rt_now) = (rt.tick, rt.now());
        self.rt_mirror(t, &mut f);
        self.rt_marshals(t, &b, &mut f);
        let mut left = Vec::new();
        if tick.is_multiple_of(10) {
            f.round += 1;
            left = Self::rt_left(&f);
        }
        f.next_ms = self.armies.time_ms + TICK_MS;
        self.write_back(&b, &f);

        // исход: на стороне некому драться
        let winner = match (f.stands(Side::Attacker), f.stands(Side::Defender)) {
            (true, true) => None,
            (true, false) => Some(Side::Attacker),
            _ => Some(Side::Defender),
        };
        let rt = f.rt.as_mut().unwrap();
        match (rt.ended, winner) {
            (None, Some(w)) => rt.ended = Some((w, rt_now + CLOSE_MS)),
            // подошло подкрепление — бой продолжается
            (Some(_), None) => rt.ended = None,
            _ => {}
        }
        if let Some((w, at)) = rt.ended {
            if rt_now >= at {
                self.combat.fights.insert(bid, f);
                self.fight_finish(t, bid, w);
                return true;
            }
            self.combat.fights.insert(bid, f);
            return true;
        }
        self.combat.fights.insert(bid, f);
        if tick.is_multiple_of(10) {
            // Q17: машины по стене, таран и пехота по воротам, башни по машинам
            self.siege_assault_round(t, bid);
        }
        for a in left {
            self.stand_to_leave(bid, a);
        }
        true
    }

    // -----------------------------------------------------------------------------------------
    // поле и расстановка
    // -----------------------------------------------------------------------------------------

    fn rt_walls(&self, b: &Battle) -> bool {
        b.kind == BattleKind::TownAssault
            && !self.siege_sally(b.id)
            && self
                .sieges
                .works
                .get(&b.id)
                .is_some_and(|w| w.walls != super::siege::WallLevel::None)
    }

    fn rt_open(&self, b: &Battle, f: &Fight) -> RtBattle {
        let province = self.provinces.iter().find(|p| p.id == b.province);
        let squads = f.fighters.iter().filter(|x| x.side == Side::Defender);
        // вылазка — бой в поле перед стенами
        let (kind, size) = match b.kind {
            BattleKind::TownAssault if self.siege_sally(b.id) => (BattleKind::OpenField, 0),
            BattleKind::TownAssault => (b.kind, province.map_or(1, |p| p.town.level as i64)),
            k => (k, squads.count() as i64),
        };
        let map = pick_map(
            kind,
            province.map_or("", |p| p.key.as_str()),
            size,
            &mut SimRng::stream(self.seed, Stream::BattleMap, b.id as u64),
        );
        let mut rt = RtBattle::new(map.size);
        rt.calm = super::battle_rt::CALM_TICKS;
        rt.map = map.slug.clone();
        rt.diamond = true;
        if b.kind == BattleKind::RiverCross {
            // атакующий выходит из реки на северный берег
            rt.axis = P::new(0, -super::battle_rt::DIR);
            rt.nav_sync();
        }
        if matches!(
            b.kind,
            BattleKind::TownAssault
                | BattleKind::CampAssault
                | BattleKind::FortifiedCampAssault
                | BattleKind::RiverCross
        ) && !self.siege_sally(b.id)
        {
            rt.defends = Some(Side::Defender);
        }
        rt
    }

    /// Центр расстановки стороны.
    fn rt_base(rt: &RtBattle, b: &Battle, side: Side) -> P {
        let (w, h) = (rt.size.x, rt.size.y);
        if b.kind == BattleKind::RiverCross {
            return match side {
                // `x:566690`: одна сторона на ⅔ (берег), другая идёт из реки от угла «размер − 100»; у нас
                // (Q15) реку переходит атакующий, и стоит он ближе угла — там ему хватает ширины ромба
                Side::Attacker => P::new(w / 2, (RIVER_SHORE + RIVER_FROM) * PX),
                Side::Defender => P::new(w / 2, (RIVER_SHORE - RIVER_FROM) * PX),
            };
        }
        if let Some(c) = castle(&rt.map) {
            let gate = c.gate_piece();
            return match side {
                Side::Attacker => P::new(c.west() - ASSAULT_FROM * PX, (h / 2 + gate.pos.y) / 2),
                // площадь за воротами: на трети пути к цитадели
                Side::Defender => {
                    let d = c.center - gate.pos;
                    P::new(gate.pos.x + d.x / 3, gate.pos.y + d.y / 3)
                }
            };
        }
        match side {
            // кому не хватило палатки — посреди лагеря
            Side::Defender if !tents(&rt.map).is_empty() => P::new(w / 2, h / 2),
            Side::Attacker => P::new(w / 4, h / 2),
            Side::Defender => P::new(w * 3 / 4, h / 2),
        }
    }

    /// Сверить поле с бойцами `fighters`: новые отряды — на места, поправки — всем, стена — по Q17.
    fn rt_sync(&self, t: &SimTables, b: &Battle, f: &mut Fight) {
        let mut rt = f.rt.take().unwrap();
        let bt = &t.battle;
        self.rt_wall(t, b, &mut rt);
        rt.nav_sync();
        let ctx: Vec<SquadCtx> = (0..f.fighters.len())
            .map(|i| self.rt_ctx(t, b, f, i))
            .collect();
        for (s, c) in rt.squads.iter_mut().zip(&ctx) {
            s.ctx = *c;
        }
        let from = rt.squads.len();
        for (i, x) in f.fighters.iter().enumerate().skip(from) {
            let owner = match x.src.army() {
                Some(a) => f.army(a).and_then(|a| a.kingdom),
                None => b.defender_kingdom,
            };
            let army = x.src.army().and_then(|a| f.army(a));
            let guard = matches!(x.src, Src::Guard(_));
            let axis = rt.axis;
            let face = match x.side {
                Side::Attacker => axis,
                Side::Defender => P::default() - axis,
            };
            let pos = Self::rt_base(&rt, b, x.side);
            rt.add_squad(
                bt,
                NewSquad {
                    side: x.side,
                    unit: x.unit,
                    level: x.level,
                    men: x.men,
                    army: x.src.army(),
                    player: owner.is_some() && owner == self.player,
                    guard,
                    king: guard && army.is_some_and(|a| a.king),
                    prince: guard && army.is_some_and(|a| a.prince),
                    tower: matches!(x.src, Src::Tower(_)),
                    engine: matches!(x.src, Src::Engine(..)),
                    pos,
                    face,
                    ctx: ctx[i],
                },
            );
        }
        for side in [Side::Attacker, Side::Defender] {
            let new: Vec<usize> = (from..f.fighters.len())
                .filter(|&i| f.fighters[i].side == side)
                .collect();
            if from == 0 {
                Self::rt_place(t, b, f, &mut rt, side, &new, None);
                continue;
            }
            // подмога: каждая армия — со своей стороны
            let mut armies: Vec<_> = new.iter().map(|&i| f.fighters[i].src.army()).collect();
            armies.dedup();
            for a in armies {
                let ids: Vec<usize> = (new.iter().copied())
                    .filter(|&i| f.fighters[i].src.army() == a)
                    .collect();
                let late = self.rt_approach(b, &rt, side, a);
                Self::rt_place(t, b, f, &mut rt, side, &ids, Some(late));
            }
        }
        if from < rt.squads.len() {
            // кого поставили на воду — те уже на плотах (`x:69da20` → `x:69b3e0`)
            rt.ferry(bt);
        }
        f.rt = Some(rt);
    }

    /// Откуда на поле выходит подмога (`x:5684b0` запоминает, `x:566690` ставит): направление от армии к бою на карте
    /// мира. У exe поле лежит как карта мира, у нас нападающие всегда слева — угол берём от их оси «нападающий →
    /// защитник». Город, переправа, лагерь и бой, где стороны на карте в одной точке, — своя сторона поля.
    fn rt_approach(&self, b: &Battle, rt: &RtBattle, side: Side, army: Option<ArmyId>) -> P {
        let home = match side {
            Side::Attacker => rt.axis,
            Side::Defender => P::default() - rt.axis,
        };
        let open = b.kind != BattleKind::RiverCross
            && castle(&rt.map).is_none()
            && (side == Side::Attacker || tents(&rt.map).is_empty());
        let at = |a: Option<ArmyId>| {
            let pos = self.armies.get(a?)?.pos;
            Some(P::new(pos[0], pos[1]))
        };
        let dir = || {
            let first = |l: &[ArmyId]| at(l.iter().copied().find(|&x| Some(x) != army));
            let (a, d) = (first(&b.attackers)?, first(&b.defenders)?);
            let axis = (d - a).unit()?;
            let mid = P::new((a.x + d.x) / 2, (a.y + d.y) / 2);
            let v = (mid - at(army)?).unit()?;
            let (cos, sin) = (v.dot(axis) / DIR, v.dot(axis.right()) / DIR);
            (rt.axis.along(cos) + rt.axis.right().along(sin)).unit()
        };
        open.then(dir).flatten().unwrap_or(home)
    }

    /// Расставить новые отряды стороны рядами по `battle_pos` (`x:55a910`): пехота и конница, стрелки,
    /// машины, маршал; гарнизон — вдоль стены, башни — на ней.
    fn rt_place(
        t: &SimTables,
        b: &Battle,
        f: &Fight,
        rt: &mut RtBattle,
        side: Side,
        ids: &[usize],
        late: Option<P>,
    ) {
        let bt = &t.battle;
        let mut base = Self::rt_base(rt, b, side);
        let home = match side {
            Side::Attacker => rt.axis,
            Side::Defender => P::default() - rt.axis,
        };
        let fwd = late.unwrap_or(home);
        // на карте с замком сторона защитника вся внутри, подмога тоже: `x:566690` не различает, стоит ли армия с
        // начала боя (`x:559ea0`: идёт бой, на карте замок, держава — обороняющаяся) (Q38)
        let inside = side == Side::Defender && castle(&rt.map).is_some();
        if late.is_some() && !inside {
            // подмога — в четверти поля от середины, со стороны подхода (`x:566690`); место занято — ближе к краю
            // (`x:611d80` ищет ближнее свободное)
            if fwd != home {
                base = P::new(rt.size.x / 2, rt.size.y / 2) - fwd.along(rt.size.x / 4);
            }
            for _ in 0..4 {
                let taken = (rt.squads.iter().enumerate()).any(|(i, s)| {
                    !ids.contains(&i) && s.targetable() && s.pos.dist(base) < PLACE_FREE * PX
                });
                if !taken {
                    break;
                }
                base = base - fwd.along(rt.size.x / 32);
            }
        }
        let right = fwd.right();
        let (mut rows, mut walls, mut towers) = (Vec::new(), Vec::new(), Vec::new());
        for &i in ids {
            match f.fighters[i].src {
                Src::Tower(_) => towers.push(i),
                Src::Garrison(..) | Src::TownGuard if rt.wall.is_some() => walls.push(i),
                // армия обороняет город вместе с гарнизоном; маршал — в глубине
                Src::Squad(..) if rt.wall.is_some() && inside => walls.push(i),
                Src::Engine(..) if rt.wall.is_some() && side == Side::Attacker => {
                    let w = rt.wall.as_ref().unwrap();
                    let (gate, out) = (w.gate, w.gate_out);
                    let n = i as i64 % 7 - 3;
                    let to = P::new(gate.x - ENGINES_FROM * PX, base.y + n * 200 * PX);
                    rt.place(bt, i, to, Some(fwd));
                    if t.army.def(f.fighters[i].unit).id == "battering ram" {
                        // таран катят к воротам
                        rt.order_move(bt, i, gate + out.along(90 * PX), None, false);
                    }
                }
                _ => rows.push(i),
            }
        }
        // лагерь застали врасплох (`x:566690`): отряд за отрядом — в свободную палатку, ближнюю к середине
        if side == Side::Defender {
            let free = |rt: &RtBattle, p: P| rt.squads.iter().all(|s| s.tent != Some(p));
            rows.sort_by_key(|&i| (!rt.squads[i].guard, i));
            rows.retain(|&i| {
                let s = &rt.squads[i];
                let guard = s.guard;
                let tent = tents(&rt.map)
                    .iter()
                    .find(|x| (x.noble || !guard) && free(rt, x.pos))
                    .filter(|_| !s.engine);
                if let Some(x) = tent {
                    rt.camp(bt, i, x.pos, fwd);
                }
                tent.is_none()
            });
        }
        // ряды
        rows.sort_by_key(|&i| (bt.rt(f.fighters[i].unit).battle_pos, i));
        let mut depth = 0;
        let mut at = 0;
        while at < rows.len() {
            let pos = bt.rt(f.fighters[rows[at]].unit).battle_pos;
            let n = rows[at..]
                .iter()
                .take(ROW)
                .take_while(|&&i| bt.rt(f.fighters[i].unit).battle_pos == pos)
                .count();
            let row = &rows[at..at + n];
            at += n;
            let size = |i: usize| rt_extent(rt, i);
            let width: i64 = row.iter().map(|&i| size(i).0).sum::<i64>() + GAP * (n as i64 - 1);
            let deep = row.iter().map(|&i| size(i).1).max().unwrap_or(0);
            let spots: Vec<(usize, P)> = {
                let mut x = -width / 2;
                row.iter()
                    .map(|&i| {
                        let w = size(i).0;
                        let p = base + right.along(x + w / 2) - fwd.along(depth);
                        x += w + GAP;
                        (i, p)
                    })
                    .collect()
            };
            for (i, p) in spots {
                rt.place(bt, i, p, Some(fwd));
            }
            depth += deep + GAP;
        }
        let city = castle(&rt.map);
        // оборона города (`x:566690`): стрелки, за ними пехота — на башнях и стене, конница — в городе
        if let Some(c) = city {
            walls.sort_by_key(|&i| (!bt.rt(f.fighters[i].unit).ranged, i));
            let mut spots = c.breaches.iter().map(|b| b[1]).collect::<Vec<_>>();
            spots.insert(0, c.gate);
            let mut k = ids.iter().min().map_or(0, |&i| i % spots.len());
            for &i in &walls {
                if !bt.rt(f.fighters[i].unit).mounted
                    && rt.wall.is_some()
                    && let Some(n) = wall_post(rt, c, i)
                {
                    let p = &c.pieces[n];
                    let out = p.out().unit().or_else(|| (p.pos - c.center).unit());
                    rt.set_post(bt, i, p.pos, out.unwrap_or(fwd));
                    continue;
                }
                let p = &c.pieces[spots[k % spots.len()]];
                k += 1;
                let back = P::default() - p.out();
                rt.place(bt, i, p.pos + back.along(260 * PX), Some(p.out()));
            }
        }
        for (k, &i) in towers.iter().enumerate() {
            let p = match city.filter(|_| rt.wall.is_some()) {
                Some(c) => {
                    // катапульты — на площадках, баллисты — на башнях; по одной на место
                    let stone = bt.rt(f.fighters[i].unit).projectile == Projectile::Stone;
                    let mut at = c.towers(stone);
                    at.extend(c.towers(!stone));
                    let busy = |p: P| rt.squads.iter().any(|s| s.tower && s.pos == p);
                    at.into_iter()
                        .map(|n| c.pieces[n].pos)
                        .find(|&p| !busy(p))
                        .unwrap_or(base)
                }
                None => {
                    let k = k as i64;
                    let y = ((k / 2 + 1) * 220 - 40) * if k % 2 == 0 { -1 } else { 1 } * PX;
                    base + fwd.along(200 * PX) + right.along(y)
                }
            };
            let s = &mut rt.squads[i];
            s.pos = p;
            let first = s.first as usize;
            rt.men[first].pos = p;
        }
    }

    /// Стена и проходы по работам осады Q17.
    fn rt_wall(&self, t: &SimTables, b: &Battle, rt: &mut RtBattle) {
        let Some(c) = castle(&rt.map).filter(|_| self.rt_walls(b)) else {
            rt.wall = None;
            return;
        };
        let w = &self.sieges.works[&b.id];
        let gate = c.gate_piece();
        let mut openings = Vec::new();
        if w.gate_down() {
            openings.push(Opening {
                pos: gate.pos,
                out: gate.out(),
                half: 40 * PX,
                kind: OpeningKind::Gate,
            });
        }
        let seg = |i: usize| &c.pieces[c.breaches[i % c.breaches.len()][1]];
        for (i, &h) in w.segments.iter().enumerate() {
            if h <= 0 {
                openings.push(Opening {
                    pos: seg(i).pos,
                    out: seg(i).out(),
                    half: 72 * PX,
                    kind: OpeningKind::Breach,
                });
            }
        }
        // лестницы однажды поставлены — стоят
        let set = rt.wall.as_ref().is_some_and(|w| w.scaled());
        let carried = self.siege_engines_of(t, b.id, "ladderman") > 0;
        let spots = if set || carried {
            ladder_spots(&rt.map, c)
        } else {
            Vec::new()
        };
        let ladders = spots.iter().map(|&n| (c.pieces[n].pos, c.pieces[n].out()));
        let ladders = ladders.collect();
        if set || rt.now() >= LADDER_MS {
            for n in spots {
                let p = &c.pieces[n];
                openings.push(Opening {
                    pos: p.pos,
                    out: p.out(),
                    half: 12 * PX,
                    kind: OpeningKind::Ladder,
                });
            }
        }
        let bombard = (!w.open())
            .then(|| w.target_segment())
            .flatten()
            .map(|i| seg(i).pos);
        rt.wall = Some(Wall {
            gate: gate.pos,
            gate_out: gate.out(),
            openings,
            bombard,
            ladders,
        });
    }

    /// Поправки отряда: мораль без потерь и перевеса, события всей стороны, навыки маршала.
    fn rt_ctx(&self, t: &SimTables, b: &Battle, f: &Fight, i: usize) -> SquadCtx {
        let x = &f.fighters[i];
        let now = self.armies.time_ms;
        let mut morale = self.morale_standing(t, b, f, i) + self.morale_chief(t, f, x.side);
        let mut sums = std::collections::BTreeMap::<MoraleKind, i64>::new();
        for m in &f.mods {
            if m.side == x.side && m.until_ms > now && m.army.is_none() {
                *sums.entry(m.kind).or_default() += m.value;
            }
        }
        for (k, sum) in sums {
            morale += t.battle.ev(k).capped(sum);
        }
        let mut c = SquadCtx {
            morale,
            ..Default::default()
        };
        if let Some(id) = x.src.army()
            && let Some(fa) = f.army(id)
        {
            let e = self.edge(id);
            c.attack_pct = e.bonuses().attack_pct_in(self.battle_ctx(b, f, fa));
            if let Some(a) = self.armies.get(id) {
                c.attack_pct += a.attack_pct;
            }
            if matches!(x.src, Src::Guard(_)) {
                c.attack_pct += e.guard_attack_pct;
            }
            c.ranged_pct = e.ranged_damage_pct;
            c.arrows_pct = e.arrows_pct;
        }
        // множители сторон по типу боя (`x:574030`)
        c.kind_pct = match (b.kind, x.side) {
            (BattleKind::CampAssault, Side::Attacker) => 50,
            // оборона ×3/2: доля нападающего — ⅔
            (BattleKind::FortifiedCampAssault, Side::Attacker) => -33,
            _ => 0,
        };
        // бьём по великой державе — слабее: слагаемое её обороны
        let guard = self.side_guard_pct(t, b, other(x.side));
        c.kind_pct = (100 + c.kind_pct) * 100 / (100 + guard) - 100;
        c
    }

    // -----------------------------------------------------------------------------------------
    // поле → бой Q15
    // -----------------------------------------------------------------------------------------

    /// Числа отрядов поля — в бойцов боя: люди, мораль, убитые, состояние, построение.
    fn rt_mirror(&self, t: &SimTables, f: &mut Fight) {
        let lv = t.battle.levels;
        let rt = f.rt.take().unwrap();
        let mut kills = [0u32; 2];
        for (x, s) in f.fighters.iter_mut().zip(&rt.squads) {
            x.men = s.alive;
            x.kills = s.kills;
            x.kill_xp = s.kill_xp;
            kills[side_index(x.side)] += s.kills;
            if !s.tower {
                x.morale = s.morale.clamp(lv.min, lv.max);
            }
            let base = t.battle.rt(s.unit).spacing;
            x.formation = Formation {
                kind: form_kind(s.form),
                density: match s.spacing.cmp(&base) {
                    std::cmp::Ordering::Less => Density::Narrow,
                    std::cmp::Ordering::Equal => Density::Normal,
                    std::cmp::Ordering::Greater => Density::Wide,
                },
                facing: super::battle_rt::dir8(s.face),
                stand_ground: s.stand,
                hold_fire: s.hold,
            };
            if x.state != FState::Fighting {
                continue;
            }
            let (side, unit) = (x.side, x.unit);
            match s.status {
                Status::Dead => {
                    x.state = FState::Dead;
                    f.notes.push((f.round, Note::Destroyed { side, unit }));
                }
                Status::Surrendered => {
                    x.state = FState::Surrendered;
                    f.notes.push((f.round, Note::Surrendered { side, unit }));
                }
                Status::Gone => {
                    x.state = FState::Fled;
                    f.notes.push((f.round, Note::Fled { side, unit }));
                }
                _ => {}
            }
        }
        f.kills = kills;
        f.rt = Some(rt);
    }

    /// Гвардия перебита или сдалась — маршал пал (`marshal_falls`), его армия бежит с поля.
    fn rt_marshals(&self, t: &SimTables, b: &Battle, f: &mut Fight) {
        let now = self.armies.time_ms;
        for ai in 0..f.armies.len() {
            let a = f.armies[ai].clone();
            if a.marshal.is_none() || a.fallen {
                continue;
            }
            let Some(gi) = f.fighters.iter().position(|x| x.src == Src::Guard(a.army)) else {
                continue;
            };
            let fate = match f.fighters[gi].state {
                FState::Dead => {
                    let mut rng = SimRng::stream(
                        self.seed,
                        Stream::BattleRt,
                        (b.id as u64) << 32 | 0xf000_0000 | a.army as u64,
                    );
                    // убийство рыцаря / принца / короля — по своей цене
                    let rt = f.rt.as_mut().unwrap();
                    let xp = &t.battle.xp;
                    if let Some(by) = rt.squads[gi].last_by
                        && rt.squads[by as usize].side != a.side
                    {
                        rt.squads[by as usize].kill_xp += if a.king {
                            xp.king
                        } else if a.prince {
                            xp.prince
                        } else {
                            xp.noble
                        };
                    }
                    if rng.chance_pct(self.combat.rules.capture_pct) {
                        Fate::Captured
                    } else {
                        Fate::Killed
                    }
                }
                FState::Surrendered => Fate::Captured,
                FState::Fled => Fate::Survives,
                _ => continue,
            };
            self.marshal_falls(t, f, ai, fate, now);
            f.rt.as_mut().unwrap().army_leaves(a.army);
        }
    }

    /// Армия уходит с поля: её отряды бегут к своему краю, свои теряют дух, враг воодушевлён.
    fn rt_leave(&self, t: &SimTables, f: &mut Fight, army: ArmyId) {
        let Some(side) = f.army(army).map(|a| a.side) else {
            return;
        };
        let now = self.armies.time_ms;
        let mut any = false;
        for x in &mut f.fighters {
            if x.src.army() == Some(army) && x.state == FState::Fighting {
                x.state = FState::Left;
                any = true;
            }
        }
        if !any {
            return;
        }
        for (kind, s) in [
            (MoraleKind::RetreatFriend, side),
            (MoraleKind::RetreatEnemy, other(side)),
        ] {
            let e = t.battle.ev(kind);
            f.mods.push(TimedMod {
                kind,
                side: s,
                army: None,
                value: e.value(),
                until_ms: now + e.time_ms,
            });
        }
        f.notes.push((f.round, Note::Retreated { side, army }));
        f.rt.as_mut().unwrap().army_leaves(army);
    }

    /// Армии, которые ушли с поля целиком (их пора вывести из боя).
    fn rt_left(f: &Fight) -> Vec<ArmyId> {
        let rt = f.rt.as_ref().unwrap();
        f.armies
            .iter()
            .filter(|a| {
                let mut mine = f
                    .fighters
                    .iter()
                    .zip(&rt.squads)
                    .filter(|(x, _)| x.src.army() == Some(a.army))
                    .peekable();
                // ушла по приказу, а не пала вместе с маршалом (та остаётся до конца боя)
                !a.fallen
                    && mine.peek().is_some()
                    && mine.clone().any(|(x, _)| x.state == FState::Left)
                    && mine.all(|(_, s)| !s.status.on_field())
            })
            .map(|a| a.army)
            .collect()
    }

    // -----------------------------------------------------------------------------------------
    // приказы игрока
    // -----------------------------------------------------------------------------------------

    /// «Отступить» в realtime-бою: `Some` — приказ принят движком.
    pub(crate) fn rt_retreat(
        &mut self,
        t: &SimTables,
        bid: BattleId,
        army: ArmyId,
    ) -> Option<Result<(), ArmyError>> {
        let mut f = self.combat.fights.remove(&bid)?;
        let ok = f.rt.is_some() && f.army(army).is_some();
        if ok {
            self.rt_leave(t, &mut f, army);
        }
        self.combat.fights.insert(bid, f);
        ok.then_some(Ok(()))
    }

    /// Приказ отрядам игрока. До начала боя `Move` сразу ставит отряд на место (расстановка).
    /// Возвращает, сколько отрядов его приняли.
    pub fn rt_order(
        &mut self,
        t: &SimTables,
        bid: BattleId,
        squads: &[usize],
        order: RtOrder,
    ) -> usize {
        let bt = &t.battle;
        let Some(f) = self.combat.fights.get_mut(&bid) else {
            return 0;
        };
        let deployed = f.deployed;
        let Some(rt) = f.rt.as_mut() else { return 0 };
        let ids: Vec<usize> = squads
            .iter()
            .copied()
            .filter(|&i| {
                rt.squads.get(i).is_some_and(|s| {
                    s.player
                        && !s.tower
                        && s.alive > 0
                        && s.status.active()
                        && s.status != Status::Retreating
                })
            })
            .collect();
        if ids.is_empty() {
            return 0;
        }
        let mut done = ids.len();
        match order {
            RtOrder::Move { to, face, run } => {
                let spots = rt_group_spots(rt, bt, &ids, to, face);
                for (i, p) in spots {
                    if deployed {
                        rt.order_move(bt, i, p, face, run);
                    } else if rt_deploy_ok(rt, i, p) {
                        rt.place(bt, i, p, face);
                    } else {
                        done -= 1;
                    }
                }
            }
            RtOrder::Attack { target, run } => {
                for &i in &ids {
                    rt.order_attack(bt, i, target, run);
                }
            }
            RtOrder::Halt => ids.iter().for_each(|&i| rt.order_halt(i)),
            RtOrder::Form(k) => ids.iter().for_each(|&i| rt.set_form(bt, i, form_code(k))),
            RtOrder::Spacing(n) => ids
                .iter()
                .for_each(|&i| rt.set_spacing(bt, i, n * SPACING_STEP)),
            RtOrder::Wheel(k) => ids.iter().for_each(|&i| rt.wheel(bt, i, k)),
            RtOrder::StandGround(on) => ids.iter().for_each(|&i| {
                rt.squads[i].stand = on;
                rt.squads[i].enemy = None;
            }),
            RtOrder::HoldFire(on) => ids.iter().for_each(|&i| rt.squads[i].hold = on),
            RtOrder::Reload => done = ids.iter().filter(|&&i| rt.order_reload(i)).count(),
        }
        done
    }
}

/// Сколько лестниц ставят: по одной на лестничника (`SQUAD SIZE` 8), вплотную, через кусок стены (VM: шесть
/// подряд и две рядом).
const LADDERS: usize = 8;

/// Лестницы — у кусков прямой стены, ближних к воротам, в стороне от главного пролома.
pub(crate) fn ladder_spots(slug: &str, c: &Castle) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for &n in &c.front {
        let p = c.pieces[n].pos;
        let far = |q: usize, d: i64| c.pieces[q].pos.dist(p) >= d * PIECE * PX;
        // с обеих сторон — стена: у башни лестницу не поставить
        let run = c.front.iter().filter(|&&q| !far(q, 2) && q != n).count() == 2;
        if run && bare(slug, &c.pieces[n]) && c.breaches[..1].iter().all(|b| far(b[1], 3)) {
            out.push(n);
        }
        if out.len() == LADDERS {
            break;
        }
    }
    out
}

/// Кусок, на который встаёт пеший отряд обороны (`x:55f2c0`): меньше очков — лучше, при равных — ближе к
/// врагу. Свой на том же ярусе в 400 px — 2 очка, в 200 px — ещё 4. Ярусов два: верх башни или ворот и стена.
fn wall_post(rt: &RtBattle, c: &Castle, i: usize) -> Option<usize> {
    let nav = rt.ground()?;
    let high = |k: PieceKind| {
        matches!(
            k,
            PieceKind::RoundTower | PieceKind::Tower | PieceKind::Gate
        )
    };
    let own: Vec<(P, bool)> = rt
        .squads
        .iter()
        .enumerate()
        .filter(|&(j, s)| j != i && s.side == Side::Defender && s.up && s.alive > 0)
        .map(|(_, s)| {
            let at = c.pieces.iter().min_by_key(|p| p.pos.dist(s.pos));
            (s.pos, at.is_some_and(|p| high(p.kind)))
        })
        .collect();
    let foes = || rt.squads.iter().filter(|s| s.side == Side::Attacker);
    (0..c.pieces.len())
        .filter(|&n| nav.deck(c.pieces[n].pos))
        .min_by_key(|&n| {
            let p = &c.pieces[n];
            let near = |r: i64| {
                own.iter()
                    .any(|&(q, h)| h == high(p.kind) && q.dist(p.pos) <= r * PX)
            };
            let score = near(400) as i64 * 2 + near(200) as i64 * 4;
            let foe = foes().map(|s| s.pos.dist(p.pos)).min().unwrap_or(0);
            (score, foe, n)
        })
}

/// Ширина и глубина строя отряда, тысячные px.
fn rt_extent(rt: &RtBattle, i: usize) -> (i64, i64) {
    let s = &rt.squads[i];
    let span = |f: fn(&(i32, i32)) -> i32| {
        let lo = s.slots.iter().map(f).min().unwrap_or(0);
        let hi = s.slots.iter().map(f).max().unwrap_or(0);
        (hi - lo) as i64 + s.spacing as i64 * PX
    };
    (span(|p| p.0), span(|p| p.1))
}

/// Расстановка до боя: только своя половина (до стены — с запасом, до реки — свой берег).
fn rt_deploy_ok(rt: &RtBattle, i: usize, p: P) -> bool {
    let s = &rt.squads[i];
    if s.camped {
        return false;
    }
    if rt.ground().is_some_and(|n| !n.landings.is_empty()) {
        return match s.side {
            Side::Attacker => p.y > (RIVER_SHORE + 500) * PX && rt.in_water(p),
            Side::Defender => p.y < (RIVER_SHORE + 500) * PX && !rt.in_water(p),
        };
    }
    if let (Some(c), Some(n)) = (castle(&rt.map), rt.ground()) {
        return match s.side {
            Side::Attacker => p.x < c.west() - 500 * PX,
            Side::Defender if rt.wall.is_some() => n.inside(p) || n.deck(p),
            Side::Defender => p.x > c.west(),
        };
    }
    let mid = rt.size.x / 2;
    match s.side {
        Side::Attacker => p.x < mid - 500 * PX,
        Side::Defender if !tents(&rt.map).is_empty() => p.x > mid - 200 * PX,
        Side::Defender => p.x > mid + 500 * PX,
    }
}

/// Места группы отрядов у точки: без разворота — сохраняя взаимное расположение, с разворотом — рядами
/// поперёк `face` (по 6, стрелки за пехотой), как при расстановке.
fn rt_group_spots(
    rt: &RtBattle,
    bt: &super::battle::BattleTables,
    ids: &[usize],
    to: P,
    face: Option<P>,
) -> Vec<(usize, P)> {
    if ids.len() == 1 {
        return vec![(ids[0], to)];
    }
    let n = ids.len() as i64;
    let mid = ids.iter().fold(P::default(), |a, &i| a + rt.squads[i].pos);
    let mid = P::new(mid.x / n, mid.y / n);
    let Some(face) = face.and_then(P::unit) else {
        return ids
            .iter()
            .map(|&i| (i, to + rt.squads[i].pos - mid))
            .collect();
    };
    let right = face.right();
    let mut order: Vec<usize> = ids.to_vec();
    order.sort_by_key(|&i| {
        let s = &rt.squads[i];
        (bt.rt(s.unit).battle_pos, s.pos.dot(right), i)
    });
    let mut out = Vec::new();
    let mut depth = 0;
    for row in order.chunk_by(|&a, &b| {
        bt.rt(rt.squads[a].unit).battle_pos == bt.rt(rt.squads[b].unit).battle_pos
    }) {
        for row in row.chunks(ROW) {
            let ext: Vec<(i64, i64)> = row.iter().map(|&i| rt_extent(rt, i)).collect();
            let width = ext.iter().map(|e| e.0).sum::<i64>() + GAP * (row.len() as i64 - 1);
            let mut x = -width / 2;
            for (&i, e) in row.iter().zip(&ext) {
                out.push((i, to + right.along(x + e.0 / 2) - face.along(depth)));
                x += e.0 + GAP;
            }
            depth += ext.iter().map(|e| e.1).max().unwrap_or(0) + GAP;
        }
    }
    out
}

/// Пехота у ворот: рубит ли отряд `i` ворота (realtime — только дойдя до стены).
pub(crate) fn rt_at_gate(rt: &RtBattle, i: usize) -> bool {
    match (&rt.wall, rt.squads.get(i)) {
        (Some(w), Some(s)) => {
            s.status.active() && s.pos.dist(w.gate) <= GATE_REACH * PX + s.radius()
        }
        _ => false,
    }
}

/// Таран дошёл до ворот.
pub(crate) fn rt_rams_ready(rt: &RtBattle) -> bool {
    rt.wall.as_ref().is_some_and(|w| {
        rt.squads
            .iter()
            .any(|s| s.engine && s.alive > 0 && s.pos.dist(w.gate) <= RAM_REACH * PX)
    })
}
