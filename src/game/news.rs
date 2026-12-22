//! Журнал событий оригинала: лента последних сообщений над нижней панелью (`event_log_small.in2`) и
//! архив (`event_log_big.in2`), строки — `Texts/msg/eventshistory.ini` с их цветами (`<abs.red>`…).
//!
//! Наполняют её слухи дипломатии, события ядра ([`SimLog`]) и сообщения игроку ([`Toasts`]).

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use super::advantages::Toasts;
use super::court::KnightTablesRes;
use super::family::FamilyTablesRes;
use super::hud::Z_HUD_TEXT;
use super::load::{GameData, Session};
use super::orig::{
    BLACK, Canvas, Hit, OrigArt, OrigDraw, OrigTexts, Surface, TipOut, expand, hit_at, rgb,
};
use super::parts::Names;
use super::sim::{SimLog, SimTablesRes, SimWorldRes};
use super::text::{Align, Fonts};
use super::ui::{OpenWindows, Slot, UiPointer, WinKind};
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::sim::army::ArmyEvent;
use crate::sim::diplomacy::{Rumor, RumorKind};
use crate::sim::family::{Accession, FamilyEvent};
use crate::sim::knights_world::DeathCause;
use crate::sim::religion::ReligionEvent;
use crate::sim::spies_world::SpyEvent;
use crate::sim::tables::{Faith, ReligionState};
use crate::sim::{SimEvent, SimWorld};
use crate::view::{Place, virtual_to_world};

const SMALL: IRect = IRect::new(6, 654, 738, 53);
const BIG: IRect = IRect::new(0, 467, 770, 260);
const FONT: &str = "window";
/// Строка и промежуток между сообщениями.
const LINE: i32 = 13;
const GAP: i32 = 6;
/// Текст правее кнопки (лента) и внутри рамки (архив).
const TEXT_X: i32 = 72;
const TEXT_W: i32 = 660;
const CAP: usize = 200;

/// Отрезок сообщения одного цвета.
type Span = (Color, String);

#[derive(Resource, Default)]
pub struct EventLog {
    lines: Vec<Vec<Span>>,
    pub big: bool,
    /// Прокрутка архива, строк от конца.
    scroll: i32,
}

impl EventLog {
    fn push(&mut self, s: &str) {
        self.lines.push(spans(s));
        if self.lines.len() > CAP {
            self.lines.remove(0);
        }
    }
}

const NORMAL: Color = Color::WHITE;

fn color(tag: &str) -> Option<Color> {
    Some(match tag {
        "gray" => rgb(170, 170, 170),
        "gold" => rgb(245, 227, 168),
        "blue" => rgb(0, 0, 255),
        "red" => rgb(154, 4, 4),
        "green" => rgb(32, 96, 3),
        "brown" => rgb(174, 59, 14),
        "lt.gray" => rgb(220, 220, 220),
        "lt.green" => rgb(64, 108, 7),
        "abs.green" => rgb(0, 255, 0),
        "abs.red" => rgb(255, 0, 0),
        "normal" => NORMAL,
        _ => return None,
    })
}

/// `<abs.red>ВОЙНА:<normal> …` → отрезки.
fn spans(s: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut cur = NORMAL;
    let mut rest = s;
    loop {
        let i = rest.find('<').unwrap_or(rest.len());
        if i > 0 {
            out.push((cur, rest[..i].to_owned()));
        }
        let Some(j) = rest[i..].find('>') else { break };
        if let Some(c) = color(&rest[i + 1..i + j]) {
            cur = c;
        }
        rest = &rest[i + j + 1..];
    }
    // «РЕЛИГИЯ:<normal><REALM>» — в тексте игры пробела нет
    for i in 1..out.len() {
        if out[i - 1].1.ends_with(':') && !out[i].1.starts_with(' ') {
            out[i].1.insert(0, ' ');
        }
    }
    out
}

