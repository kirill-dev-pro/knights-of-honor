//! Таблички верхней панели и кнопки миникарты (Q25) по `top_toolbar.in2` и `square_minimap.in2`.
//!
//! * **Сила державы** (руководство с. 17: «щёлкните по числу, чтобы увеличить»): число в медальоне
//!   `[btn_ppower]` (14,19 25×24, шрифт `notices`), указатель `[power_pointer]` на полосе — `param = 121`
//!   при ступени 0 и `AddLineSpace = 15` px на ступень (−5 → 46, +5 → 196); щелчок по числу —
//!   `SimWorld::raise_power` за благочестие и золото (`power::raise_cost`), итог — в подсказке.
//! * **Двор** — девять мест `[kingdom_nobility]` рисует и обрабатывает `court.rs` (Q9).
//! * **Сокровищница**: значок веры `[icon_piety]` (`Text Symbols/piety_*`, по вере державы),
//!   благочестие, книги, золото и сальдо такта зелёным/красным, как в оригинале (`55239 (+1243)`);
//!   щелчок: благочестие — окно «Церковь» (C, Q12), книги и золото — «Казна державы» (F6).
//! * **Кнопки миникарты** (6 × 26×26, кадры N/R/S): подсказки `ui_help;08WVInterface`; «Политический
//!   обзор» переключает вид (как F10), «Масштаб» — 3 ступени зума; прочие (портреты, значки, названия,
//!   режим миникарты) — только подсказка: этих слоёв в ремейке нет.
//! * Подсказки — общий `Tooltip` из `ui.rs` через [`HudHotspots::tip`].

use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::assets::RawBytes;
use super::front::Front;
use super::hud::{Z_HUD, Z_HUD_TEXT};
use super::load::{GameData, Session};
use super::map::MapCam;
use super::screen::At;
use super::map_layers::{self, Layer, MapLayers};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, BitmapText, Fonts};
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind};
use crate::data::screens::IRect;
use crate::sim::ActionError;
use crate::sim::power::{KP_MAX, KP_MIN};
use crate::sim::tables::Faith;
use crate::view::{Place, virtual_to_world};

/// Место на панели с подсказкой и, может быть, действием.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hot {
    PowerNumber,
    PowerBar,
    Piety,
    Books,
    Gold,
    Minimap(MiniBtn),
}

/// Кнопки над миникартой в порядке `ui/hud/minimap_buttons.png` (слева направо на экране).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MiniBtn {
    Politmap,
    Portraits,
    Icons,
    Labels,
    Zoom,
    Map,
}

impl MiniBtn {
    pub const ALL: [MiniBtn; 6] = [
        MiniBtn::Politmap,
        MiniBtn::Portraits,
        MiniBtn::Icons,
        MiniBtn::Labels,
        MiniBtn::Zoom,
        MiniBtn::Map,
    ];

    /// Слой карты, который переключает кнопка (`map_layers`).
    pub fn layer(self) -> Option<Layer> {
        match self {
            MiniBtn::Portraits => Some(Layer::Portraits),
            MiniBtn::Icons => Some(Layer::Icons),
            MiniBtn::Labels => Some(Layer::Names),
            _ => None,
        }
    }

    /// Ключ подсказки `ui_help;08WVInterface;<key>[_0|_1]`.
    fn help(self) -> &'static str {
        match self {
            MiniBtn::Politmap => "view_shorthelp",
            MiniBtn::Portraits => "view_morale",
            MiniBtn::Icons => "view_worldicons",
            MiniBtn::Labels => "view_realmnames",
            MiniBtn::Zoom => "zoom_minimap",
            MiniBtn::Map => "view_polmap",
        }
    }
}

/// Действие щелчка.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HotAct {
    RaisePower,
    Open(WinKind),
    TogglePolitical,
    CycleZoom,
    ToggleLayer(Layer),
}

/// Окно миникарты `square_minimap.in2` и шаг кнопок (`[child_N]` x = 18, 58, …, 218; y = 5).
const MINIMAP_WIN: (i32, i32) = (775, 603);
const MINI_BTN: i32 = 26;

