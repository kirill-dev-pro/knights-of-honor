//! Сельские зоны на стратегической карте: значки выхода над своими зонами (`World_icons`, порядок —
//! `FUN_006d88a0`) и панель зоны (`zone.in2`, [`WinKind::Zone`]) — картина деревни между двумя гербами
//! державы и лента «Деревня в Полоцке (Москва)».

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::cursor::ZoneTargets;
use super::family::FamilyTablesRes;
use super::load::{GameData, Session};
use super::map_layers::Layer;
use super::orig::{
    BLACK, Canvas, OrigArt, OrigDraw, OrigTexts, Surface, WHITE, expand, plain, spawn_panel,
};
use super::parts::Names;
use super::sim::{SimTablesRes, SimWorldRes};
use super::strat::{StratRoot, StratWorld, Z_OBJECT};
use super::text::{Align, Fonts};
use super::ui::{OpenWindows, UiWindow, WinKind, Z_WINDOW};
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::sim::economy::zone_yield;
use crate::sim::tables::{Faith, ReligionState, Yield};
use crate::sim::zones::ZoneKind;
use crate::view::strat::strat_local;

pub const PANEL: IRect = IRect::new(0, 650, 797, 118);
/// Начало картинки (`[child_0]` 0,56 окна с y = 600).
const TOP: i32 = 600 - PANEL.y;
/// Доля ширины значка до начала следующего (кадр `22`: монета 22 px, топор — через 15).
const ICON_STEP: f32 = 0.7;
/// Над всеми городами и деревьями, под подписями.
const Z_ICONS: f32 = 0.94;

/// Зона, показанная панелью.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct ZoneUi(pub Option<(ProvinceId, u16)>);

#[derive(Component)]
struct PanelRoot;

/// Ряд значков зоны: из чего собран.
#[derive(Component, PartialEq, Clone, Copy)]
struct ZoneIcons {
    zone: (ProvinceId, u16),
    base: Yield,
    add: Yield,
    faith: ReligionState,
}

pub struct ZonesUiPlugin;

impl Plugin for ZonesUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ZoneUi>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (draw.in_set(OrigDraw), icons));
    }
}

fn spawn(mut commands: Commands) {
    let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32;
    let root = spawn_panel(&mut commands, WinKind::Zone, PANEL, z, PanelRoot);
    commands.entity(root).insert(UiWindow {
        kind: WinKind::Zone,
        rect: IRect::new(0, 656, 797, 112),
        close: None,
    });
}

/// Картинка панели: `%d` — уровень зоны, у разорённой — `_burn`.
fn picture(kind: ZoneKind, level: u8, ruined: bool, realm: Faith, crown: Faith) -> String {
    let muslim = realm == Faith::Muslim;
    let base = match kind {
        ZoneKind::Farm if muslim => "farm/farm_m_",
        ZoneKind::Farm => "farm/farm_level_",
        ZoneKind::Harbor if muslim => "harbor/harbor_m_",
        ZoneKind::Harbor => "harbor/harbor_level_",
        ZoneKind::Monastery => match (realm, crown) {
            (Faith::Pagan, _) => "hplace/hplace_level_",
            (Faith::Muslim, Faith::Muslim) => "monastery/muslim_m_",
            (Faith::Muslim, _) => "monastery/muslim_ch_",
            (_, Faith::Muslim) => "monastery/monastery_m_",
            _ => "monastery/monastery_level_",
        },
        _ if muslim => "village/village_mus_",
        _ => "village/village_",
    };
    if ruined {
        format!("zones/{}burn", base.replace("_level_", "_"))
    } else {
        format!("zones/{base}{}", level.saturating_sub(1).min(2))
    }
}