/// Разложить сообщение по строкам шириной `w`: (строка, x, цвет, слово).
fn wrap(fonts: &Fonts, msg: &[Span], w: i32) -> (i32, Vec<(i32, i32, Color, String)>) {
    let (mut row, mut x) = (0, 0.0f32);
    let mut out: Vec<(i32, i32, Color, String)> = Vec::new();
    for (c, s) in msg {
        for word in s.split_inclusive(' ') {
            let ww = fonts.measure(FONT, word);
            let bare = fonts.measure(FONT, word.trim_end());
            if x > 0.0 && x + bare > w as f32 {
                row += 1;
                x = 0.0;
            }
            match out.last_mut() {
                Some(l) if l.0 == row && l.2 == *c && x > 0.0 => l.3.push_str(word),
                _ => out.push((row, x.round() as i32, *c, word.to_owned())),
            }
            x += ww;
        }
    }
    (row + 1, out)
}

#[derive(Clone, Debug)]
enum Act {
    Toggle,
    Up,
    Down,
}

#[derive(Resource, Default)]
struct Hits(Vec<Hit<Act>>);

#[derive(Component)]
struct LogRoot;

pub struct NewsPlugin;

impl Plugin for NewsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EventLog>()
            .init_resource::<Hits>()
            .add_systems(Startup, spawn)
            .add_systems(
                Update,
                (
                    input
                        .after(super::ui::update_pointer)
                        .before(super::ui::ui_clicks),
                    collect.before(OrigDraw),
                    draw.in_set(OrigDraw),
                ),
            );
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        LogRoot,
        super::screen::At(Place::BottomLeft),
        Surface::default(),
        Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_HUD_TEXT + 2.0)),
        Visibility::Inherited,
    ));
}

/// Слух → ключ `eventshistory` и порядок держав.
fn rumor_key(r: &Rumor) -> Option<(&'static str, usize, usize)> {
    let (a, b) = (r.a, r.b);
    Some(match r.kind {
        RumorKind::Trade => ("k1_signtrade_k2", a, b),
        RumorKind::NonAggression => ("k1_signna_k2", a, b),
        RumorKind::Alliance => ("k1_signal_k2", a, b),
        RumorKind::War => ("k1_declaredwar_k2", a, b),
        RumorKind::Peace => ("k1_peace_k2", a, b),
        RumorKind::BreakTrade => ("k1_breaktrade_k2", a, b),
        RumorKind::BreakNap => ("k1_breaknap_k2", a, b),
        RumorKind::BreakAlliance => ("k1_breakal_k2", a, b),
        RumorKind::Marriage => ("k1_marriage_k2", a, b),
        RumorKind::Vassal => ("k1_vassalof_k2", a, b),
        RumorKind::Independence => ("k1_indepfrom_k2", a, b),
        // этих вестей в журнале оригинала нет; взятие городов видно по смене хозяина
        RumorKind::NapExpired
        | RumorKind::Gift
        | RumorKind::Province
        | RumorKind::JoinWar
        | RumorKind::Dishonor
        | RumorKind::BrokeAll
        | RumorKind::Captured => return None,
    })
}

/// Подстановки одной строки.
#[derive(Default)]
struct Args<'a> {
    k: [Option<usize>; 2],
    realm: Option<ProvinceId>,
    noble: &'a str,
    title: &'a str,
    faith: Option<Faith>,
}

struct Cx<'a> {
    names: Names<'a>,
    texts: &'a OrigTexts,
    kt: Option<&'a crate::sim::knights::KnightTables>,
    seed: usize,
}

impl Cx<'_> {
    fn line(&self, key: &str, a: &Args) -> Option<String> {
        let t = self.texts.pick(&format!("eventshistory;{key}"), self.seed)?;
        Some(expand(t, self.seed, |n, c| {
            let (c, cap) = if c == "cap" { ("base", true) } else { (c, false) };
            let s = match n {
                "KINGDOM1" => self.names.kingdom(a.k[0]?, c),
                "KINGDOM2" => self.names.kingdom(a.k[1]?, c),
                "KINGHOOD1" => super::orig::upper_first(&self.names.kinghood(a.k[0]?, c)),
                "KINGTITLE1" => self.names.king_title(a.k[0]?, c),
                "REALM" => self.names.realm(a.realm?, c),
                "NOBLE" => self
                    .kt
                    .map_or_else(|| a.noble.to_owned(), |kt| kt.name(a.noble, c)),
                "TITLE" => self
                    .kt
                    .map_or_else(|| a.title.to_owned(), |kt| kt.title(a.title, c)),
                "RELIGION" => match a.faith? {
                    Faith::Catholic => "католицизм",
                    Faith::Orthodox => "православие",
                    Faith::Muslim => "ислам",
                    Faith::Pagan => "язычество",
                }
                .to_owned(),
                _ => return None,
            };
            Some(if cap { super::orig::upper_first(&s) } else { s })
        }))
    }
}

