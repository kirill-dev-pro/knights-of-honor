//! Экран выбора эпохи и державы (Q4) — `Defs/Screens/PlayWnd/start_europe.in2` (`CEuroMapWnd`), кадры VM
//! 18–21: три эпохи слева, по центру пергамент — карта Европы с выбранной державой (красная) или список
//! держав с гербами в 4 столбца, справа вид «карта/список» и сложность, внизу название, два больших
//! герба, описание с прокруткой, «Боевая пауза», «Назад» / «Начать игру».
//!
//! Карта — тот же шейдер политкарты (`politmap.wgsl`, режим `view.w = 1`: держава игрока — сплошной
//! красный), своя LUT; вся политкарта 1400² сжата в прямоугольник 578×501, как у оригинала. В описании
//! первой строкой — метка сложности державы по числу провинций (`diff_levels.ini`).

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite_render::MeshMaterial2d;

use super::campaign::{Request, Requests};
use super::front::{Front, FrontInput, FrontLayouts, FrontRoot, Screen, nearest, ru, screen_sprite, screen_text};
use super::load::{GameData, Politmap};
use super::map::MapRoot;
use super::polit::{PolitLayer, PolitMaterial, PolitParams, castle_px};
use super::text::{Align, Fonts};
use crate::data::campaign::playable;
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::data::world::{Period, PeriodSetup};
use crate::sim::tables::Difficulty;
use crate::view::polit_lut::{self, Highlight, LUT_ROWS, LUT_W};

const GOLD: Color = Color::srgb(217.0 / 255.0, 189.0 / 255.0, 131.0 / 255.0);
const DIM_GOLD: Color = Color::srgb(0.70, 0.64, 0.51);
const INK: Color = Color::srgb(0.10, 0.07, 0.04);
const RED_INK: Color = Color::srgb(0.55, 0.06, 0.04);
/// Список: 4 столбца по 140 px, строки по 33 px (кадр VM 19).
const LIST_X: f32 = 245.0;
const LIST_COL: f32 = 140.0;
const LIST_Y: f32 = 88.0;
const LIST_ROW: f32 = 33.0;
/// Строк в столбце: поровну на 4 столбца (кадр VM 19: 53 державы → 14 строк), не больше 15 —
/// иначе столбцы листаются колесом.
const LIST_ROWS: usize = 15;
/// Описание: поле без полосы прокрутки, строк на виду.
const INFO_W: f32 = 362.0;
const INFO_LINES: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hover {
    None,
    Period(Period),
    List,
    Map,
    Diff(Difficulty),
    Pause,
    Play,
    Back,
    Up,
    Down,
    Kingdom(usize),
}

/// Выбор на экране.
#[derive(Resource, Debug, Clone)]
pub struct SelectState {
    pub period: Period,
    /// Индекс в `PeriodSetup::kingdoms`.
    pub kingdom: usize,
    pub map_view: bool,
    pub difficulty: Difficulty,
    pub battle_pause: bool,
    list_scroll: usize,
    info_scroll: usize,
    hover: Hover,
    hover_province: Option<ProvinceId>,
}

impl SelectState {
    fn new(setup: &PeriodSetup) -> Self {
        Self {
            period: setup.period,
            kingdom: setup
                .default_player()
                .filter(|k| !setup.kingdoms[*k].provinces.is_empty())
                .or_else(|| playable(setup).first().copied())
                .unwrap_or(0),
            map_view: true,
            difficulty: Difficulty::Normal,
            battle_pause: true,
            list_scroll: 0,
            info_scroll: 0,
            hover: Hover::None,
            hover_province: None,
        }
    }
}

/// Карта экрана выбора: свой материал и LUT поверх текстур политкарты.
#[derive(Resource)]
pub struct IntroMap {
    material: Handle<PolitMaterial>,
    lut: Handle<Image>,
    mesh: Handle<Mesh>,
}

#[derive(Component)]
pub struct SelectRoot;

fn rect(layouts: &FrontLayouts, name: &str) -> IRect {
    layouts
        .start
        .control(name)
        .map_or(IRect::new(0, 0, 0, 0), |c| c.rect)
}