impl Hot {
    /// Доска, на которой лежит это место рамы.
    pub fn place(self) -> Place {
        match self {
            Hot::PowerNumber | Hot::PowerBar => Place::TopLeft,
            Hot::Piety | Hot::Books | Hot::Gold => Place::TopRight,
            Hot::Minimap(_) => Place::BottomRight,
        }
    }
}

/// Все места панели (координаты доски).
pub fn hotspots() -> Vec<(Hot, IRect)> {
    let mut v = vec![
        (Hot::PowerNumber, IRect::new(14, 19, 25, 24)),
        (Hot::PowerBar, IRect::new(44, 20, 166, 24)),
        // `[icon_piety]` 801,20 27×27 + `[btn_piety]` 799,26 60×13 — до книг
        (Hot::Piety, IRect::new(799, 20, 55, 27)),
        // `[btn_wood]` 854,26 60×13 — до золота
        (Hot::Books, IRect::new(854, 20, 52, 27)),
        (Hot::Gold, IRect::new(906, 17, 118, 28)),
    ];
    for (i, b) in MiniBtn::ALL.into_iter().enumerate() {
        v.push((
            Hot::Minimap(b),
            IRect::new(
                MINIMAP_WIN.0 + 18 + 40 * i as i32,
                MINIMAP_WIN.1 + 5,
                MINI_BTN,
                MINI_BTN,
            ),
        ));
    }
    v
}

pub fn hot_at(v: Vec2) -> Option<Hot> {
    hotspots()
        .into_iter()
        .find(|(_, r)| r.contains(v.x, v.y))
        .map(|(h, _)| h)
}

/// Место рамы под курсором.
fn hovered(pointer: &UiPointer) -> Option<Hot> {
    let p = pointer.place?;
    pointer.at(p).and_then(hot_at).filter(|h| h.place() == p)
}

pub fn hot_action(h: Hot) -> Option<HotAct> {
    Some(match h {
        Hot::PowerNumber => HotAct::RaisePower,
        Hot::Piety => HotAct::Open(WinKind::Religion),
        Hot::Books | Hot::Gold => HotAct::Open(WinKind::Economy),
        Hot::Minimap(MiniBtn::Politmap) => HotAct::TogglePolitical,
        Hot::Minimap(MiniBtn::Zoom) => HotAct::CycleZoom,
        Hot::Minimap(b) if b.layer().is_some() => HotAct::ToggleLayer(b.layer()?),
        _ => return None,
    })
}

/// Левый край указателя Силы: `param = 121` — ступень 0, 15 px на ступень.
pub fn pointer_x(power: i64) -> i32 {
    121 + 15 * power.clamp(KP_MIN, KP_MAX) as i32
}

/// Кадр значка веры в `ui/town/symbols.png` (18×16: золото, еда, рабочие, книги, 4 веры, …).
pub fn piety_frame(f: Faith) -> u32 {
    match f {
        Faith::Catholic => 4,
        Faith::Orthodox => 5,
        Faith::Muslim => 6,
        Faith::Pagan => 7,
    }
}

/// Сальдо такта как в оригинале: `(+1243)` / `(-50)`.
pub fn balance_text(total: i64) -> String {
    if total >= 0 {
        format!("(+{total})")
    } else {
        format!("({total})")
    }
}

/// Следующая ступень кнопки «Масштаб»: мин. → 1 → 2 → мин.
pub fn next_zoom(zoom: f32, min: f32, max: f32) -> f32 {
    [min, 1.0, 2.0f32.min(max)]
        .into_iter()
        .find(|z| *z > zoom + 0.01)
        .unwrap_or(min)
}

/// Места панели и текущая подсказка (`ui::hud_buttons_hover` показывает её, если не над кнопкой).
#[derive(Resource, Default)]
pub struct HudHotspots {
    pub tip: Option<(String, IRect)>,
}

impl HudHotspots {
    /// Над кликабельным местом (для курсора `hand-anim`).
    pub fn over(&self, pointer: &UiPointer) -> bool {
        hovered(pointer).is_some_and(|h| hot_action(h).is_some())
    }
}