/// Событие ядра → строка журнала.
fn event_line(cx: &Cx, w: &SimWorld, e: &SimEvent) -> Option<String> {
    let realm = |p: u16| Some(p as ProvinceId);
    match e {
        SimEvent::Army(ArmyEvent::CampAppeared { province, .. }) => cx.line(
            "merc_appear",
            &Args {
                k: [w.province(*province)?.owner, None],
                realm: Some(*province),
                ..default()
            },
        ),
        SimEvent::RebelKingdom { kingdom, .. } => cx.line(
            "k1_restored",
            &Args {
                k: [Some(*kingdom), None],
                ..default()
            },
        ),
        SimEvent::Family(FamilyEvent::KingDied {
            kingdom,
            king,
            cause,
        }) => cx.line(
            match cause {
                DeathCause::Battle | DeathCause::NoRoom => "n1_diesinbattle",
                DeathCause::Assassinated => "n1_diesspy",
                _ => "n1_diesoldage",
            },
            &Args {
                k: [Some(*kingdom), None],
                noble: king,
                title: &cx.names.king_title(*kingdom, "base"),
                ..default()
            },
        ),
        SimEvent::Family(FamilyEvent::Crowned {
            kingdom,
            king,
            title,
            how,
        }) => cx.line(
            if matches!(how, Accession::OnlySon | Accession::Eldest | Accession::Heir) {
                "n1_princeelected"
            } else {
                "n1_knightelected"
            },
            &Args {
                k: [Some(*kingdom), None],
                noble: king,
                title,
                ..default()
            },
        ),
        SimEvent::Religion(r) => match r {
            ReligionEvent::Converted { kingdom, province, .. } => cx.line(
                "r1_religion",
                &Args {
                    realm: realm(*province),
                    faith: Some(w.kingdoms[*kingdom].religion.faith()),
                    ..default()
                },
            ),
            ReligionEvent::ReligionChanged { kingdom, from, to, .. } => cx.line(
                match (from, to) {
                    (ReligionState::OrthodoxIndependent, ReligionState::OrthodoxDependent) => {
                        "k1_religion_sub_orthodox_dependent"
                    }
                    (ReligionState::OrthodoxDependent, ReligionState::OrthodoxIndependent) => {
                        "k1_religion_sub_orthodox_independent"
                    }
                    _ if from.faith() == to.faith() => return None,
                    _ => "k1_religion",
                },
                &Args {
                    k: [Some(*kingdom), None],
                    faith: Some(to.faith()),
                    ..default()
                },
            ),
            ReligionEvent::Autocephaly { kingdom } => cx.line(
                "k1_religion_sub_orthodox_independent",
                &Args { k: [Some(*kingdom), None], ..default() },
            ),
            ReligionEvent::Excommunicated { kingdom, .. } => {
                cx.line("r1_excommunicate", &Args { k: [Some(*kingdom), None], ..default() })
            }
            ReligionEvent::Forgiven { kingdom } => {
                cx.line("r1_excommunicate_back", &Args { k: [Some(*kingdom), None], ..default() })
            }
            ReligionEvent::JihadDeclared { kingdom } => cx.line(
                "k1_religion_jihad_start",
                &Args { k: [Some(*kingdom), None], ..default() },
            ),
            ReligionEvent::JihadEnded { kingdom } => {
                cx.line("k1_religion_jihad_end", &Args { k: [Some(*kingdom), None], ..default() })
            }
            ReligionEvent::PapacyDestroyed { by } => {
                cx.line("rome_conquered_3", &Args { k: [Some(*by), None], ..default() })
            }
            _ => None,
        },
        SimEvent::Spy(SpyEvent::ArmiesRevolt { kingdom, .. }) => {
            cx.line("k1_spyrevolt", &Args { k: [Some(*kingdom), None], ..default() })
        }
        _ => None,
    }
}