fn title_key(kind: ZoneKind, realm: Faith) -> &'static str {
    match (kind, realm) {
        (ZoneKind::Farm, _) => "zone titles;farm",
        (ZoneKind::Harbor, _) => "zone titles;harbor",
        (ZoneKind::Monastery, Faith::Pagan) => "zone titles;holy_place",
        (ZoneKind::Monastery, Faith::Muslim) => "zone titles;mosque",
        (ZoneKind::Monastery, _) => "zone titles;monastery",
        _ => "zone titles;village",
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    open: Res<OpenWindows>,
    ui: Res<ZoneUi>,
    art: Option<Res<OrigArt>>,
    texts: Res<OrigTexts>,
    fonts: Option<Res<Fonts>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    ft: Option<Res<FamilyTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    mut root: Single<(Entity, &mut Surface), With<PanelRoot>>,
) {
    if !open.is_open(WinKind::Zone) {
        return;
    }
    let (Some(art), Some(fonts), Some(data), Some(session), Some(w), Some((pid, i))) =
        (art, fonts, data, session, world, ui.0)
    else {
        return;
    };
    let Some(p) = w.province(pid) else { return };
    let Some(z) = p.zones.get(i as usize) else {
        return;
    };
    let mut c: Canvas<()> = Canvas::new(&art, &fonts, (PANEL.x, PANEL.y), None, false);
    let crown = p.owner.map_or(p.faith, |k| w.kingdoms[k].religion.faith());
    c.image(&picture(z.kind, z.level, z.is_ruined(), p.faith, crown), 0, TOP + 56);
    // полосы длиннее панели: в 1024×768 их хвост закрывала миникарта
    c.part("zones/common/top_bar", IRect::new(0, 0, PANEL.w, 13), 0, TOP + 50);
    c.part("zones/common/bottom_bar", IRect::new(0, 0, PANEL.w, 15), 0, TOP + 153);
    if let Some(k) = p.owner {
        for x in [5, 710] {
            c.shield(&data, session.period, k, true, x, TOP + 70);
        }
    }
    let bar = IRect::new(245, TOP + 140, 322, 28);
    c.image("zones/common/title_back", bar.x, bar.y);
    let n = Names {
        data: &data,
        ft: ft.as_ref().map(|f| &f.0),
        w: &w,
    };
    let title = plain(&expand(
        &texts.one(title_key(z.kind, p.faith)),
        0,
        |name, case| n.tag(p.owner, Some(pid), name, case),
    ));
    c.text(
        title,
        "zone_1",
        WHITE,
        Some(BLACK),
        bar.x,
        bar.y + 8,
        Align::Center,
        Some(bar.w),
    );
    let (e, s) = &mut *root;
    c.finish(&mut commands, *e, s);
}

/// Значки ряда: сначала прибавки золота, потом базовый выход, потом прочие прибавки (малые).
fn row(i: &ZoneIcons) -> Vec<&'static str> {
    // `modifiers.in2 [wv_icons]`: базовый выход — большой знак веры державы, прибавка — малый
    let (cross_s, cross) = match i.faith {
        ReligionState::Catholic => ("ricons/religion/catholic", "ricons/religion/catholic_l"),
        ReligionState::CatholicExcommunicated => (
            "ricons/religion/catholic_excommunicated",
            "ricons/religion/catholic_excommunicated_l",
        ),
        ReligionState::OrthodoxDependent => (
            "ricons/religion/orthodox_dependent",
            "ricons/religion/orthodox_dependent_l",
        ),
        ReligionState::OrthodoxIndependent => (
            "ricons/religion/orthodox_independent",
            "ricons/religion/orthodox_independent_l",
        ),
        ReligionState::Muslim => ("ricons/religion/muslim", "ricons/religion/muslim_l"),
        _ => ("ricons/religion/pagan", "ricons/religion/pagan_l"),
    };
    let mut v = Vec::new();
    let mut put = |name, n: i64| v.extend(std::iter::repeat_n(name, n.max(0) as usize));
    put("world/coin", i.add.gold);
    put("world/coin", i.base.gold);
    put("world/worker", i.base.workers);
    put("world/book", i.base.books);
    put("world/crops", i.base.food);
    put(cross, i.base.piety);
    put("world/worker_s", i.add.workers);
    put("world/book", i.add.books);
    put("world/crops_s", i.add.food);
    put(cross_s, i.add.piety);
    v
}

