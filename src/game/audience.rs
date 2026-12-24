//! Аудиенция у правителя (`message_audience.in2`, дерево разговора — `Defs/Misc/conv_layout.in2`, речь —
//! `Texts/diplomacy/conv_*.ini`, `ai accept|decline *.ini`) и свиток его предложения
//! (`message_diploffer.in2`, `ai offer *.in2`) с печатью-значком слева на экране. Письма — угрозы, похвалы, вести
//! о войне и разрыве (`message_diplnotify.in2`, `ai negative|positive message|action *.in2`) — тем же значком.
//!
//! Правила меню сняты с 1.05 (Москва, кадры `62`–`67`, `137`…): недоступное — серое, чего ступень
//! договоров ещё не открыла — нет вовсе; у сюзерена вместо «Объявить войну» — «Провозгласить
//! независимость»; на войне — только «Мирный договор» и «Завершить аудиенцию».

use bevy::prelude::*;

use crate::view::Place;
use super::court::KnightTablesRes;
use super::diplomacy::DiploUi;
use super::family::FamilyTablesRes;
use super::load::{GameData, Session};
use super::orig::{
    BLACK, Canvas, Hit, OrigArt, OrigDraw, OrigTexts, Surface, Tip, TipOut, WHITE, expand, hit_at,
    plain, rgb, spawn_panel, upper_first,
};
use super::parts::Names;
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, Fonts};
use super::ui::{OpenWindows, UiPointer, WinKind, Z_WINDOW};
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::data::world::Period;
use crate::sim::diplomacy::*;
use crate::sim::diplomacy_world::Reply;
use crate::sim::family::MemberId;
use crate::sim::{SimTables, SimWorld};

/// `wndrectwh = -1,-1,540,400` — по центру экрана.
const WIN: IRect = IRect::new(242, 184, 540, 400);
/// `wndrectwh = -1,150,446,474`.
const OFFER: IRect = IRect::new(289, 150, 446, 474);
/// Значок сообщения у левого края: нижний, следующие — выше.
const ICON: IRect = IRect::new(-2, 481, 76, 52);

const INK: Color = rgb(70, 42, 5);
const RUST: Color = rgb(105, 37, 30);
const RUST_HOT: Color = rgb(135, 67, 60);
const RED: Color = rgb(156, 12, 8);
const GREY: Color = rgb(128, 118, 104);
const TITLE_SHADOW: Color = rgb(60, 44, 44);
const FONT: &str = "adv_13";

/// Строк и держав в списке.
const LINE_H: i32 = 25;
const REALM_H: i32 = 32;
const SLOT_H: i32 = 44;

/// Место в разговоре.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Page {
    #[default]
    Main,
    Offer,
    Gift,
    Demand,
    Gold(bool),
    Land(bool),
    Break,
    Attack,
    UseAlliance,
    Peace,
    /// Лист условий: `claim` — требования, `slot` — какое место заполняется и чем.
    Deal {
        claim: bool,
        slot: Option<(u8, SlotPage)>,
    },
    WedWho,
    WedWhom(MemberId),
    Ok,
    AskMore(Proposal, PeaceItem),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum SlotPage {
    Kinds,
    Gold,
    Land,
    Break,
    Attack,
}

/// Чем подставить `<PARAM>` и `<MAR>`.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Param {
    #[default]
    None,
    Kingdom(usize),
    Land(ProvinceId),
    Gold(i64),
    Pair(MemberId, MemberId),
}

/// Состояние разговора.
#[derive(Resource, Default, Debug)]
struct Talk {
    with: Option<usize>,
    page: Page,
    text: String,
    picked: Option<usize>,
    first: usize,
    deal: PeaceDeal,
    seed: usize,
    tone: Tone,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Go(Page),
    Pick(usize),
    Scroll(i32),
    Propose(Proposal, Param),
    Pay(Proposal, PeaceItem),
    Refuse,
    BreakAll,
    War,
    Independence,
    Grant,
    Clear(u8),
    Put(PeaceItem),
    Bye,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum OfferAct {
    Answer(bool),
    Audience,
    Close,
}

/// Строка игрока: `&` перед буквицей.
struct Line {
    label: String,
    act: Act,
    on: bool,
}

/// Строка списка держав и земель.
struct Row {
    shield: usize,
    name: String,
    act: Act,
}

#[derive(Resource, Default)]
struct Hits {
    talk: Vec<Hit<Act>>,
    offer: Vec<Hit<OfferAct>>,
}

/// Развёрнутый свиток.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Scroll {
    /// От кого и что предлагают.
    Offer(usize, Proposal),
    Letter(Letter),
}

/// Свиток, пришедший раньше прочих.
fn next_scroll(w: &SimWorld) -> Option<Scroll> {
    let d = &w.diplomacy;
    let offer = d.offers.first();
    match d.letters.first() {
        Some(l) if offer.is_none_or(|o| l.at_ms + OFFER_TTL_MS < o.until_ms) => {
            Some(Scroll::Letter(*l))
        }
        _ => offer.map(|o| Scroll::Offer(o.from, o.proposal)),
    }
}

fn scrolls(w: &SimWorld) -> usize {
    w.diplomacy.offers.len() + w.diplomacy.letters.len()
}

#[derive(Resource, Default)]
struct OfferUi {
    shown: Option<Scroll>,
    /// Курсор над значком, не закрытым окнами.
    icon: bool,
}

#[derive(Component)]
struct TalkRoot;
#[derive(Component)]
struct OfferRoot;
#[derive(Component)]
struct IconRoot;

pub struct AudiencePlugin;

impl Plugin for AudiencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Talk>()
            .init_resource::<Hits>()
            .init_resource::<OfferUi>()
            .add_systems(Startup, spawn)
            .add_systems(
                Update,
                icon_pointer
                    .after(super::ui::update_pointer)
                    .before(super::ui::hotkeys),
            )
            .add_systems(
                Update,
                (
                    (talk_input, offer_input)
                        .chain()
                        .after(super::ui::ui_clicks)
                        .before(OrigDraw),
                    (draw_talk, draw_offer, draw_icon).in_set(OrigDraw),
                ),
            );
    }
}

fn spawn(mut commands: Commands) {
    let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32 + 4.0;
    spawn_panel(&mut commands, WinKind::Diplomacy, WIN, z, TalkRoot);
    spawn_panel(&mut commands, WinKind::Offer, OFFER, z + 2.0, OfferRoot);
    commands.spawn((
        IconRoot,
        super::screen::At(Place::BottomLeft),
        Surface::default(),
        Transform::from_translation(
            crate::view::virtual_to_world(Vec2::new(ICON.x as f32, ICON.y as f32))
                .extend(super::hud::Z_HUD),
        ),
        Visibility::Inherited,
    ));
}

// ---------------------------------------------------------------------------------------------
// речь
// ---------------------------------------------------------------------------------------------

/// Всё, из чего строятся реплики: `me` — игрок, `k` — собеседник.
struct Cx<'a> {
    w: &'a SimWorld,
    t: &'a SimTables,
    kt: &'a KnightTablesRes,
    n: Names<'a>,
    texts: &'a OrigTexts,
    me: usize,
    k: usize,
    tone: Tone,
    /// О чём письмо: `<OTHER_…>`, `<REALM>`.
    why: Option<PlayerDeed>,
}