#[derive(Default)]
struct Read {
    rumors: u64,
    events: u64,
    owners: Vec<Option<usize>>,
    /// Партия: (эпоха, зерно) и время — новая начинает журнал заново.
    game_ms: u64,
}

#[allow(clippy::too_many_arguments)]
fn collect(
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    ft: Option<Res<FamilyTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    tables: Option<Res<SimTablesRes>>,
    texts: Res<OrigTexts>,
    sim_log: Res<SimLog>,
    mut toasts: ResMut<Toasts>,
    mut log: ResMut<EventLog>,
    mut read: Local<Option<Read>>,
) {
    let (Some(w), Some(data), Some(_)) = (world, data, tables) else {
        return;
    };
    let owners = |w: &SimWorld| w.provinces.iter().map(|p| p.owner).collect::<Vec<_>>();
    let now = w.clock.game_ms;
    let fresh = read.as_ref().is_none_or(|r| {
        now < r.game_ms || now > r.game_ms + 60_000 || r.rumors > w.diplomacy.rumors_total
    });
    if fresh {
        log.lines.clear();
        toasts.drain();
        *read = Some(Read {
            rumors: w.diplomacy.rumors_total,
            events: sim_log.pushed,
            owners: owners(&w),
            game_ms: now,
        });
        return;
    }
    let Some(r) = read.as_mut() else { return };
    r.game_ms = now;
    for (s, good) in toasts.drain() {
        log.push(&format!("{}{s}", if good { "" } else { "<gray>" }));
    }
    if !w.is_changed() {
        return;
    }
    let mut cx = Cx {
        names: Names {
            data: &data,
            ft: ft.as_ref().map(|x| &x.0),
            w: &w,
        },
        texts: &texts,
        kt: kt.as_ref().map(|x| &x.0),
        seed: now as usize / 1000,
    };
    let new = (w.diplomacy.rumors_total - r.rumors) as usize;
    r.rumors = w.diplomacy.rumors_total;
    let all = &w.diplomacy.rumors;
    for x in &all[all.len().saturating_sub(new)..] {
        cx.seed += 1;
        if let Some(s) = rumor_key(x).and_then(|(key, a, b)| {
            cx.line(
                key,
                &Args {
                    k: [Some(a), Some(b)],
                    ..default()
                },
            )
        }) {
            log.push(&s);
        }
    }
    let after = owners(&w);
    if after != r.owners {
        for (i, (new, old)) in after.iter().zip(&r.owners).enumerate() {
            let (Some(n), Some(o)) = (*new, *old) else {
                continue;
            };
            let gone = w.kingdoms[o].provinces.is_empty();
            if n == o || !(gone || w.at_war(n, o)) {
                continue;
            }
            let a = Args {
                k: [Some(n), Some(o)],
                realm: Some(w.provinces[i].id),
                ..default()
            };
            if let Some(s) = cx.line("k1_captures_r1", &a) {
                log.push(&s);
            }
            if gone
                && let Some(s) = cx.line(
                    "k1_destroyedby_k2",
                    &Args {
                        k: [Some(o), Some(n)],
                        ..default()
                    },
                )
            {
                log.push(&s);
            }
        }
        r.owners = after;
    }
    for (_, e) in sim_log.since(&mut r.events) {
        if let Some(s) = event_line(&cx, &w, e) {
            log.push(&s);
        }
    }
}

/// Ленту закрывают нижние панели и диалоги.
fn hidden(open: &OpenWindows, session: Option<&Session>) -> bool {
    session.is_none_or(|s| s.player.is_none())
        || open.0.iter().any(|k| {
            matches!(k.slot(), Slot::Bottom | Slot::Center)
                || matches!(k, WinKind::Town | WinKind::Battle)
        })
}