pub struct TabletsPlugin;

impl Plugin for TabletsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HudHotspots>()
            .add_systems(Startup, load_strings)
            .add_systems(
                Update,
                (
                    spawn_tablets.run_if(resource_added::<GameData>),
                    parse_strings,
                    tablets_input,
                    update_tablets,
                )
                    .chain()
                    .after(super::map::hover_province)
                    .before(super::ui::hud_buttons_hover),
            );
    }
}

/// `data/hud.json` (prepare_hud_assets.py): строки табличек и миникарты.
#[derive(Resource)]
struct HudStrings(Handle<RawBytes>);

#[derive(Resource, Default)]
struct HudTexts(std::collections::HashMap<String, String>);

impl HudTexts {
    fn get(&self, k: &str) -> String {
        self.0.get(k).cloned().unwrap_or_default()
    }
}

fn load_strings(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(HudStrings(assets.load("data/hud.json")));
}

fn parse_strings(
    mut commands: Commands,
    strings: Option<Res<HudStrings>>,
    raw: Res<Assets<RawBytes>>,
) {
    let Some(b) = strings.as_ref().and_then(|s| raw.get(&s.0)) else {
        return;
    };
    let v: serde_json::Value = serde_json::from_slice(&b.0).unwrap_or_default();
    let map = v["strings"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_owned()))
                .collect()
        })
        .unwrap_or_default();
    commands.insert_resource(HudTexts(map));
    commands.remove_resource::<HudStrings>();
}

#[derive(Component)]
struct PowerNumber;

#[derive(Component)]
struct PowerPointer;

#[derive(Component)]
struct PietyIcon;

#[derive(Component)]
struct GoldBalance;

#[derive(Component)]
struct MiniOverlay(MiniBtn);

fn spawn_tablets(mut commands: Commands, assets: Res<AssetServer>, fonts: Res<Fonts>) {
    let nearest = |path: &'static str| -> Handle<Image> {
        assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
            .load(path)
    };
    let at = |x: f32, y: f32, z: f32| {
        Transform::from_translation(virtual_to_world(Vec2::new(x, y)).extend(z))
    };
    let h = fonts.height("notices");
    commands.spawn((
        PowerNumber,
        At(Place::TopLeft),
        BitmapText::new("", "notices")
            .color(Color::WHITE)
            .shadow(Color::BLACK)
            .align(Align::Center)
            .width(25.0),
        at(14.0, (19.0 + (24.0 - h) / 2.0).round(), Z_HUD_TEXT + 1.0),
    ));
    commands.spawn((
        PowerPointer,
        At(Place::TopLeft),
        Sprite::from_image(nearest("ui/hud/power_pointer.png")),
        Anchor::TOP_LEFT,
        at(pointer_x(0) as f32, 29.0, Z_HUD + 0.5),
        Visibility::Hidden,
    ));
    commands.spawn((
        PietyIcon,
        At(Place::TopRight),
        Sprite {
            image: nearest("ui/town/symbols.png"),
            rect: Some(Rect::new(72.0, 0.0, 90.0, 16.0)),
            ..default()
        },
        Anchor::TOP_LEFT,
        // по центру `[icon_piety]` 801,20 27×27
        at(806.0, 25.0, Z_HUD + 0.5),
        Visibility::Hidden,
    ));
    commands.spawn((
        GoldBalance,
        At(Place::TopRight),
        BitmapText::new("", "notices").shadow(Color::BLACK),
        at(936.0, 25.0, Z_HUD_TEXT + 1.0),
    ));
    let sheet = nearest("ui/hud/minimap_buttons.png");
    for (i, b) in MiniBtn::ALL.into_iter().enumerate() {
        let r = hotspots()
            .into_iter()
            .find(|(h, _)| *h == Hot::Minimap(b))
            .map(|(_, r)| r)
            .unwrap_or(IRect::new(0, 0, 0, 0));
        let y = (i as i32 * MINI_BTN) as f32;
        commands.spawn((
            MiniOverlay(b),
            At(Place::BottomRight),
            Sprite {
                image: sheet.clone(),
                rect: Some(Rect::new(26.0, y, 52.0, y + 26.0)),
                ..default()
            },
            Anchor::TOP_LEFT,
            at(r.x as f32, r.y as f32, Z_HUD + 1.5),
            Visibility::Hidden,
        ));
    }
}