fn period_ctrl(p: Period) -> (&'static str, &'static str, &'static str, &'static str) {
    match p {
        Period::Late => ("late", "late_title", "start_europe;late", "start_europe;map_title_2"),
        Period::High => ("high", "high_title", "start_europe;high", "start_europe;map_title_1"),
        Period::Early => ("early", "early_title", "start_europe;early", "start_europe;map_title_0"),
    }
}

fn diff_ctrl(d: Difficulty) -> (&'static str, &'static str) {
    match d {
        Difficulty::Easy => ("easy", "start_europe;tab_easy"),
        Difficulty::Normal => ("normal", "start_europe;tab_normal"),
        Difficulty::Hard => ("hard", "start_europe;tab_hard"),
    }
}

const DIFFS: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

fn list_rows(n: usize) -> usize {
    n.div_ceil(4).clamp(1, LIST_ROWS)
}

/// Ячейка списка держав `i` (по порядку `playable`) при `rows` строках с учётом прокрутки столбцов.
fn list_cell(i: usize, rows: usize, scroll: usize) -> Option<IRect> {
    let col = i / rows;
    let row = i % rows;
    let col = col.checked_sub(scroll)?;
    if col >= 4 {
        return None;
    }
    Some(IRect::new(
        (LIST_X + col as f32 * LIST_COL) as i32,
        (LIST_Y + row as f32 * LIST_ROW) as i32,
        (LIST_COL - 6.0) as i32,
        30,
    ))
}

/// Точка политкарты (px 1400²) → экран внутри `political_map`.
fn map_to_screen(map: IRect, p: Vec2, size: Vec2) -> Vec2 {
    Vec2::new(
        map.x as f32 + p.x * map.w as f32 / size.x,
        map.y as f32 + p.y * map.h as f32 / size.y,
    )
}

/// Ввод экрана выбора.
#[allow(clippy::too_many_arguments)]
pub fn select_input(
    mut commands: Commands,
    input: Res<FrontInput>,
    mut front: ResMut<Front>,
    data: Option<Res<GameData>>,
    pm: Option<Res<Politmap>>,
    layouts: Option<Res<FrontLayouts>>,
    state: Option<ResMut<SelectState>>,
    mut requests: ResMut<Requests>,
) {
    if front.screen() != Some(Screen::Select) {
        return;
    }
    let (Some(data), Some(pm), Some(layouts)) = (data, pm, layouts) else {
        return;
    };
    let Some(mut st) = state else {
        commands.insert_resource(SelectState::new(data.world.period(Period::High)));
        return;
    };
    let setup = data.world.period(st.period);
    let list = playable(setup);
    let r = |n: &str| rect(&layouts, n);

    // что под курсором
    let mut hover = Hover::None;
    let mut hover_province = None;
    for p in Period::ALL {
        if input.over(r(period_ctrl(p).0)) {
            hover = Hover::Period(p);
        }
    }
    for d in DIFFS {
        if input.over(r(diff_ctrl(d).0)) {
            hover = Hover::Diff(d);
        }
    }
    for (name, h) in [
        ("view_list", Hover::List),
        ("view_map", Hover::Map),
        ("pause", Hover::Pause),
        ("play", Hover::Play),
        ("back", Hover::Back),
    ] {
        if input.over(r(name)) {
            hover = h;
        }
    }
    let info = r("info_list");
    let up = IRect::new(info.x + info.w - 31, info.y, 31, 31);
    let down = IRect::new(info.x + info.w - 31, info.y + info.h - 31, 31, 31);
    if input.over(up) {
        hover = Hover::Up;
    } else if input.over(down) {
        hover = Hover::Down;
    }
    let map = r("political_map");
    if st.map_view {
        if let Some(v) = input.cursor.filter(|_| input.over(map)) {
            let size = Vec2::new(pm.map.width() as f32, pm.map.height() as f32);
            let px = Vec2::new(
                (v.x - map.x as f32) * size.x / map.w as f32,
                (v.y - map.y as f32) * size.y / map.h as f32,
            );
            hover_province = pm.map.province_at_f32(px.x, px.y);
            if let Some(k) = hover_province.and_then(|p| setup.owner_index(p))
                && list.contains(&k)
            {
                hover = Hover::Kingdom(k);
            }
        }
    } else {
        for (i, &k) in list.iter().enumerate() {
            if list_cell(i, list_rows(list.len()), st.list_scroll).is_some_and(|c| input.over(c)) {
                hover = Hover::Kingdom(k);
            }
        }
    }
    if st.hover != hover {
        st.hover = hover;
    }
    if st.hover_province != hover_province {
        st.hover_province = hover_province;
    }

    if input.wheel != 0.0 {
        let step = if input.wheel > 0.0 { -1 } else { 1 };
        if input.over(info) {
            st.info_scroll = st.info_scroll.saturating_add_signed(step);
        } else if !st.map_view {
            let cols = list.len().div_ceil(list_rows(list.len()));
            st.list_scroll = st
                .list_scroll
                .saturating_add_signed(step)
                .min(cols.saturating_sub(4));
        }
    }
    if input.keys.contains(&KeyCode::Escape) {
        front.open(Screen::Alone);
        return;
    }
    let start = input.keys.contains(&KeyCode::Enter);
    if !input.click && !start {
        return;
    }
    match (hover, start) {
        (_, true) | (Hover::Play, _) => {
            if list.contains(&st.kingdom) {
                requests.0.push(Request::Start {
                    period: st.period,
                    kingdom: st.kingdom,
                    difficulty: st.difficulty,
                    battle_pause: st.battle_pause,
                });
            }
        }
        (Hover::Back, _) => front.open(Screen::Alone),
        (Hover::Period(p), _) if p != st.period => {
            // та же держава в другой эпохе, если есть; иначе — по умолчанию
            let key = setup.kingdoms[st.kingdom].key.clone();
            let next = data.world.period(p);
            let next_list = playable(next);
            // ключ «england» есть и в 800 г., но без земель — тогда первая в списке
            st.kingdom = next
                .kingdom_index(&key)
                .or(next.default_player())
                .filter(|k| next_list.contains(k))
                .unwrap_or(next_list[0]);
            st.period = p;
            st.info_scroll = 0;
            st.list_scroll = 0;
        }
        (Hover::List, _) => st.map_view = false,
        (Hover::Map, _) => st.map_view = true,
        (Hover::Diff(d), _) => st.difficulty = d,
        (Hover::Pause, _) => st.battle_pause = !st.battle_pause,
        (Hover::Up, _) => st.info_scroll = st.info_scroll.saturating_sub(1),
        (Hover::Down, _) => st.info_scroll += 1,
        (Hover::Kingdom(k), _) if k != st.kingdom => {
            st.kingdom = k;
            st.info_scroll = 0;
        }
        _ => {}
    }
}