fn input(
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    pointer: Res<UiPointer>,
    hits: Res<Hits>,
    mut log: ResMut<EventLog>,
) {
    let dy: f32 = wheel.read().map(|e| e.y).sum();
    let Some(v) = pointer.at(Place::BottomLeft) else { return };
    if log.big && dy != 0.0 && !hits.0.is_empty() && BIG.contains(v.x, v.y) {
        log.scroll = (log.scroll + dy.signum() as i32 * 2).max(0);
    }
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(act) = hit_at(&hits.0, v).and_then(|h| h.act.clone()) else {
        return;
    };
    buttons.clear_just_pressed(MouseButton::Left);
    match act {
        Act::Toggle => {
            log.big = !log.big;
            log.scroll = 0;
        }
        Act::Up => log.scroll += 1,
        Act::Down => log.scroll = (log.scroll - 1).max(0),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    art: Res<OrigArt>,
    texts: Res<OrigTexts>,
    fonts: Option<Res<Fonts>>,
    session: Option<Res<Session>>,
    open: Res<OpenWindows>,
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut log: ResMut<EventLog>,
    mut hits: ResMut<Hits>,
    mut tip: ResMut<TipOut>,
    root: Single<(Entity, &mut Surface), With<LogRoot>>,
) {
    let (e, mut surface) = root.into_inner();
    let Some(fonts) = fonts else { return };
    let mut c: Canvas<Act> = Canvas::new(
        &art,
        &fonts,
        (0, 0),
        pointer.at(Place::BottomLeft),
        buttons.pressed(MouseButton::Left),
    );
    if !hidden(&open, session.as_deref()) {
        let big = log.big;
        let mut rows: Vec<(i32, i32, Color, String)> = Vec::new();
        let mut y = 0;
        let last = if big { 0 } else { log.lines.len().saturating_sub(3) };
        for m in &log.lines[last..] {
            let (n, words) = wrap(&fonts, m, TEXT_W);
            rows.extend(words.into_iter().map(|(r, x, col, s)| (y + r * LINE, x, col, s)));
            y += n * LINE + GAP;
        }
        let total = (y - GAP).max(0);
        let (top, bottom, button) = if big {
            c.image("evlog/back", BIG.x + 19, BIG.y);
            (BIG.y + 11, BIG.y + 240, IRect::new(BIG.x + 6, BIG.y + 210, 29, 29))
        } else {
            (SMALL.y, SMALL.y + 48, IRect::new(SMALL.x, SMALL.y + 23, 29, 29))
        };
        let max = ((total - (bottom - top)).max(0) + LINE - 1) / LINE;
        if log.scroll > max {
            log.scroll = max;
        }
        // архив заполняется сверху, лента прижата к нижней рамке
        let shift = if big && total < bottom - top {
            top
        } else {
            bottom - total + if big { log.scroll * LINE } else { 0 }
        };
        for (ry, x, col, s) in rows {
            let y = ry + shift;
            if y < top || y + LINE > bottom + 2 {
                continue;
            }
            c.text(s, FONT, col, Some(BLACK), TEXT_X + x, y, Align::Left, None);
        }
        let f = if c.hover(button) {
            if c.down { 2 } else { 1 }
        } else {
            0
        };
        c.part(
            "evlog/buttons",
            IRect::new(f * 29, if big { 29 } else { 0 }, 29, 29),
            button.x,
            button.y,
        );
        c.hit(button, Some(Act::Toggle), || {
            texts.tip(if big { "eventlog_minimaze" } else { "eventlog_maximize" })
        });
        if big && max > 0 {
            for (name, y, act) in [
                ("evlog/arrow_up", BIG.y + 14, Act::Up),
                ("evlog/arrow_down", BIG.y + 208, Act::Down),
            ] {
                let r = IRect::new(BIG.x + 722, y, 31, 31);
                c.button(name, r, 3, false, true, act, default);
            }
        }
    }
    if let Some(t) = c.tip.take() {
        tip.bypass_change_detection().0 = Some(t);
    }
    hits.0 = c.finish(&mut commands, e, &mut surface);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coloured_prefix() {
        let s = spans("<lt.gray>РЕЛИГИЯ:<normal>Киев принимает ислам.");
        assert_eq!(s.len(), 2);
        assert_eq!(s[0], (rgb(220, 220, 220), "РЕЛИГИЯ:".into()));
        assert_eq!(s[1].1, " Киев принимает ислам.");
    }
}