/// Кадр кнопки миникарты поверх рамки: 1 — наведение (R), 2 — включённый слой (S, политический обзор);
/// `None` — кнопка как на запечённой раме (N).
pub fn mini_frame(hovered: bool, toggled: bool) -> Option<i32> {
    if toggled {
        Some(2)
    } else if hovered {
        Some(1)
    } else {
        None
    }
}

/// Кадр кнопки слоя карты: включённый слой и наведение — кадр 1 (сверено с оригиналом: так кнопка
/// выглядит и без мыши, пока слой показан), выключенный — как на запечённой раме.
pub fn layer_frame(hovered: bool, on: bool) -> Option<i32> {
    (hovered || on).then_some(1)
}

/// Подсказка места `h` с живыми числами.
fn tip_text(
    h: Hot,
    t: &HudTexts,
    w: Option<&crate::sim::SimWorld>,
    cost: Option<(i64, i64)>,
    political: bool,
    layers: &MapLayers,
) -> String {
    let k = w.and_then(|w| w.player.map(|p| &w.kingdoms[p]));
    let help = |key: &str| t.get(&format!("ui_help;08WVInterface;{key}"));
    match h {
        Hot::PowerNumber | Hot::PowerBar => {
            let mut s = format!(
                "{}: {:+}",
                t.get("top_toolbar;txt_power"),
                k.map_or(0, |k| k.power)
            );
            if let Some((piety, gold)) = cost {
                s += &format!(
                    "\n{}: {piety} набожности, {gold} золота.\n{}",
                    t.get("ui_help;03RoyalCourt;inc_kpower"),
                    t.get("ui_help;03RoyalCourt;inc_kpower_d")
                        .replace("<KINGHOOD:sm>", "ваша держава")
                );
            }
            s
        }
        Hot::Piety => format!(
            "{} {}\n{}",
            help("view_piety"),
            k.map_or(0, |k| k.treasury.piety),
            help("view_piety_d")
        ),
        Hot::Books => format!(
            "{} {}\n{}",
            help("view_books"),
            k.map_or(0, |k| k.treasury.books),
            help("view_books_d")
        ),
        Hot::Gold => format!(
            "{} {} {}\n{}",
            help("view_treasury"),
            k.map_or(0, |k| k.treasury.gold),
            balance_text(k.map_or(0, |k| k.balance.total)),
            help("view_treasury_d")
        ),
        Hot::Minimap(b) => {
            let title = match b {
                MiniBtn::Politmap => help(if political {
                    "view_shorthelp_1"
                } else {
                    "view_shorthelp_0"
                }),
                MiniBtn::Zoom | MiniBtn::Map => help(b.help()),
                // «_0» — «Показать…» (слой скрыт), «_1» — «Скрыть…»
                _ => help(&format!(
                    "{}_{}",
                    b.help(),
                    b.layer().is_some_and(|l| layers.get(l)) as u8
                )),
            };
            let mut s = format!("{title}\n{}", help(&format!("{}_d", b.help())));
            if hot_action(h).is_none() {
                s += "\n(в ремейке этого слоя нет)";
            }
            s
        }
    }
}

fn raise_text(r: Result<(i64, i64), ActionError>, power: i64) -> String {
    match r {
        Ok((piety, gold)) => {
            format!("Сила державы: {power:+} (−{piety} набожности, −{gold} золота).")
        }
        Err(ActionError::MaxLevel) => format!("Сила державы уже наибольшая ({KP_MAX:+})."),
        Err(ActionError::NoGold { need }) => format!("Не хватает золота: нужно {need}."),
        Err(ActionError::NoPiety { need }) => format!("Не хватает набожности: нужно {need}."),
        Err(e) => format!("Нельзя: {e:?}."),
    }
}