impl Cx<'_> {
    /// Тон собеседника: `conv_strong`, `conv_weak` или `conv_normal`.
    fn tone(&self) -> &'static str {
        self.tone.key()
    }

    fn king(&self, k: usize, case: &str) -> String {
        self.w.kingdoms[k]
            .court
            .family
            .king
            .as_ref()
            .map_or_else(String::new, |m| self.kt.name(&m.name, case))
    }

    fn member(&self, k: usize, m: MemberId, case: &str) -> String {
        let f = &self.w.kingdoms[k].court.family;
        f.king
            .iter()
            .chain(&f.children)
            .find(|x| x.id == m)
            .map_or_else(String::new, |x| self.kt.name(&x.name, case))
    }

    fn tag(&self, p: Param, name: &str, case: &str) -> Option<String> {
        let (case, cap) = match case {
            "" => ("base", false),
            "cap" => ("base", true),
            c => (c, false),
        };
        let who = |s: &str| match s {
            "PLR" => Some(self.me),
            "AI" => Some(self.k),
            "OTHER" => self.why?.about,
            _ => None,
        };
        let s = match name.split_once('_') {
            Some((a, "TITLE")) => self.n.king_title(who(a)?, case),
            Some((a, "NAME")) => self.king(who(a)?, case),
            Some((a, "KINGDOM")) => self.n.kingdom(who(a)?, case),
            _ => match (name, p) {
                ("REALM", _) => self.n.realm(self.why?.place?, case),
                ("EUROPE_TITLE", _) => self.texts.one("knights;ultimate emperor"),
                ("PARAM", Param::Kingdom(x)) => self.n.kingdom(x, case),
                ("PARAM", Param::Land(x)) => self.n.realm(x, case),
                ("PARAM", Param::Gold(g)) => g.to_string(),
                ("PARAM", Param::Pair(a, _)) => self.member(self.me, a, case),
                ("MAR", Param::Pair(_, b)) => self.member(self.k, b, case),
                _ => return None,
            },
        };
        Some(if cap { upper_first(&s) } else { s })
    }

    /// Вариант строки, все теги которого есть чем заполнить.
    fn say(&self, key: &str, p: Param, seed: usize) -> Option<String> {
        let all = self.texts.all(key);
        (0..all.len()).find_map(|i| {
            let s = expand(&all[(seed + i) % all.len()], seed / 3, |n, c| self.tag(p, n, c));
            (!s.contains('<')).then_some(s)
        })
    }

    /// Реплика разговора с запасом в `conv_normal`.
    fn conv(&self, key: &str, p: Param, seed: usize) -> String {
        self.say(&format!("conv_{};{key}", self.tone()), p, seed)
            .or_else(|| self.say(&format!("conv_normal;{key}"), p, seed))
            .unwrap_or_default()
    }

    /// Пункт меню: `&` остаётся — это буквица.
    fn label(&self, key: &str, p: Param) -> String {
        let raw = self.texts.one(&format!("conv_normal;{key}"));
        let body = raw.trim_start_matches('&');
        let s = expand(body, 0, |n, c| self.tag(p, n, c));
        if raw.starts_with('&') { format!("&{s}") } else { s }
    }

    /// Ответ на предложение: сперва с причиной из недавних дел держав, потом без неё.
    fn answer(&self, yes: bool, code: &str, p: Param, seed: usize) -> String {
        let table = if yes { "accept" } else { "decline" };
        let mut reasons = self.reasons(yes);
        reasons.push("no_reason");
        for tone in [self.tone(), "normal"] {
            for r in &reasons {
                for c in [code, "default"] {
                    if let Some(s) = self.say(&format!("ai {table} {tone};{c}/{r}"), p, seed) {
                        return s;
                    }
                }
            }
        }
        String::new()
    }

    /// Дела между державами, свежие первыми, языком ключей `ai accept|decline`.
    fn reasons(&self, yes: bool) -> Vec<&'static str> {
        let mut v = Vec::new();
        for r in self.w.diplomacy.rumors.iter().rev() {
            let key = if (r.a, r.b) == (self.me, self.k) {
                match r.kind {
                    RumorKind::Gift if yes => "grateful_gold_tribute",
                    RumorKind::Province if yes => "grateful_land_tribute",
                    RumorKind::JoinWar if yes => "kept_alliance",
                    RumorKind::War if !yes => "declared_war",
                    RumorKind::BreakTrade if !yes => "broken_trade",
                    RumorKind::BreakNap if !yes => "broken_nonaggression",
                    RumorKind::BreakAlliance if !yes => "broken_alliance",
                    RumorKind::Dishonor if !yes => "not_kept_alliance",
                    RumorKind::Captured if !yes => "castle_captured",
                    _ => continue,
                }
            } else {
                continue;
            };
            if !v.contains(&key) {
                v.push(key);
            }
        }
        v
    }
}

/// Код предложения в таблицах речи.
fn code(p: &Proposal) -> &'static str {
    match p {
        Proposal::Trade => "trd",
        Proposal::NonAggression => "nap",
        Proposal::Alliance => "all",
        Proposal::Gift(Gift::Gold(_)) => "otg",
        Proposal::Gift(Gift::Province(_)) => "otl",
        Proposal::Demand(Gift::Gold(_)) => "dtg",
        Proposal::Demand(Gift::Province(_)) => "dtl",
        Proposal::BreakWith(_) => "dbr",
        Proposal::AttackOn(_) => "dat",
        Proposal::CallToArms(_) => "daa",
        Proposal::Marriage | Proposal::Wedding(..) => "mar",
        Proposal::Peace(_) => "pce",
        Proposal::Passage => "default",
    }
}

fn param(w: &SimWorld, t: &SimTables, from: usize, to: usize, p: &Proposal) -> Param {
    match *p {
        Proposal::Gift(Gift::Gold(i)) => Param::Gold(w.gift_cost(t, from, i)),
        Proposal::Demand(Gift::Gold(i)) => Param::Gold(w.gift_cost(t, to, i)),
        Proposal::Gift(Gift::Province(x)) | Proposal::Demand(Gift::Province(x)) => Param::Land(x),
        Proposal::BreakWith(x) | Proposal::AttackOn(x) | Proposal::CallToArms(x) => {
            Param::Kingdom(x)
        }
        Proposal::Wedding(a, b) => Param::Pair(a, b),
        _ => Param::None,
    }
}

// ---------------------------------------------------------------------------------------------
// меню
// ---------------------------------------------------------------------------------------------

/// Свободные для брака члены дома `a`, которым есть пара в доме `b`.
fn matches_of(w: &SimWorld, a: usize, b: usize) -> Vec<MemberId> {
    let f = &w.kingdoms[a].court.family;
    f.king
        .iter()
        .chain(&f.children)
        .map(|m| m.id)
        .filter(|&m| w.marriage_candidates(a, m).iter().any(|(o, _)| *o == b))
        .collect()
}

/// Державы, отношения с которыми можно просить разорвать, и на которые — напасть.
fn thirds(cx: &Cx, attack: bool) -> Vec<usize> {
    let near = cx.w.neighbours(cx.k);
    (0..cx.w.kingdoms.len())
        .filter(|&x| {
            let p = if attack {
                Proposal::AttackOn(x)
            } else {
                Proposal::BreakWith(x)
            };
            (!attack || near.contains(&x) || cx.w.at_war(cx.me, x))
                && cx.w.dipl_check(cx.t, cx.me, cx.k, &p).is_ok()
        })
        .collect()
}

fn lands(cx: &Cx, giver: usize, peace: bool) -> Vec<ProvinceId> {
    let k = &cx.w.kingdoms[giver];
    if k.provinces.len() <= 1 {
        return Vec::new();
    }
    k.provinces
        .iter()
        .copied()
        .filter(|&p| peace || k.capital != Some(p))
        .filter(|&p| k.capital != Some(p))
        .collect()
}