/// Значки над своими обжитыми зонами — вслед за выходом.
#[allow(clippy::too_many_arguments)]
fn icons(
    mut commands: Commands,
    world: Option<Res<SimWorldRes>>,
    tables: Option<Res<SimTablesRes>>,
    strat: Option<Res<StratWorld>>,
    targets: Res<ZoneTargets>,
    art: Option<Res<OrigArt>>,
    images: Res<Assets<Image>>,
    root: Option<Single<Entity, With<StratRoot>>>,
    layers: Res<super::map_layers::MapLayers>,
    old: Query<(Entity, &ZoneIcons)>,
    mut seen: Local<Option<(u64, u64)>>,
) {
    let (Some(w), Some(t), Some(strat), Some(art), Some(root)) = (world, tables, strat, art, root)
    else {
        return;
    };
    let stamp = (w.ticks_done, w.seed);
    if *seen == Some(stamp) && !targets.is_changed() {
        return;
    }
    let mut keep: Vec<ZoneIcons> = Vec::new();
    let mut want: Vec<(ZoneIcons, Vec2)> = Vec::new();
    for z in &targets.0 {
        let Some(p) = w.province(z.province).filter(|p| p.owner.is_some() && p.owner == w.player)
        else {
            continue;
        };
        let k = &w.kingdoms[w.player.unwrap_or_default()];
        let sz = &p.zones[z.index as usize];
        let gov = p.governor.and_then(|g| k.court.get(g));
        let (mut base, mut add) = zone_yield(&t, &w.config, &p.town, sz, k.advantages, gov);
        if p.faith != k.religion.faith() || p.faith == Faith::Pagan {
            base.piety = 0;
            add.piety = 0;
        }
        let icons = ZoneIcons {
            zone: (z.province, z.index),
            base,
            add,
            faith: k.religion,
        };
        let title = strat
            .defs
            .zone("euro", &strat.defs.zone_list[z.site].0, 0, false)
            .map_or([0, -50], |(_, s)| s.title);
        want.push((icons, z.at + Vec2::new(title[0] as f32, title[1] as f32)));
    }
    for (e, i) in &old {
        if want.iter().any(|(w, _)| w == i) {
            keep.push(*i);
        } else {
            commands.entity(e).despawn();
        }
    }
    let mut done = true;
    for (i, at) in want {
        if keep.contains(&i) {
            continue;
        }
        let names = row(&i);
        // ширина нужна до раскладки: ждём загрузки картинок
        let sizes: Option<Vec<Vec2>> = names
            .iter()
            .map(|n| images.get(&art.get(n)).map(|im| im.size_f32()))
            .collect();
        let Some(sizes) = sizes else {
            done = false;
            continue;
        };
        if names.is_empty() {
            continue;
        }
        let step = |s: &Vec2| (s.x * ICON_STEP).round();
        let total: f32 = sizes[..sizes.len() - 1].iter().map(step).sum::<f32>()
            + sizes.last().map_or(0.0, |s| s.x);
        let e = commands
            .spawn((
                ChildOf(*root),
                super::campaign::PeriodBound,
                i,
                Layer::Icons,
                Transform::from_translation(strat_local(at).extend(Z_ICONS.max(Z_OBJECT))),
                if layers.icons {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            ))
            .id();
        let mut x = -(total / 2.0).round();
        for (n, (name, s)) in names.iter().zip(&sizes).enumerate() {
            commands.spawn((
                ChildOf(e),
                Sprite::from_image(art.get(name)),
                Anchor::TOP_LEFT,
                Transform::from_xyz(x, 0.0, n as f32 * 0.0001),
            ));
            x += step(s);
        }
    }
    if done {
        *seen = Some(stamp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn village_row_is_coin_then_hammer() {
        let y = |gold, workers| Yield {
            gold,
            workers,
            ..Yield::ZERO
        };
        let i = ZoneIcons {
            zone: (1, 0),
            base: y(0, 1),
            add: y(1, 1),
            faith: ReligionState::Catholic,
        };
        assert_eq!(row(&i), ["world/coin", "world/worker", "world/worker_s"]);
        assert_eq!(
            picture(ZoneKind::Harbor, 2, false, Faith::Catholic, Faith::Catholic),
            "zones/harbor/harbor_level_1"
        );
        assert_eq!(
            picture(ZoneKind::Farm, 2, true, Faith::Muslim, Faith::Muslim),
            "zones/farm/farm_m_burn"
        );
    }
}