#[allow(clippy::too_many_arguments)]
fn tablets_input(
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    time: Res<Time<Real>>,
    texts: Option<Res<HudTexts>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    session: Option<ResMut<Session>>,
    scene: Option<Res<super::battle_view::Scene>>,
    front: Option<Res<Front>>,
    wins: Query<&UiWindow>,
    mut open: ResMut<OpenWindows>,
    mut cam: ResMut<MapCam>,
    mut hot: ResMut<HudHotspots>,
    mut msg: Local<Option<(String, f64)>>,
    mut minis: Query<(&MiniOverlay, &mut Sprite, &mut Visibility)>,
    mut layers: ResMut<MapLayers>,
) {
    let political = session.as_ref().is_some_and(|s| s.political);
    // панели под боевой сценой (Q16) и под меню не работают
    let blocked = scene.as_ref().is_some_and(|s| s.battle.is_some())
        || front.as_ref().is_some_and(|f| f.visible());
    let free = !blocked && !wins.iter().any(|w| open.is_open(w.kind) && pointer.on(w));
    let h = hovered(&pointer).filter(|h| free && !(political && matches!(h, Hot::Minimap(_))));
    for (m, mut sprite, mut vis) in &mut minis {
        let hovered = h == Some(Hot::Minimap(m.0));
        let frame = match m.0.layer() {
            // в политическом виде на месте миникарты — его кнопки
            _ if political => None,
            Some(l) => layer_frame(hovered, layers.get(l)),
            None => mini_frame(hovered, m.0 == MiniBtn::Politmap && political && !blocked),
        };
        if let Some(f) = frame {
            let x = (f * MINI_BTN) as f32;
            let y = (m.0 as i32 * MINI_BTN) as f32;
            let r = Rect::new(x, y, x + MINI_BTN as f32, y + MINI_BTN as f32);
            if sprite.rect != Some(r) {
                sprite.rect = Some(r);
            }
        }
        vis.set_if_neq(if frame.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let now = time.elapsed_secs_f64();
    if msg.as_ref().is_some_and(|m| m.1 < now) {
        *msg = None;
    }
    let Some(h) = h else {
        hot.tip = None;
        return;
    };
    let mut world = world;
    if buttons.just_pressed(MouseButton::Left) {
        match hot_action(h) {
            Some(HotAct::RaisePower) => {
                if let (Some(t), Some(w)) = (tables.as_ref(), world.as_mut())
                    && let Some(k) = w.0.player
                {
                    let r = w.0.raise_power(&t.0, k);
                    let s = raise_text(r, w.0.kingdoms[k].power);
                    info!("Q25: {s}");
                    *msg = Some((s, now + 4.0));
                }
            }
            Some(HotAct::Open(k)) => open.toggle(k),
            Some(HotAct::TogglePolitical) => {
                if let Some(mut s) = session {
                    s.political = !s.political;
                }
                hot.tip = None;
                return;
            }
            Some(HotAct::ToggleLayer(l)) => {
                layers.toggle(l);
                info!("{}", map_layers::layers_log(&layers));
            }
            Some(HotAct::CycleZoom) => {
                let c = &mut cam.0;
                c.zoom = next_zoom(c.zoom, c.min_zoom, c.max_zoom);
                c.clamp();
            }
            None => {}
        }
    }
    let rect = hotspots()
        .into_iter()
        .find(|(x, _)| *x == h)
        .map(|(_, r)| r)
        .unwrap_or(IRect::new(0, 0, 0, 0));
    let cost = match (tables.as_ref(), world.as_ref()) {
        (Some(t), Some(w)) if matches!(h, Hot::PowerNumber | Hot::PowerBar) => {
            w.0.player.map(|k| w.0.power_cost(&t.0, k))
        }
        _ => None,
    };
    let mut s = match texts.as_ref() {
        Some(t) => tip_text(h, t, world.as_ref().map(|w| &w.0), cost, political, &layers),
        None => String::new(),
    };
    if let Some((m, _)) = msg
        .as_ref()
        .filter(|_| matches!(h, Hot::PowerNumber | Hot::PowerBar))
    {
        s = format!("{m}\n{s}");
    }
    hot.tip = (!s.is_empty()).then_some((s, rect));
}

type BalanceItem = (&'static mut BitmapText, &'static mut Transform);
type PlacedItem = (&'static mut Transform, &'static mut Visibility);
type PointerOnly = (With<PowerPointer>, Without<GoldBalance>, Without<PietyIcon>);
type IconItem = (&'static mut Sprite, &'static mut Visibility);

#[allow(clippy::too_many_arguments)]
fn update_tablets(
    world: Option<Res<SimWorldRes>>,
    fonts: Option<Res<Fonts>>,
    mut number: Query<&mut BitmapText, (With<PowerNumber>, Without<GoldBalance>)>,
    mut balance: Query<BalanceItem, (With<GoldBalance>, Without<PowerNumber>)>,
    mut pointer: Query<PlacedItem, PointerOnly>,
    mut piety: Query<IconItem, (With<PietyIcon>, Without<PowerPointer>)>,
    data: Option<Res<GameData>>,
) {
    let (Some(world), Some(fonts), Some(data)) = (world, fonts, data) else {
        return;
    };
    if !world.is_changed() && !fonts.is_changed() {
        return;
    }
    let Some(k) = world.0.player else { return };
    let kd = &world.0.kingdoms[k];
    for mut t in &mut number {
        let s = kd.power.to_string();
        if t.text != s {
            t.text = s;
        }
    }
    for (mut tr, mut vis) in &mut pointer {
        let x = virtual_to_world(Vec2::new(pointer_x(kd.power) as f32, 29.0));
        tr.translation.x = x.x;
        tr.translation.y = x.y;
        vis.set_if_neq(Visibility::Inherited);
    }
    for (mut s, mut vis) in &mut piety {
        let f = piety_frame(kd.religion.faith()) as f32 * 18.0;
        let r = Some(Rect::new(f, 0.0, f + 18.0, 16.0));
        if s.rect != r {
            s.rect = r;
        }
        vis.set_if_neq(Visibility::Inherited);
    }
    // сальдо — следом за суммой золота (`[txt_gold]` 936,25), через пробел
    let gold_x = data
        .layout("top_toolbar")
        .and_then(|l| l.control("txt_gold"))
        .map_or(936, |c| c.rect.x) as f32;
    let gold = kd.treasury.gold.to_string();
    let x = gold_x + fonts.measure("notices", &gold) + fonts.measure("notices", " ");
    for (mut t, mut tr) in &mut balance {
        let s = balance_text(kd.balance.total);
        if t.text != s {
            t.text = s;
        }
        t.color = if kd.balance.total >= 0 {
            Color::srgb(0.35, 1.0, 0.35)
        } else {
            Color::srgb(1.0, 0.38, 0.32)
        };
        let p = virtual_to_world(Vec2::new(x.round(), 25.0));
        tr.translation.x = p.x;
        tr.translation.y = p.y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_steps_15px_from_121() {
        assert_eq!(pointer_x(0), 121);
        assert_eq!(pointer_x(5), 196);
        assert_eq!(pointer_x(-5), 46);
        assert_eq!(pointer_x(9), 196);
        // указатель 15 px на полосе `[wnd_ppower]` 44…210 (на +5 — вровень с её правым краем, 196…211)
        for p in KP_MIN..=KP_MAX {
            assert!(pointer_x(p) >= 44 && pointer_x(p) + 15 <= 211, "{p}");
        }
    }

    #[test]
    fn hotspots_and_actions() {
        let all = hotspots();
        assert_eq!(all.len(), 11);
        // места не перекрываются
        for (i, (_, a)) in all.iter().enumerate() {
            for (_, b) in &all[i + 1..] {
                let overlap =
                    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
                assert!(!overlap, "{a:?} {b:?}");
            }
        }
        assert_eq!(hot_at(Vec2::new(26.0, 30.0)), Some(Hot::PowerNumber));
        assert_eq!(hot_action(Hot::PowerNumber), Some(HotAct::RaisePower));
        assert_eq!(hot_at(Vec2::new(814.0, 33.0)), Some(Hot::Piety));
        assert_eq!(
            hot_action(Hot::Piety),
            Some(HotAct::Open(WinKind::Religion))
        );
        assert_eq!(hot_at(Vec2::new(960.0, 30.0)), Some(Hot::Gold));
        assert_eq!(hot_action(Hot::Gold), Some(HotAct::Open(WinKind::Economy)));
        assert_eq!(hot_action(Hot::Books), Some(HotAct::Open(WinKind::Economy)));
        // кнопки миникарты: «Политический обзор» слева, «Масштаб» пятая
        assert_eq!(
            hot_at(Vec2::new(800.0, 620.0)),
            Some(Hot::Minimap(MiniBtn::Politmap))
        );
        assert_eq!(
            hot_at(Vec2::new(965.0, 620.0)),
            Some(Hot::Minimap(MiniBtn::Zoom))
        );
        assert_eq!(
            hot_action(Hot::Minimap(MiniBtn::Politmap)),
            Some(HotAct::TogglePolitical)
        );
        // «Портреты», «Значки», «Названия» — слои карты
        assert_eq!(
            hot_action(Hot::Minimap(MiniBtn::Labels)),
            Some(HotAct::ToggleLayer(Layer::Names))
        );
        assert_eq!(
            hot_action(Hot::Minimap(MiniBtn::Portraits)),
            Some(HotAct::ToggleLayer(Layer::Portraits))
        );
        assert_eq!(
            hot_action(Hot::Minimap(MiniBtn::Icons)),
            Some(HotAct::ToggleLayer(Layer::Icons))
        );
        assert_eq!(hot_action(Hot::Minimap(MiniBtn::Map)), None);
        // кнопки миникарты над самой миникартой (794,641) и правее нижней панели (до 789)
        for (h, r) in &all {
            if matches!(h, Hot::Minimap(_)) {
                assert!(r.y + r.h <= 641 && r.x >= 789, "{r:?}");
            }
        }
        // таблички не залезают на места двора (9 × 60 от 244)
        for (_, r) in all.iter().filter(|(_, r)| r.y < 95) {
            assert!(r.x + r.w <= 244 || r.x >= 244 + 9 * 60, "{r:?}");
        }
    }

    #[test]
    fn treasury_formats() {
        assert_eq!(balance_text(1243), "(+1243)");
        assert_eq!(balance_text(0), "(+0)");
        assert_eq!(balance_text(-50), "(-50)");
        assert_eq!(piety_frame(Faith::Catholic), 4);
        assert_eq!(piety_frame(Faith::Pagan), 7);
    }

    #[test]
    fn minimap_button_frames() {
        assert_eq!(mini_frame(false, false), None);
        assert_eq!(mini_frame(true, false), Some(1));
        // включённый политический обзор держит нажатый кадр и под мышью
        assert_eq!(mini_frame(false, true), Some(2));
        assert_eq!(mini_frame(true, true), Some(2));
        assert_eq!(MiniBtn::Zoom as i32, 4);
        // слой карты: показан — кадр 1 и без мыши, скрыт — запечённый
        assert_eq!(layer_frame(false, true), Some(1));
        assert_eq!(layer_frame(true, false), Some(1));
        assert_eq!(layer_frame(false, false), None);
    }

    #[test]
    fn zoom_button_cycles() {
        assert_eq!(next_zoom(0.55, 0.55, 4.0), 1.0);
        assert_eq!(next_zoom(1.0, 0.55, 4.0), 2.0);
        assert_eq!(next_zoom(2.0, 0.55, 4.0), 0.55);
        assert_eq!(next_zoom(3.0, 0.55, 4.0), 0.55);
    }

    #[test]
    fn raise_messages() {
        assert!(raise_text(Ok((100, 400)), 1).contains("+1"));
        assert!(raise_text(Err(ActionError::NoGold { need: 900 }), 0).contains("900"));
        assert!(raise_text(Err(ActionError::MaxLevel), 5).contains("+5"));
    }
}