/// Список слева и строки игрока справа.
fn menu(cx: &Cx, talk: &Talk) -> (Vec<Row>, Vec<Line>) {
    let (w, t, me, k) = (cx.w, cx.t, cx.me, cx.k);
    let mut rows = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    let put = |v: &mut Vec<Line>, key: &str, p: Param, act: Act, on: bool| {
        v.push(Line {
            label: cx.label(key, p),
            act,
            on,
        });
    };
    let can = |p: &Proposal| w.dipl_check(t, me, k, p).is_ok();
    let ok = |p: Proposal| Act::Propose(p, param(w, t, me, k, &p));
    let realm_rows = |ids: Vec<ProvinceId>, owner: usize, slot: bool| -> Vec<Row> {
        ids.into_iter()
            .enumerate()
            .map(|(i, p)| Row {
                shield: owner,
                name: cx.n.realm(p, "base"),
                act: if slot {
                    Act::Put(PeaceItem::Land(p))
                } else {
                    Act::Pick(i)
                },
            })
            .collect()
    };
    let mut sorry = Act::Go(Page::Main);
    match talk.page {
        Page::Main => {
            let put = |v: &mut Vec<Line>, key, act, on| put(v, key, Param::None, act, on);
            if w.at_war(me, k) {
                put(&mut lines, "peace", Act::Go(Page::Peace), true);
            } else {
                let pact = w.has_trade(me, k) || w.has_nap(me, k) || w.allied(me, k);
                let foes = w
                    .enemies_of(me)
                    .into_iter()
                    .any(|e| can(&Proposal::CallToArms(e)));
                put(&mut lines, "offer", Act::Go(Page::Offer), true);
                put(&mut lines, "demand", Act::Go(Page::Demand), true);
                put(
                    &mut lines,
                    "use alliance",
                    Act::Go(Page::UseAlliance),
                    foes,
                );
                put(&mut lines, "break relations", Act::BreakAll, pact);
                if w.kingdoms[me].suzerain == Some(k) {
                    put(
                        &mut lines,
                        "proclaim independence",
                        Act::Independence,
                        true,
                    );
                } else if w.kingdoms[k].suzerain == Some(me) {
                    put(&mut lines, "grant independence", Act::Grant, true);
                } else {
                    let free = !w.is_vassal(me) && !w.is_vassal(k);
                    put(&mut lines, "declare war", Act::War, free && !pact);
                }
            }
            put(&mut lines, "good bye", Act::Bye, true);
            return (rows, lines);
        }
        Page::Offer => {
            put(&mut lines, "gift", Param::None, Act::Go(Page::Gift), true);
            for (key, p) in [
                ("trade", Proposal::Trade),
                ("nap", Proposal::NonAggression),
                ("alliance", Proposal::Alliance),
            ] {
                if can(&p) {
                    put(&mut lines, key, Param::None, ok(p), true);
                }
            }
            put(&mut lines, "marriage", Param::None, Act::Go(Page::WedWho), true);
        }
        Page::Gift => {
            let land = !lands(cx, me, false).is_empty();
            put(&mut lines, "gold", Param::None, Act::Go(Page::Gold(false)), true);
            put(&mut lines, "land", Param::None, Act::Go(Page::Land(false)), land);
        }
        Page::Demand => {
            let land = !lands(cx, k, false).is_empty();
            put(&mut lines, "gold", Param::None, Act::Go(Page::Gold(true)), true);
            put(&mut lines, "land", Param::None, Act::Go(Page::Land(true)), land);
            for (key, page, attack) in [
                ("breakrelationwith", Page::Break, false),
                ("attack", Page::Attack, true),
            ] {
                let on = !thirds(cx, attack).is_empty();
                put(&mut lines, key, Param::None, Act::Go(page), on);
            }
        }
        Page::Gold(claim) => {
            for i in 0..5 {
                let p = if claim {
                    Proposal::Demand(Gift::Gold(i))
                } else {
                    Proposal::Gift(Gift::Gold(i))
                };
                lines.push(Line {
                    label: w.gift_cost(t, if claim { k } else { me }, i).to_string(),
                    act: ok(p),
                    on: can(&p),
                });
            }
        }
        Page::Land(claim) => {
            let owner = if claim { k } else { me };
            let ids = lands(cx, owner, false);
            let key = if claim {
                "demand_tribute_land"
            } else {
                "offer_tribute_land"
            };
            let sel = talk.picked.and_then(|i| ids.get(i).copied());
            let p = |x| {
                if claim {
                    Proposal::Demand(Gift::Province(x))
                } else {
                    Proposal::Gift(Gift::Province(x))
                }
            };
            lines.push(picked_line(cx, key, sel.map(Param::Land), sel.map(|x| ok(p(x)))));
            rows = realm_rows(ids, owner, false);
        }
        Page::Break | Page::Attack | Page::UseAlliance => {
            let (key, ids): (_, Vec<usize>) = match talk.page {
                Page::Break => ("demand_break_relations", thirds(cx, false)),
                Page::Attack => ("demand_attack", thirds(cx, true)),
                _ => (
                    "demand_attack",
                    w.enemies_of(me)
                        .into_iter()
                        .filter(|&e| can(&Proposal::CallToArms(e)))
                        .collect(),
                ),
            };
            let p = |x| match talk.page {
                Page::Break => Proposal::BreakWith(x),
                Page::Attack => Proposal::AttackOn(x),
                _ => Proposal::CallToArms(x),
            };
            let sel = talk.picked.and_then(|i| ids.get(i).copied());
            lines.push(picked_line(cx, key, sel.map(Param::Kingdom), sel.map(|x| ok(p(x)))));
            rows = ids
                .into_iter()
                .enumerate()
                .map(|(i, x)| Row {
                    shield: x,
                    name: cx.n.kingdom(x, "base"),
                    act: Act::Pick(i),
                })
                .collect();
        }
        Page::Peace => {
            for (key, claim) in [("demand tribute", true), ("offer tribute", false)] {
                put(
                    &mut lines,
                    key,
                    Param::None,
                    Act::Go(Page::Deal { claim, slot: None }),
                    true,
                );
                if claim {
                    let white = ok(Proposal::Peace(PeaceTerms::White));
                    put(&mut lines, "no conditions", Param::None, white, true);
                }
            }
        }
        Page::Deal { claim, slot: None } => {
            let deal = if claim {
                PeaceTerms::Claim(talk.deal)
            } else {
                PeaceTerms::Offer(talk.deal)
            };
            // пустой лист — белый мир
            let p = if talk.deal.items().next().is_none() {
                Proposal::Peace(PeaceTerms::White)
            } else {
                Proposal::Peace(deal)
            };
            put(&mut lines, "propose", Param::None, ok(p), can(&p));
        }
        Page::Deal {
            claim,
            slot: Some((i, page)),
        } => {
            let payer = if claim { k } else { me };
            let go = |p| {
                Act::Go(Page::Deal {
                    claim,
                    slot: Some((i, p)),
                })
            };
            let mut other = talk.deal;
            other.0[i as usize] = None;
            let has = |f: fn(&PeaceItem) -> bool| other.items().any(|x| f(&x));
            match page {
                SlotPage::Kinds => {
                    let gold = !has(|x| matches!(x, PeaceItem::Gold(_)));
                    let free: Vec<_> = lands(cx, payer, true)
                        .into_iter()
                        .filter(|p| !other.items().any(|x| x == PeaceItem::Land(*p)))
                        .collect();
                    let wed = other.items().next().is_some()
                        && !has(|x| *x == PeaceItem::Marriage)
                        && w.wedding_pair(me, k).is_some();
                    let bow = !has(|x| *x == PeaceItem::Vassal)
                        && !w.is_vassal(me)
                        && !w.is_vassal(k)
                        && !w.kingdoms.iter().any(|x| x.suzerain == Some(payer));
                    put(&mut lines, "gold", Param::None, go(SlotPage::Gold), gold);
                    put(&mut lines, "land", Param::None, go(SlotPage::Land), !free.is_empty());
                    put(
                        &mut lines,
                        "princess",
                        Param::None,
                        Act::Put(PeaceItem::Marriage),
                        wed,
                    );
                    put(
                        &mut lines,
                        "vassality",
                        Param::None,
                        Act::Put(PeaceItem::Vassal),
                        bow,
                    );
                    if claim {
                        for (key, page, attack) in [
                            ("breakrelationwith", SlotPage::Break, false),
                            ("attack", SlotPage::Attack, true),
                        ] {
                            let on = !peace_thirds(cx, attack).is_empty();
                            put(&mut lines, key, Param::None, go(page), on);
                        }
                    }
                }
                SlotPage::Gold => {
                    for g in 0..5 {
                        let cost = w.gift_cost(t, payer, g);
                        lines.push(Line {
                            label: cost.to_string(),
                            act: Act::Put(PeaceItem::Gold(g)),
                            on: w.kingdoms[payer].treasury.gold >= cost,
                        });
                    }
                }
                SlotPage::Land => rows = realm_rows(lands(cx, payer, true), payer, true),
                SlotPage::Break | SlotPage::Attack => {
                    let attack = page == SlotPage::Attack;
                    rows = peace_thirds(cx, attack)
                        .into_iter()
                        .map(|x| Row {
                            shield: x,
                            name: cx.n.kingdom(x, "base"),
                            act: Act::Put(if attack {
                                PeaceItem::Attack(x)
                            } else {
                                PeaceItem::BreakWith(x)
                            }),
                        })
                        .collect();
                }
            }
            sorry = Act::Go(Page::Deal { claim, slot: None });
        }
        Page::WedWho | Page::WedWhom(_) => {
            let who = matches!(talk.page, Page::WedWho);
            let (house, ids) = match talk.page {
                Page::WedWhom(a) => (
                    k,
                    w.marriage_candidates(me, a)
                        .into_iter()
                        .filter(|(o, _)| *o == k)
                        .map(|(_, m)| m)
                        .collect(),
                ),
                _ => (me, matches_of(w, me, k)),
            };
            for m in ids {
                let act = match talk.page {
                    Page::WedWhom(a) => ok(Proposal::Wedding(a, m)),
                    _ => Act::Go(Page::WedWhom(m)),
                };
                debug_assert_eq!(who, house == me);
                lines.push(Line {
                    label: cx.member(house, m, "base"),
                    act,
                    on: true,
                });
            }
        }
        Page::Ok => {
            put(&mut lines, "ok", Param::None, Act::Go(Page::Main), true);
            return (rows, lines);
        }
        Page::AskMore(p, tier) => {
            put(&mut lines, "agree", Param::None, Act::Pay(p, tier), true);
            put(&mut lines, "decline", Param::None, Act::Refuse, true);
            return (rows, lines);
        }
    }
    put(&mut lines, "nevermind", Param::None, sorry, true);
    (rows, lines)
}