/// Пересобирает экран при смене выбора/наведения.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn build_select(
    mut commands: Commands,
    front: Res<Front>,
    (data, pm, fonts, layouts): (
        Option<Res<GameData>>,
        Option<Res<Politmap>>,
        Option<Res<Fonts>>,
        Option<Res<FrontLayouts>>,
    ),
    state: Option<Res<SelectState>>,
    (intro, layer, map_root): (
        Option<Res<IntroMap>>,
        Option<Res<PolitLayer>>,
        Option<Single<&Sprite, With<MapRoot>>>,
    ),
    assets: Res<AssetServer>,
    (root, old, added_root): (
        Query<Entity, With<FrontRoot>>,
        Query<Entity, With<SelectRoot>>,
        Query<(), Added<FrontRoot>>,
    ),
    (mut images, mut meshes, mut materials): (
        ResMut<Assets<Image>>,
        ResMut<Assets<Mesh>>,
        ResMut<Assets<PolitMaterial>>,
    ),
) {
    if front.screen() != Some(Screen::Select) {
        return;
    }
    let (Some(data), Some(pm), Some(fonts), Some(layouts), Some(st), Some(layer)) =
        (data, pm, fonts, layouts, state, layer)
    else {
        return;
    };
    let Some(intro) = intro else {
        // материал карты экрана — один раз, на текстурах политкарты
        let (Some(base), Some(ids)) = (
            map_root.map(|s| s.image.clone()),
            materials.get(&layer.material).map(|m| m.ids.clone()),
        ) else {
            return;
        };
        let mut lut = Image::new_fill(
            Extent3d {
                width: LUT_W as u32,
                height: LUT_ROWS as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[0, 0, 0, 0],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        );
        lut.sampler = ImageSampler::nearest();
        let lut = images.add(lut);
        let material = materials.add(PolitMaterial {
            base,
            ids,
            lut: lut.clone(),
            params: PolitParams {
                flags: Vec4::new(1.0, 0.0, 1.0, 0.0),
                view: Vec4::new(pm.map.width() as f32, pm.map.height() as f32, 1.0, 1.0),
            },
        });
        let r = rect(&layouts, "political_map");
        let mesh = meshes.add(Rectangle::new(r.w as f32, r.h as f32));
        commands.insert_resource(IntroMap { material, lut, mesh });
        return;
    };
    let Ok(front_root) = root.single() else {
        return;
    };
    if !st.is_changed() && added_root.is_empty() && !old.is_empty() {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    let setup = data.world.period(st.period);
    let list = playable(setup);
    let r = |n: &str| rect(&layouts, n);
    let ui = |n: &str| nearest(&assets, &format!("ui/start/{n}.png"));
    let sel = commands
        .spawn((ChildOf(front_root), SelectRoot, Transform::default(), Visibility::Inherited))
        .id();
    commands.spawn((ChildOf(sel), super::front::cover(&assets, "select")));
    let mut put = |b: (Handle<Image>, Option<Rect>, IRect, f32)| {
        commands.spawn((
            ChildOf(sel),
            screen_sprite(b.0, b.1, Vec2::new(b.2.x as f32, b.2.y as f32), b.3),
        ));
    };
    put((ui("background"), None, IRect::new(0, 0, 1024, 768), 0.0));
    let frame = |col: u32, row: u32, w: f32, h: f32| {
        Some(Rect::new(col as f32 * w, row as f32 * h, (col + 1) as f32 * w, (row + 1) as f32 * h))
    };
    // эпохи: кадры N / R (наведение) / S (выбрана)
    for p in Period::ALL {
        let (name, _, _, _) = period_ctrl(p);
        let col = if st.period == p {
            2
        } else if st.hover == Hover::Period(p) {
            1
        } else {
            0
        };
        put((ui("period_button"), frame(col, 0, 149.0, 53.0), r(name), 0.2));
    }
    // вид: список / карта
    for (name, img, on, h) in [
        ("view_list", "but_kingdoms", !st.map_view, Hover::List),
        ("view_map", "but_map", st.map_view, Hover::Map),
    ] {
        let col = if on {
            2
        } else if st.hover == h {
            1
        } else {
            0
        };
        put((ui(img), frame(col, 0, 85.0, 85.0), r(name), 0.2));
    }
    // сложность и пауза
    for d in DIFFS {
        let row = (st.difficulty == d) as u32;
        put((ui("small_radio"), frame(0, row, 17.0, 16.0), r(diff_ctrl(d).0), 0.2));
    }
    put((ui("big_radio"), frame(0, st.battle_pause as u32, 31.0, 31.0), r("pause"), 0.2));
    // «Назад» / «Начать игру»: кадры N / R
    put((ui("button_back"), frame((st.hover == Hover::Back) as u32, 0, 126.0, 53.0), r("back"), 0.2));
    put((ui("button_play"), frame((st.hover == Hover::Play) as u32, 0, 126.0, 53.0), r("play"), 0.2));
    // прокрутка описания
    let info = r("info_list");
    let up = IRect::new(info.x + info.w - 31, info.y, 31, 31);
    let down = IRect::new(info.x + info.w - 31, info.y + info.h - 31, 31, 31);
    put((ui("arrow_up"), frame((st.hover == Hover::Up) as u32, 0, 31.0, 31.0), up, 0.2));
    put((ui("arrow_down"), frame((st.hover == Hover::Down) as u32, 0, 31.0, 31.0), down, 0.2));

    #[allow(clippy::too_many_arguments)]
    fn text(c: &mut Commands, sel: Entity, t: String, font: &str, color: Color, x: f32, y: f32, w: f32, align: Align) {
        c.spawn((ChildOf(sel), screen_text(t, font, color, x, y, w, align)));
    }
    let title = r("title");
    text(&mut commands, sel, ru(&data, "start_europe;wnd_title"), "old_eng_18", INK, title.x as f32, title.y as f32 + 6.0, title.w as f32, Align::Center);
    for p in Period::ALL {
        let (name, sub, label, years) = period_ctrl(p);
        let b = r(name);
        let c = if st.period == p { Color::WHITE } else { GOLD };
        text(&mut commands, sel, ru(&data, label), "old_eng_14", c, b.x as f32 - 1.0, b.y as f32 + 6.0, b.w as f32, Align::Center);
        let s = r(sub);
        text(&mut commands, sel, ru(&data, years), "tooltips", DIM_GOLD, s.x as f32, s.y as f32 + 3.0, s.w as f32, Align::Center);
    }
    let d = r("difficuly");
    text(&mut commands, sel, ru(&data, "start_europe;difficuly"), "old_eng_14", GOLD, d.x as f32, d.y as f32 + 1.0, d.w as f32, Align::Center);
    for df in DIFFS {
        let (name, label) = diff_ctrl(df);
        let b = r(name);
        let c = if st.hover == Hover::Diff(df) { Color::WHITE } else { GOLD };
        text(&mut commands, sel, ru(&data, label), "old_eng_14", c, b.x as f32 + 25.0, b.y as f32 - 2.0, b.w as f32, Align::Left);
    }
    let p = r("pause");
    text(&mut commands, sel, ru(&data, "start_europe;pause"), "mon_cor_14", GOLD, p.x as f32 + 40.0, p.y as f32 + 6.0, p.w as f32 - 40.0, Align::Left);
    for (name, key) in [("back", "start_europe;btn_back"), ("play", "start_europe;btn_play")] {
        let b = r(name);
        text(&mut commands, sel, ru(&data, key), "mon_cor_14", INK, b.x as f32, b.y as f32 + 18.0, b.w as f32, Align::Center);
    }

    // название, гербы, описание
    let k = &setup.kingdoms[st.kingdom];
    let n = r("selected_name");
    text(&mut commands, sel, k.name.ru.clone(), "old_eng_18", INK, n.x as f32, n.y as f32 + 5.0, n.w as f32, Align::Center);
    let big = data.world.shield_atlas.big;
    let small = data.world.shield_atlas.small;
    let cell = |g: crate::data::world::AtlasGrid, i: usize| {
        let (c, rw) = (i as u32 % g.cols, i as u32 / g.cols);
        Rect::new(
            (c * g.cell[0]) as f32,
            (rw * g.cell[1]) as f32,
            ((c + 1) * g.cell[0]) as f32,
            ((rw + 1) * g.cell[1]) as f32,
        )
    };
    let big_img = nearest(&assets, "ui/shields_big.png");
    let small_img = nearest(&assets, "ui/shields_small.png");
    for side in ["left_shield", "right_shield"] {
        let s = r(side);
        let at = Vec2::new(
            s.x as f32 + (s.w as f32 - big.cell[0] as f32) / 2.0,
            s.y as f32 + (s.h as f32 - big.cell[1] as f32) / 2.0,
        );
        commands.spawn((ChildOf(sel), screen_sprite(big_img.clone(), Some(cell(big, k.shield)), at, 0.3)));
    }
    let label = data.campaign.difficulty(k.provinces.len());
    let mut lines = vec![format!(
        "{}: {} ({} пров.)",
        ru(&data, "start_europe;difficuly"),
        ru(&data, label.text_key()),
        k.provinces.len()
    )];
    if let Some(t) = data.campaign.titles(st.period, &k.key) {
        let realm = t.title_ru.clone().unwrap_or_else(|| t.title.clone());
        let ruler = t.king_title_ru.clone().unwrap_or_else(|| t.king_title.clone());
        let king = k
            .family
            .as_ref()
            .and_then(|f| f.king.as_ref())
            .map(|p| format!(" {}", p.name))
            .unwrap_or_default();
        lines.push(format!("{realm}; правитель — {ruler}{king}"));
    }
    let descr = data.campaign.description(&k.key).unwrap_or_default();
    if let Some(f) = fonts.get("tooltips") {
        lines.extend(f.font.wrap(descr, INFO_W).into_iter().map(|s| s.to_string()));
    }
    let lh = fonts.height("tooltips") + 1.0;
    let first = st.info_scroll.min(lines.len().saturating_sub(INFO_LINES));
    for (i, line) in lines.iter().skip(first).take(INFO_LINES).enumerate() {
        let c = if first + i < 2 { Color::WHITE } else { GOLD };
        text(&mut commands, sel, line.clone(), "tooltips", c, info.x as f32 + 4.0, info.y as f32 + 3.0 + i as f32 * lh, INFO_W, Align::Left);
    }

    let map = r("political_map");
    if st.map_view {
        // карта: держава игрока красная, под курсором — светлее
        let bytes = polit_lut::build(
            setup,
            Highlight {
                hovered: st.hover_province.filter(|_| matches!(st.hover, Hover::Kingdom(_))),
                selected: None,
                player: Some(st.kingdom),
            },
            None,
        );
        if let Some(mut img) = images.get_mut(&intro.lut) {
            img.data = Some(bytes);
        }
        let _ = materials.get_mut(&intro.material); // пересобрать bind group с новой LUT
        commands.spawn((
            ChildOf(sel),
            Mesh2d(intro.mesh.clone()),
            MeshMaterial2d(intro.material.clone()),
            Transform::from_xyz(
                map.x as f32 + map.w as f32 / 2.0,
                -(map.y as f32 + map.h as f32 / 2.0),
                0.1,
            ),
        ));
        let size = Vec2::new(pm.map.width() as f32, pm.map.height() as f32);
        for (ki, kd) in setup.kingdoms.iter().enumerate() {
            if kd.provinces.is_empty() {
                continue;
            }
            // подпись — в средней точке замков державы
            let pts: Vec<Vec2> = kd
                .provinces
                .iter()
                .filter_map(|&p| data.world.province(p))
                .map(|p| castle_px(&pm, p.castle_pt))
                .collect();
            let c = pts.iter().copied().sum::<Vec2>() / pts.len().max(1) as f32;
            let at = map_to_screen(map, c, size);
            let mine = ki == st.kingdom;
            commands.spawn((
                ChildOf(sel),
                screen_text(
                    kd.name.ru.clone(),
                    if mine { "polit_highlight" } else { "polit_realm" },
                    if mine { Color::WHITE } else { INK },
                    at.x - 60.0,
                    at.y - 4.0,
                    120.0,
                    Align::Center,
                ),
            ));
        }
        if let Some(cap) = k.capital.and_then(|c| data.world.province(c)) {
            let at = map_to_screen(map, castle_px(&pm, cap.castle_pt), size);
            commands.spawn((
                ChildOf(sel),
                screen_sprite(
                    small_img.clone(),
                    Some(cell(small, k.shield)),
                    at - Vec2::new(small.cell[0] as f32 / 2.0, small.cell[1] as f32 + 6.0),
                    1.5,
                ),
            ));
        }
    } else {
        // список: герб и имя, выбранная — красным
        for (i, &ki) in list.iter().enumerate() {
            let Some(c) = list_cell(i, list_rows(list.len()), st.list_scroll) else {
                continue;
            };
            let kd = &setup.kingdoms[ki];
            commands.spawn((
                ChildOf(sel),
                screen_sprite(small_img.clone(), Some(cell(small, kd.shield)), Vec2::new(c.x as f32 - 3.0, c.y as f32), 0.4),
            ));
            let color = if ki == st.kingdom {
                RED_INK
            } else if st.hover == Hover::Kingdom(ki) {
                Color::srgb(0.35, 0.18, 0.05)
            } else {
                INK
            };
            commands.spawn((
                ChildOf(sel),
                screen_text(kd.name.ru.clone(), "old_eng_14", color, c.x as f32 + 26.0, c.y as f32 + 7.0, LIST_COL - 30.0, Align::Left),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{list_cell, list_rows};

    #[test]
    fn list_cells_four_columns() {
        // 53 державы 1000 г. — 14 строк (кадр VM 19), 47 — 12, 60 — 15, больше — листание
        assert_eq!((list_rows(53), list_rows(47), list_rows(60), list_rows(70)), (14, 12, 15, 15));
        let a = list_cell(0, 14, 0).unwrap();
        assert_eq!((a.x, a.y), (245, 88));
        let b = list_cell(14, 14, 0).unwrap();
        assert_eq!((b.x, b.y), (385, 88));
        assert_eq!(list_cell(13, 14, 0).unwrap().y, 88 + 13 * 33);
        assert!(list_cell(60, 15, 0).is_none());
        assert_eq!(list_cell(60, 15, 1).unwrap().x, 665);
        assert!(list_cell(0, 15, 1).is_none());
    }
}