/// Третьи державы для листа условий.
fn peace_thirds(cx: &Cx, attack: bool) -> Vec<usize> {
    let (w, me, k) = (cx.w, cx.me, cx.k);
    (0..w.kingdoms.len())
        .filter(|&x| x != me && x != k && w.alive(x))
        .filter(|&x| {
            if attack {
                w.at_war(me, x) && !w.at_war(k, x) && !w.is_vassal(x)
            } else {
                w.has_trade(k, x) || w.has_nap(k, x) || w.allied(k, x)
            }
        })
        .collect()
}

/// Строка с выбором из списка: до выбора — серая, с многоточием.
fn picked_line(cx: &Cx, key: &str, p: Option<Param>, act: Option<Act>) -> Line {
    match (p, act) {
        (Some(p), Some(act)) => Line {
            label: cx.label(key, p),
            act,
            on: true,
        },
        _ => {
            let raw = cx.texts.one(&format!("conv_normal;{key}"));
            let head = raw.split('<').next().unwrap_or_default().trim_end();
            Line {
                label: format!("{head} ..."),
                act: Act::Bye,
                on: false,
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// ввод
// ---------------------------------------------------------------------------------------------

/// Прибавка словами: ключ просьбы (`conv_*`), ключ посула (`ai offer *`) и чем их заполнить.
fn add_on(cx: &Cx, payer: usize, x: PeaceItem) -> (&'static str, &'static str, Param) {
    let other = if payer == cx.me { cx.k } else { cx.me };
    match x {
        PeaceItem::Gold(g) => {
            let cost = cx.w.gift_cost(cx.t, payer, g);
            ("askmoregold", "add_otg", Param::Gold(cost))
        }
        PeaceItem::Land(p) => ("askmoreland", "add_otl", Param::Land(p)),
        PeaceItem::Attack(x) => ("askmoreattack", "add_oat", Param::Kingdom(x)),
        PeaceItem::BreakWith(x) => ("askmorebreaktreaties", "add_obr", Param::Kingdom(x)),
        PeaceItem::Marriage => {
            let pair = cx.w.deal_pair(payer, other).map_or(Param::None, |(a, b)| {
                let (a, b) = if payer == cx.me { (a, b) } else { (b, a) };
                Param::Pair(a, b)
            });
            ("askmoremarriage", "add_mar", pair)
        }
        PeaceItem::Trade => ("askmoretrade", "add_trd", Param::None),
        PeaceItem::NonAggression => ("askmorenap", "add_nap", Param::None),
        PeaceItem::Alliance => ("askmorealliance", "add_all", Param::None),
        PeaceItem::Vassal => ("askmorevassal", "add_pce", Param::None),
    }
}

/// Реплика собеседника при переходе на страницу; `None` — прежняя остаётся.
fn page_text(cx: &Cx, page: Page, seed: usize) -> Option<String> {
    let key = match page {
        Page::Main => "greet",
        Page::Offer => "what_you_want_to_offer",
        Page::Gift => "what_tribute_you_offer",
        Page::Demand => "what_you_want",
        Page::UseAlliance => "who_to_attack",
        Page::Deal { claim: true, .. } => "list demands",
        Page::Deal { claim: false, .. } => "list offers",
        Page::WedWho => "who_to_marry",
        Page::WedWhom(_) => "marry_to_whom",
        _ => return None,
    };
    Some(cx.conv(key, Param::None, seed))
}

#[allow(clippy::too_many_arguments)]
fn talk_input(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    hits: Res<Hits>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    data: Option<Res<GameData>>,
    kt: Option<Res<KnightTablesRes>>,
    ft: Option<Res<FamilyTablesRes>>,
    texts: Res<OrigTexts>,
    ui: Res<DiploUi>,
    mut open: ResMut<OpenWindows>,
    mut talk: ResMut<Talk>,
) {
    if !open.is_open(WinKind::Diplomacy) {
        if talk.with.is_some() {
            *talk = Talk {
                seed: talk.seed + 1,
                ..default()
            };
        }
        return;
    }
    let (Some(t), Some(mut world), Some(data), Some(kt)) = (tables, world, data, kt) else {
        return;
    };
    let Some(me) = world.player else { return };
    let Some(k) = ui.target().filter(|&k| k != me && world.alive(k)) else {
        open.close(WinKind::Diplomacy);
        return;
    };
    let act = if talk.with != Some(k) {
        talk.with = Some(k);
        talk.tone = world.dipl_tone(&t, k, me);
        Act::Go(Page::Main)
    } else {
        if !buttons.just_pressed(MouseButton::Left) {
            return;
        }
        let hit = pointer.at(Place::Center).and_then(|v| hit_at(&hits.talk, v));
        let Some(act) = hit.and_then(|h| h.act) else {
            return;
        };
        act
    };
    talk.seed += 1;
    let seed = talk.seed;
    // подтверждённое дело меняет мир до ответа
    let mut done: Option<Result<Reply, DiplError>> = None;
    let mut extra: Option<PeaceItem> = None;
    match act {
        Act::Propose(p, _) => {
            // просит прибавки — мир не трогаем
            if world.dipl_check(&t, me, k, &p).is_ok()
                && let Answer::More(x) = world.dipl_answer(&t, me, k, &p)
            {
                extra = Some(x);
            } else {
                done = Some(world.propose(&t, me, k, p));
            }
        }
        Act::Pay(p, x) => done = Some(world.propose_paid(&t, me, k, p, x)),
        Act::BreakAll => world.break_all(&t, me, k),
        Act::War => done = Some(world.dipl_declare_war(&t, me, k).map(|()| Reply::Accepted)),
        Act::Independence => {
            done = Some(world.claim_independence(&t, me).map(|_| Reply::Accepted));
        }
        Act::Grant => {
            done = Some(
                world
                    .grant_independence(&t, me, k)
                    .map(|()| Reply::Accepted),
            );
        }
        _ => {}
    }
    let w: &SimWorld = &world;
    let cx = Cx {
        w,
        t: &t,
        kt: &kt,
        n: Names {
            data: &data,
            ft: ft.as_ref().map(|f| &f.0),
            w,
        },
        texts: &texts,
        me,
        k,
        tone: talk.tone,
        why: None,
    };
    let go = |talk: &mut Talk, page: Page, text: Option<String>| {
        talk.page = page;
        talk.picked = None;
        talk.first = 0;
        if let Some(s) = text {
            talk.text = s;
        }
    };
    match act {
        Act::Go(Page::WedWho) if matches_of(w, me, k).is_empty() => {
            let s = cx.conv("decline_marriage_imp", Param::None, seed);
            go(&mut talk, Page::Ok, Some(s));
        }
        Act::Go(page) => {
            if matches!(page, Page::Peace) {
                talk.deal = PeaceDeal::default();
            }
            go(&mut talk, page, page_text(&cx, page, seed));
        }
        Act::Pick(i) => talk.picked = Some(i),
        Act::Scroll(d) => talk.first = talk.first.saturating_add_signed(d as isize),
        Act::Propose(p, prm) => {
            if let Some(x) = extra {
                let (key, _, what) = add_on(&cx, me, x);
                let s = cx.conv(key, what, seed);
                go(&mut talk, Page::AskMore(p, x), Some(s));
                return;
            }
            let yes = matches!(done, Some(Ok(Reply::Accepted)));
            info!("аудиенция: {p:?} → {done:?}");
            go(&mut talk, Page::Ok, Some(cx.answer(yes, code(&p), prm, seed)));
        }
        Act::Pay(p, _) => {
            let yes = matches!(done, Some(Ok(_)));
            info!("аудиенция: {p:?} с прибавкой → {done:?}");
            let prm = param(w, &t, me, k, &p);
            go(&mut talk, Page::Ok, Some(cx.answer(yes, code(&p), prm, seed)));
        }
        Act::Refuse | Act::BreakAll | Act::War | Act::Independence | Act::Grant => {
            let s = cx.conv("comment", Param::None, seed);
            go(&mut talk, Page::Ok, Some(s));
        }
        Act::Clear(i) => {
            talk.deal.0[i as usize] = None;
        }
        Act::Put(item) => {
            if let Page::Deal {
                claim,
                slot: Some((i, _)),
            } = talk.page
            {
                talk.deal.0[i as usize] = Some(item);
                talk.page = Page::Deal { claim, slot: None };
                talk.first = 0;
            }
        }
        Act::Bye => open.close(WinKind::Diplomacy),
    }
}

// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

/// Строка справа по правому краю: буквица красная, под курсором — вся.
fn draw_line<A: Copy>(c: &mut Canvas<A>, s: &str, on: bool, r: IRect, act: A) {
    let w = c.fonts.measure(FONT, &plain(s)) as i32;
    let x = r.x + r.w - w;
    let y = r.y + ((r.h as f32 - c.fonts.height(FONT)) / 2.0).round() as i32;
    let hit = IRect::new(x - 2, r.y, w + 4, r.h);
    let base = if !on {
        GREY
    } else if c.hover(hit) {
        RED
    } else {
        BLACK
    };
    let mut at = x;
    let mut put = |c: &mut Canvas<A>, part: &str, color| {
        if !part.is_empty() {
            c.text(part, FONT, color, None, at, y, Align::Left, None);
            at += c.fonts.measure(FONT, part).round() as i32;
        }
    };
    match s.split_once('&') {
        Some((head, tail)) => {
            let n = tail.chars().next().map_or(0, char::len_utf8);
            put(c, head, base);
            put(c, &tail[..n], if on { RED } else { base });
            put(c, &tail[n..], base);
        }
        None => put(c, s, base),
    }
    if on {
        c.hit(hit, Some(act), Tip::default);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_talk(
    mut commands: Commands,
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    open: Res<OpenWindows>,
    art: Option<Res<OrigArt>>,
    texts: Res<OrigTexts>,
    fonts: Option<Res<Fonts>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    ft: Option<Res<FamilyTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    talk: Res<Talk>,
    mut hits: ResMut<Hits>,
    mut root: Single<(Entity, &mut Surface), With<TalkRoot>>,
) {
    hits.talk.clear();
    let Some(k) = talk.with.filter(|_| open.is_open(WinKind::Diplomacy)) else {
        return;
    };
    let (Some(art), Some(fonts), Some(data), Some(session), Some(t), Some(kt), Some(w)) =
        (art, fonts, data, session, tables, kt, world)
    else {
        return;
    };
    let Some(me) = w.player else { return };
    let cx = Cx {
        w: &w,
        t: &t,
        kt: &kt,
        n: Names {
            data: &data,
            ft: ft.as_ref().map(|f| &f.0),
            w: &w,
        },
        texts: &texts,
        me,
        k,
        tone: talk.tone,
        why: None,
    };
    let mut c: Canvas<Act> = Canvas::new(
        &art,
        &fonts,
        (WIN.x, WIN.y),
        pointer.at(Place::Center),
        buttons.pressed(MouseButton::Left),
    );
    let deal = matches!(talk.page, Page::Deal { .. });
    c.image(if deal { "pr/sheet" } else { "aud/sheet" }, 0, 0);
    let title = texts.one("msg;audience_caption");
    c.label(
        title,
        "old_eng_18",
        RUST,
        Some(TITLE_SHADOW),
        IRect::new(0, 24, 540, 40),
    );
    for x in [13, 466] {
        c.shield(&data, session.period, k, true, x, 37);
    }
    c.text(
        talk.text.clone(),
        FONT,
        INK,
        None,
        78,
        68,
        Align::Left,
        Some(390),
    );
    let (rows, lines) = menu(&cx, &talk);
    if let Page::Deal { claim, .. } = talk.page {
        for i in 0..4u8 {
            draw_slot(&mut c, &cx, &data, session.period, claim, talk.deal, i);
        }
    }
    // список: слева, на листе условий — справа над строками
    let (lx, ly, room) = if deal { (329, 185, 4) } else { (39, 188, 5) };
    let first = talk.first.min(rows.len().saturating_sub(room));
    for (i, row) in rows.iter().skip(first).take(room).enumerate() {
        let y = ly + i as i32 * REALM_H;
        c.shield(&data, session.period, row.shield, false, lx, y + 2);
        let w = fonts.measure(FONT, &row.name) as i32;
        let hit = IRect::new(lx, y, 34 + w, REALM_H);
        let on = c.hover(hit) || talk.picked == Some(i + first);
        let r = IRect::new(lx + 30, y, 200, REALM_H);
        let color = if on { RUST_HOT } else { RUST };
        c.left(row.name.clone(), FONT, color, None, r, 0);
        c.hit(hit, Some(row.act), Tip::default);
    }
    if rows.len() > room {
        let (ax, y0, y1) = if deal { (495, 225, 257) } else { (265, 241, 276) };
        for (name, y, d, on) in [
            ("aud/arrow_up", y0, -1, first > 0),
            ("aud/arrow_down", y1, 1, first + room < rows.len()),
        ] {
            if on {
                c.image(name, ax, y);
                c.hit(IRect::new(ax, y, 23, 22), Some(Act::Scroll(d)), Tip::default);
            }
        }
    }
    let top = if deal {
        185 + rows.len().min(room) as i32 * REALM_H
    } else {
        185
    };
    for (i, l) in lines.iter().enumerate() {
        let r = IRect::new(109, top + 1 + i as i32 * LINE_H, 383, LINE_H);
        draw_line(&mut c, &l.label, l.on, r, l.act);
    }
    let (e, s) = &mut *root;
    hits.talk = c.finish(&mut commands, *e, s);
}

/// Место листа условий: значок, надпись, крестик.
fn draw_slot(
    c: &mut Canvas<Act>,
    cx: &Cx,
    data: &GameData,
    period: Period,
    claim: bool,
    deal: PeaceDeal,
    i: u8,
) {
    let y = 172 + i as i32 * SLOT_H;
    c.image(&format!("pr/slot{}", i + 1), 0, y);
    let payer = if claim { cx.k } else { cx.me };
    let key = |a: &str, b: &str| format!("pce_{}", if claim { a } else { b });
    let (key, p) = match deal.0[i as usize] {
        None => ("pce_clr".into(), Param::None),
        Some(PeaceItem::Gold(g)) => {
            c.image("pr/gold", 38, y + 2);
            (key("dtg", "otg"), Param::Gold(cx.w.gift_cost(cx.t, payer, g)))
        }
        Some(PeaceItem::Land(x)) => {
            c.image("pr/realm", 38, y + 2);
            (key("dtl", "otl"), Param::Land(x))
        }
        Some(PeaceItem::Vassal) => {
            c.image("pr/vassal", 38, y + 2);
            (key("dvs", "ovs"), Param::None)
        }
        Some(PeaceItem::Marriage) => {
            c.image("pr/marriage", 72, y + 6);
            ("pce_mar".into(), Param::None)
        }
        Some(PeaceItem::BreakWith(x)) => {
            c.image("pr/break_relations", 23, y + 6);
            c.shield(data, period, x, false, 81, y + 5);
            (key("dbr", "obr"), Param::Kingdom(x))
        }
        Some(PeaceItem::Attack(x)) => {
            c.image("pr/attack", 23, y + 6);
            c.shield(data, period, x, false, 81, y + 5);
            (key("dat", "oat"), Param::Kingdom(x))
        }
        // договоров в листе мира не бывает
        Some(PeaceItem::Trade | PeaceItem::NonAggression | PeaceItem::Alliance) => return,
    };
    let pad = IRect::new(20, y + 2, 268, SLOT_H - 4);
    let color = if c.hover(pad) { RUST_HOT } else { RUST };
    let fh = c.fonts.height(FONT);
    let ty = y + 12 + ((20.0 - fh) / 2.0).round() as i32;
    let s = plain(&cx.label(&key, p));
    c.text(s, FONT, color, None, 20, ty, Align::Right, Some(262));
    let slot = Page::Deal {
        claim,
        slot: Some((i, SlotPage::Kinds)),
    };
    c.hit(pad, Some(Act::Go(slot)), Tip::default);
    let del = IRect::new(290, y + 12, 20, 24);
    c.button("pr/delete", del, 3, false, true, Act::Clear(i), Tip::default);
}

// ---------------------------------------------------------------------------------------------
// предложение державы
// ---------------------------------------------------------------------------------------------

/// Значок «дипломатия» у левого края; печать с числом — когда предложений несколько.
#[allow(clippy::too_many_arguments)]
fn draw_icon(
    mut commands: Commands,
    pointer: Res<UiPointer>,
    open: Res<OpenWindows>,
    art: Option<Res<OrigArt>>,
    fonts: Option<Res<Fonts>>,
    texts: Res<OrigTexts>,
    data: Option<Res<GameData>>,
    ft: Option<Res<FamilyTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    mut tip: ResMut<TipOut>,
    mut root: Single<(Entity, &mut Surface), With<IconRoot>>,
) {
    let (Some(art), Some(fonts), Some(w), Some(data)) = (art, fonts, world, data) else {
        return;
    };
    let mut c: Canvas<()> = Canvas::new(
        &art,
        &fonts,
        (ICON.x, ICON.y),
        pointer.at(Place::BottomLeft),
        false,
    );
    let n = scrolls(&w);
    let shown = usize::from(open.is_open(WinKind::Offer));
    if let Some(next) = next_scroll(&w).filter(|_| n > shown) {
        let many = n - shown > 1;
        let y = if many { ICON.h } else { 0 };
        c.part("msgi/diplomacy", IRect::new(0, y, ICON.w, ICON.h), 0, 0);
        if many {
            let r = IRect::new(50, 28, 20, 20);
            c.label((n - shown).to_string(), "arial_10", WHITE, Some(BLACK), r);
        }
        let names = Names {
            data: &data,
            ft: ft.as_ref().map(|f| &f.0),
            w: &w,
        };
        let (from, title, third) = match next {
            Scroll::Offer(from, p) => {
                let third = match p {
                    Proposal::BreakWith(x) | Proposal::AttackOn(x) | Proposal::CallToArms(x) => {
                        Some(x)
                    }
                    _ => None,
                };
                let title = texts.one(&format!("ai offer normal;title/{}", code(&p)));
                (from, title, third)
            }
            Scroll::Letter(l) => (l.from, letter_title(&texts, &l), None),
        };
        let title = expand(&title, 0, |name, case| {
            let case = if case.is_empty() { "base" } else { case };
            match name {
                "AI_KINGDOM" => Some(names.kingdom(from, case)),
                "PARAM" => third.map(|x| names.kingdom(x, case)),
                _ => None,
            }
        });
        let title = if title.is_empty() {
            names.kingdom(from, "base")
        } else {
            title
        };
        c.hit(IRect::new(0, 0, ICON.w, ICON.h), None, || Tip::new(title, ""));
    }
    if let Some(t) = c.tip.take() {
        tip.0 = Some(t);
    }
    let (e, s) = &mut *root;
    c.finish(&mut commands, *e, s);
}

/// Курсор над значком предложения — карта щелчок не получает.
fn icon_pointer(
    world: Option<Res<SimWorldRes>>,
    mut pointer: ResMut<UiPointer>,
    mut ui: ResMut<OfferUi>,
) {
    let n = world.map_or(0, |w| scrolls(&w));
    let on =
        ui.shown.is_none() && n > 0 && !pointer.over_ui && pointer.over(Place::BottomLeft, ICON);
    ui.icon = on;
    if on {
        pointer.claim(Place::BottomLeft);
    }
}

/// Щелчок по значку и кнопки свитка. На первый отказ держава может добавить прибавку — свиток остаётся; закрытый без
/// ответа — отказ.
#[allow(clippy::too_many_arguments)]
fn offer_input(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    hits: Res<Hits>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<OfferUi>,
    mut diplo: ResMut<DiploUi>,
) {
    let (Some(t), Some(mut w)) = (tables, world) else {
        return;
    };
    let click = buttons.just_pressed(MouseButton::Left);
    let Some(shown) = ui.shown else {
        if ui.icon && click {
            ui.shown = next_scroll(&w);
            open.open(WinKind::Offer);
        }
        return;
    };
    let act = click
        .then(|| pointer.at(Place::Center))
        .flatten()
        .and_then(|v| hit_at(&hits.offer, v))
        .and_then(|h| h.act)
        .filter(|_| open.is_open(WinKind::Offer));
    let closed = !open.is_open(WinKind::Offer);
    let d = &w.diplomacy;
    let done = match shown {
        Scroll::Offer(from, p) => {
            match (d.offers.iter()).position(|o| o.from == from && o.proposal == p) {
                // срок вышел
                None => true,
                Some(i) if closed => {
                    w.ignore_offer(&t, i);
                    true
                }
                Some(i) => match act {
                    Some(OfferAct::Answer(yes)) => {
                        let r = w.answer_offer(&t, i, yes);
                        info!("предложение {shown:?}: {yes} → {r:?}");
                        r != Ok(Reply::Sweetened)
                    }
                    _ => false,
                },
            }
        }
        Scroll::Letter(l) => {
            let gone = !d.letters.contains(&l);
            let done = gone || closed || act.is_some();
            if done {
                w.diplomacy.letters.retain(|x| *x != l);
            }
            if act == Some(OfferAct::Audience) {
                diplo.aim(Some(l.from));
                open.open(WinKind::Diplomacy);
            }
            done
        }
    };
    if done {
        ui.shown = None;
        open.close(WinKind::Offer);
    }
}

/// Таблица письма: `ai negative|positive message|action <тон>`; вторая — о пленных.
fn letter_table(l: &Letter, tone: &str) -> String {
    let mood = if l.kind == LetterKind::Pleased {
        "positive"
    } else {
        "negative"
    };
    let what = if l.done { "action" } else { "message" };
    format!("ai {mood} {what} {tone}")
}

fn letter_title(texts: &OrigTexts, l: &Letter) -> String {
    let table = letter_table(l, "normal");
    let s = texts.one(&format!("{table};title/{}", l.kind.key()));
    if s.is_empty() {
        texts.one(&format!("{table};title/default"))
    } else {
        s
    }
}

/// Письмо державы (`x:5a2e30`): сперва своим тоном и с причиной, потом ровным, потом без причины. О чужом деле
/// говорят строки, где названа третья держава.
fn letter_text(cx: &Cx, l: &Letter, seed: usize) -> String {
    let why = l.why.and_then(|d| d.deed.key());
    let why = why.or(l.poor.then_some("no_trade_profit"));
    for reason in why.into_iter().chain(["no_reason"]) {
        for tone in [l.tone.key(), "normal"] {
            let table = letter_table(l, tone);
            let all = cx.texts.all(&format!("{table};{}/{reason}", l.kind.key()));
            let gossip = |s: &&String| s.contains("<OTHER_");
            let about = l.why.is_some_and(|d| d.about.is_some()) && all.iter().any(|s| gossip(&s));
            let fit: Vec<_> = all.iter().filter(|s| gossip(s) == about).collect();
            let greet = cx
                .say(&format!("{table};greetings"), Param::None, seed)
                .unwrap_or_default();
            for i in 0..fit.len() {
                let s = expand(fit[(seed + i) % fit.len()], seed / 3, |n, c| match n {
                    "GREET" => Some(greet.clone()),
                    _ => cx.tag(Param::None, n, c),
                });
                if !s.contains('<') {
                    return s.replace('@', "\n");
                }
            }
        }
    }
    String::new()
}

/// Условия мира словами: `pce1` … `pce5` из `ai peace offer`.
fn terms(cx: &Cx, p: PeaceTerms) -> Option<(bool, Vec<String>)> {
    let (claim, items): (bool, Vec<PeaceItem>) = match p {
        PeaceTerms::White => return None,
        PeaceTerms::Give(Gift::Gold(g)) => (false, vec![PeaceItem::Gold(g)]),
        PeaceTerms::Give(Gift::Province(x)) => (false, vec![PeaceItem::Land(x)]),
        PeaceTerms::Demand(Gift::Gold(g)) => (true, vec![PeaceItem::Gold(g)]),
        PeaceTerms::Demand(Gift::Province(x)) => (true, vec![PeaceItem::Land(x)]),
        PeaceTerms::Marriage => (false, vec![PeaceItem::Marriage]),
        PeaceTerms::BecomeVassal => (false, vec![PeaceItem::Vassal]),
        PeaceTerms::DemandVassal => (true, vec![PeaceItem::Vassal]),
        PeaceTerms::Offer(d) => (false, d.items().collect()),
        PeaceTerms::Claim(d) => (true, d.items().collect()),
    };
    let payer = if claim { cx.me } else { cx.k };
    let words = items
        .into_iter()
        .map(|i| {
            let (key, p) = match i {
                PeaceItem::Gold(g) => ("btn_otg", Param::Gold(cx.w.gift_cost(cx.t, payer, g))),
                PeaceItem::Land(x) => ("btn_otl", Param::Land(x)),
                PeaceItem::Marriage => ("btn_mar", Param::None),
                PeaceItem::Vassal => ("btn_ovs", Param::None),
                PeaceItem::BreakWith(x) => ("btn_dbr", Param::Kingdom(x)),
                PeaceItem::Attack(x) => ("btn_dat", Param::Kingdom(x)),
                PeaceItem::Trade => ("trade", Param::None),
                PeaceItem::NonAggression => ("nap", Param::None),
                PeaceItem::Alliance => ("alliance", Param::None),
            };
            plain(&cx.label(key, p))
        })
        .collect();
    Some((claim, words))
}

fn offer_text(cx: &Cx, o: &Proposal, extra: Option<PeaceItem>, seed: usize) -> String {
    if let Some(x) = extra {
        let (_, key, what) = add_on(cx, cx.k, x);
        return cx
            .say(&format!("ai offer {};{key}", cx.tone()), what, seed)
            .or_else(|| cx.say(&format!("ai offer normal;{key}"), what, seed))
            .unwrap_or_default()
            .replace('@', "\n");
    }
    // вассальная пара и свадьба ИИ: имена — как у первой подходящей пары
    let prm = match (o, cx.w.wedding_pair(cx.k, cx.me)) {
        (Proposal::Marriage, Some((b, a))) => Param::Pair(a, b),
        _ => param(cx.w, cx.t, cx.k, cx.me, o),
    };
    let greet = cx
        .say(&format!("ai offer {};greet", cx.tone()), prm, seed)
        .or_else(|| cx.say("ai offer normal;greet", prm, seed))
        .unwrap_or_default();
    let fill = |key: &str, words: &[String]| {
        let all = cx.texts.all(key);
        let raw = all.get(seed % all.len().max(1))?;
        Some(expand(raw, seed, |n, c| match n {
            "GREET" => Some(greet.clone()),
            "TERMS" => {
                let list = cx
                    .texts
                    .one(&format!("ai peace offer;pce{}", words.len().min(5)));
                Some(expand(&list, 0, |n, _| {
                    let i: usize = n.strip_prefix("PCE")?.parse().ok()?;
                    words.get(i - 1).cloned()
                }))
            }
            _ => cx.tag(prm, n, c),
        }))
    };
    if let Proposal::Peace(p) = o
        && let Some((claim, words)) = terms(cx, *p)
    {
        let key = if claim { "demand" } else { "offer" };
        return fill(&format!("ai peace offer;{key}"), &words)
            .unwrap_or_default()
            .replace('@', "\n");
    }
    let c = code(o);
    fill(&format!("ai offer {};{c}", cx.tone()), &[])
        .or_else(|| fill(&format!("ai offer normal;{c}"), &[]))
        .unwrap_or_default()
        .replace('@', "\n")
}

#[allow(clippy::too_many_arguments)]
fn draw_offer(
    mut commands: Commands,
    pointer: Res<UiPointer>,
    open: Res<OpenWindows>,
    art: Option<Res<OrigArt>>,
    texts: Res<OrigTexts>,
    fonts: Option<Res<Fonts>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    ft: Option<Res<FamilyTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    ui: Res<OfferUi>,
    mut hits: ResMut<Hits>,
    mut root: Single<(Entity, &mut Surface), With<OfferRoot>>,
) {
    hits.offer.clear();
    let Some(shown) = ui.shown.filter(|_| open.is_open(WinKind::Offer)) else {
        return;
    };
    let (Some(art), Some(fonts), Some(data), Some(session), Some(t), Some(kt), Some(w)) =
        (art, fonts, data, session, tables, kt, world)
    else {
        return;
    };
    let Some(me) = w.player else { return };
    let offer = match shown {
        Scroll::Offer(k, p) => {
            let mut all = w.diplomacy.offers.iter();
            let Some(o) = all.find(|o| o.from == k && o.proposal == p) else {
                return;
            };
            Some(o)
        }
        Scroll::Letter(_) => None,
    };
    let (k, tone, why) = match shown {
        Scroll::Offer(k, _) => (k, offer.map_or(Tone::Normal, |o| o.tone), None),
        Scroll::Letter(l) => (l.from, l.tone, l.why),
    };
    let cx = Cx {
        w: &w,
        t: &t,
        kt: &kt,
        n: Names {
            data: &data,
            ft: ft.as_ref().map(|f| &f.0),
            w: &w,
        },
        texts: &texts,
        me,
        k,
        tone,
        why,
    };
    let mut c: Canvas<OfferAct> =
        Canvas::new(&art, &fonts, (OFFER.x, OFFER.y), pointer.at(Place::Center), false);
    c.image("dipl/back", 0, 0);
    c.label(
        cx.n.kingdom(k, "base"),
        "old_eng_18",
        RUST,
        Some(TITLE_SHADOW),
        IRect::new(0, 24, 446, 40),
    );
    for x in [13, 374] {
        c.shield(&data, session.period, k, true, x, 35);
    }
    if let Some(m) = &w.kingdoms[k].court.family.king {
        c.image(&format!("big/{}", m.portrait), 162, 89);
        c.image("dipl/king_frame", 154, 82);
    }
    for (i, tr) in w.diplomacy.ruler(k).traits().enumerate() {
        let r = IRect::new(20, 141 + 16 * i as i32, 140, 36);
        c.label(texts.one(tr.text_key()), "dipl_pers", RUST, None, r);
    }
    c.image("dipl/relations_small", 299, 158);
    let at = (w.relation(me, k) - REL_MIN) * 85 / (REL_MAX - REL_MIN);
    c.image("dipl/pointer_small", 299 + at - 6, 147);
    let level = w.rel_level(me, k) as usize + 1;
    c.label(
        texts.one(&format!("relations;rel{level}")),
        "dipl_title",
        RUST,
        None,
        IRect::new(271, 160, 140, 36),
    );
    let war = w.at_war(me, k);
    let (name, row) = if war {
        ("dipl/war-peace", 0)
    } else if w.allied(me, k) {
        ("dipl/alliance", 0)
    } else if w.has_nap(me, k) {
        ("dipl/non-aggression", 0)
    } else if w.has_trade(me, k) {
        ("dipl/trade", 0)
    } else {
        ("dipl/war-peace", 40)
    };
    c.part(name, IRect::new(0, row, 50, 40), 312, 191);
    let kin = w.kin(me, k) || w.diplomacy.relations.married(me, k);
    let ring = if kin { 0 } else { 32 };
    c.part("dipl/ring", IRect::new(ring, 0, 32, 32), 76, 200);
    let of = cx.n.kingdom(k, "gen");
    c.label(
        format!("{} {of}", upper_first(&cx.n.king_title(k, "base"))),
        "notices",
        rgb(78, 65, 41),
        None,
        IRect::new(0, 226, 446, 36),
    );
    c.label(
        cx.king(k, "base"),
        "spy_2",
        BLACK,
        None,
        IRect::new(50, 243, 340, 36),
    );
    let text = match (shown, offer) {
        (Scroll::Letter(l), _) => letter_text(&cx, &l, (l.at_ms / 1000) as usize),
        (Scroll::Offer(_, p), Some(o)) => {
            offer_text(&cx, &p, o.extra, (o.until_ms / 1000) as usize)
        }
        _ => return,
    };
    let (at, wide) = match shown {
        Scroll::Offer(..) => ((36, 286), 360),
        Scroll::Letter(_) => ((35, 281), 376),
    };
    let ink = rgb(19, 14, 14);
    c.text(
        text,
        "dipl_title",
        ink,
        None,
        at.0,
        at.1,
        Align::Left,
        Some(wide),
    );
    // кнопка по центру места шириной `room`: `draw_line` ставит от правого края
    let mut button = |key: &str, (x, y): (i32, i32), room: i32, act: OfferAct| {
        let label = texts.one(&format!("diplui;{key}"));
        let w = fonts.measure(FONT, &plain(&label)) as i32;
        draw_line(
            &mut c,
            &label,
            true,
            IRect::new(x, y, (room + w) / 2, 19),
            act,
        );
    };
    match shown {
        Scroll::Offer(..) => {
            button("accept", (342, 406), 65, OfferAct::Answer(true));
            button("decline", (342, 425), 65, OfferAct::Answer(false));
        }
        Scroll::Letter(_) => {
            button("audience", (290, 395), 120, OfferAct::Audience);
            button("close", (290, 420), 120, OfferAct::Close);
        }
    }
    let (e, s) = &mut *root;
    hits.offer = c.finish(&mut commands, *e, s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_lines_have_original_texts() {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/web/assets/data/orig_texts.json");
        let t = OrigTexts::parse(&std::fs::read(p).unwrap()).unwrap();
        for k in [
            "peace", "offer", "demand", "use alliance", "break relations", "proclaim independence",
            "grant independence", "declare war", "good bye", "gift", "trade", "nap", "alliance",
            "marriage", "gold", "land", "demand_tribute_land", "offer_tribute_land",
            "breakrelationwith", "attack", "demand_break_relations", "demand_attack",
            "demand tribute", "offer tribute", "no conditions", "propose", "princess", "vassality",
            "ok", "agree", "decline", "nevermind", "comment", "askmoregold", "greet",
            "what_you_want_to_offer", "what_tribute_you_offer", "what_you_want", "who_to_attack",
            "list demands", "list offers", "who_to_marry", "marry_to_whom",
            "decline_marriage_imp", "pce_clr", "pce_mar", "pce_dvs", "btn_mar",
        ] {
            assert!(!t.all(&format!("conv_normal;{k}")).is_empty(), "{k}");
        }
        for tr in Trait::ALL {
            assert!(!t.all(tr.text_key()).is_empty(), "{tr:?}");
        }
        for c in ["trd", "nap", "all", "otg", "otl", "dtg", "dtl", "dbr", "dat", "daa", "mar", "pce"] {
            assert!(!t.all(&format!("ai accept normal;{c}/no_reason")).is_empty(), "{c}");
        }
    }
}
