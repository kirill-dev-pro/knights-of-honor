//! Атмосфера стратегической карты (Q26): погода, частицы дождя и снега, дальний туман, облака по погоде,
//! переключатели «Графики» окна настроек. Логика и числа — `crate::view::atmosphere`, данные —
//! `data/particles.json` (`Defs/Misc/particles.in2`), описание — `docs/ATMOSPHERE.md`.
//!
//! * **Погода** ([`WeatherNow`]) — бросок эпохи (2 игровые минуты) от сида кампании и климата провинции
//!   в центре вида; **Shift+W** — отладочный цикл ясно → дождь → снег → туман (дальше погода стоит,
//!   пока не нажать снова; бросок эпох не перебивает отладку).
//! * **Частицы** — спрайты листов `particles.in2` в экранных координатах 1024×768 поверх карты и под HUD:
//!   капли трёх размеров (ближе — крупнее и быстрее; столбец листа — наклон струи по ветру облаков),
//!   снежинки с покачиванием, всплески на земле (`plok_z`) и на воде (`plok_w`) — по клетке `realms.dt`.
//! * **Дальний туман** — полоса `wv_fog` по верху экрана; в тумане ещё и пелена на весь экран.
//! * **Прибой, блик, анимация воды, пасмурность** — параметры шейдера земли (`strat::update_strat_layer`).

use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::assets::RawBytes;
use super::front::{Front, PrefRadio, nearest};
use super::load::{GameData, Session};
use super::map::MapCam;
use super::sim::SimWorldRes;
use super::strat::{CloudPart, StratWorld, WIND, atlas_sprite};
use super::text::{Align, BitmapText};
use crate::data::particles::{ParticleDefs, ParticleSheet};
use crate::view::atmosphere::{
    MapWeather, fog_strength, haze, particle_count, rain_column, roll_weather, weather_epoch,
};
use crate::view::strat::strat_to_world;
use crate::view::{BASE_H, BASE_W, screen_to_world, virtual_to_world};

/// Слой атмосферы: над картой (0…1) и под HUD (10).
const Z_ATMO: f32 = 5.0;
/// Всплесков одновременно (пул).
const SPLASHES: usize = 90;
/// Кадров всплеска в секунду.
pub(crate) const SPLASH_FPS: f32 = 22.0;
/// Скорость падения капель, виртуальных px/с: крупные (ближние) → мелкие (дальние).
const RAIN_SPEED: [f32; 3] = [820.0, 640.0, 470.0];
/// Сколько секунд видна строка отладки Shift+W.
const LABEL_SECS: f32 = 3.0;

pub struct AtmospherePlugin;

impl Plugin for AtmospherePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AtmoSettings>()
            .init_resource::<WeatherNow>()
            .add_systems(Startup, start_atmo_loading)
            .add_systems(
                Update,
                (
                    finish_atmo_loading,
                    debug_weather_key,
                    update_weather,
                    sync_particles,
                    move_particles,
                    animate_splashes,
                    update_overlays,
                    update_clouds,
                    sync_pref_radios,
                    signal_ready,
                )
                    .chain(),
            );
    }
}

// ---------------------------------------------------------------- ресурсы

/// Переключатели «Графики» окна настроек (`prefs.in2`): по умолчанию всё включено, как у оригинала.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct AtmoSettings {
    /// «Дальний туман».
    pub distant_fog: bool,
    /// «Облака / дождь»: облака, капли и снег.
    pub clouds_rain: bool,
    /// «Морские волны»: пена прибоя.
    pub sea_waves: bool,
    /// «Анимация воды».
    pub water_anim: bool,
    /// «Блики воды».
    pub water_light: bool,
    /// «Тени облаков».
    pub cl_shades: bool,
}

impl Default for AtmoSettings {
    fn default() -> Self {
        Self {
            distant_fog: true,
            clouds_rain: true,
            sea_waves: true,
            water_anim: true,
            water_light: true,
            cl_shades: true,
        }
    }
}

impl AtmoSettings {
    fn slot(&mut self, name: &str) -> Option<&mut bool> {
        Some(match name {
            "distant_fog" => &mut self.distant_fog,
            "clouds_rain" => &mut self.clouds_rain,
            "sea_waves" => &mut self.sea_waves,
            "water_anim" => &mut self.water_anim,
            "water_light" => &mut self.water_light,
            "cl_shades" => &mut self.cl_shades,
            _ => return None,
        })
    }

    /// Значение переключателя по имени контрола `prefs.in2`; `None` — не атмосфера.
    pub fn get(&self, name: &str) -> Option<bool> {
        let mut c = *self;
        c.slot(name).map(|v| *v)
    }

    /// Щелчок по переключателю; `false` — имя не наше.
    pub fn toggle(&mut self, name: &str) -> bool {
        match self.slot(name) {
            Some(v) => {
                *v = !*v;
                info!("q26: настройка {name} = {}", *v);
                true
            }
            None => false,
        }
    }
}

/// Погода над стратегической картой сейчас.
#[derive(Resource, Debug, Default)]
pub struct WeatherNow {
    pub weather: MapWeather,
    /// Отладка Shift+W: погода стоит, броски эпох не действуют.
    pub forced: Option<MapWeather>,
    pub epoch: Option<u64>,
    /// Пасмурность, плавно догоняет погоду (0…1) — шейдер земли и облака.
    pub overcast: f32,
}

#[derive(Resource)]
struct AtmoPending(Handle<RawBytes>);

/// Листы `particles.in2` и их картинки (загружены — ресурс есть). Берёт и боевой вид (Q16).
#[derive(Resource)]
pub(crate) struct AtmoAssets {
    pub(crate) defs: ParticleDefs,
    images: HashMap<String, Handle<Image>>,
}

impl AtmoAssets {
    pub(crate) fn image(&self, file: &str) -> Handle<Image> {
        self.images.get(file).cloned().unwrap_or_default()
    }
}

#[derive(Component)]
struct AtmoRoot;

/// Верх полосы дальнего тумана на экране.
const FOG_TOP: f32 = -68.0;

#[derive(Component)]
struct FogBand;

#[derive(Component)]
struct Haze;

#[derive(Component)]
struct WeatherLabel {
    until: f32,
}

/// Капля или снежинка (виртуальные px, y вниз).
#[derive(Component)]
struct Particle {
    pos: Vec2,
    vel: Vec2,
    /// Снег: амплитуда и фаза покачивания.
    sway: f32,
    phase: f32,
    /// Дождь: где капля «долетает» до земли (y), там — всплеск.
    land_y: f32,
    splash: bool,
}

/// Всплеск из пула: кадр 0…4 столбика `plok_*`.
#[derive(Component)]
struct Splash {
    t: f32,
    sheet: usize,
}

// ---------------------------------------------------------------- загрузка

fn start_atmo_loading(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(AtmoPending(assets.load("data/particles.json")));
}

fn finish_atmo_loading(
    mut commands: Commands,
    pending: Option<Res<AtmoPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
) {
    let Some(p) = pending else { return };
    if matches!(assets.get_load_state(&p.0), Some(LoadState::Failed(_))) {
        error!("атмосфера: не загрузился data/particles.json");
        commands.remove_resource::<AtmoPending>();
        return;
    }
    let Some(bytes) = raw.get(&p.0) else { return };
    commands.remove_resource::<AtmoPending>();
    let defs = match ParticleDefs::from_json(&bytes.0) {
        Ok(d) => d,
        Err(e) => {
            error!("атмосфера: {e}");
            return;
        }
    };
    let images: HashMap<String, Handle<Image>> = defs
        .files()
        .into_iter()
        .map(|f| (f.to_owned(), nearest(&assets, f)))
        .collect();
    let a = AtmoAssets { defs, images };

    let root = commands
        .spawn((
            AtmoRoot,
            Transform::from_xyz(0.0, 0.0, Z_ATMO),
            Visibility::Hidden,
        ))
        .id();
    // полоса дальнего тумана по верху экрана, растянута на ширину 1024
    let mut fog = Sprite::from_image(a.image(&a.defs.fog.file));
    fog.custom_size = Some(Vec2::new(BASE_W, a.defs.fog.size[1] as f32));
    commands.spawn((
        ChildOf(root),
        FogBand,
        fog,
        Anchor::TOP_LEFT,
        // полоса уходит за верх экрана: яркость по высоте совпадает с кадром `22`
        Transform::from_translation(virtual_to_world(Vec2::new(0.0, FOG_TOP)).extend(0.3)),
    ));
    commands.spawn((
        ChildOf(root),
        Haze,
        Sprite::from_color(
            Color::srgba(0.82, 0.84, 0.86, 0.0),
            Vec2::splat(16_384.0),
        ),
        Transform::from_xyz(0.0, 0.0, 0.2),
    ));
    // пул всплесков
    for i in 0..SPLASHES {
        let sheet = i % a.defs.drop_images.len();
        let s = &a.defs.drop_images[sheet];
        let mut sprite = atlas_sprite(&a.image(&s.file), s.frame_rect(0, 0));
        sprite.color = Color::srgba(1.0, 1.0, 1.0, s.opacity());
        commands.spawn((
            ChildOf(root),
            Splash { t: 1.0, sheet },
            sprite,
            Transform::from_xyz(0.0, 0.0, 0.05),
            Visibility::Hidden,
        ));
    }
    commands.spawn((
        ChildOf(root),
        WeatherLabel { until: 0.0 },
        BitmapText::new("", "tooltips")
            .color(Color::srgb(0.97, 0.93, 0.78))
            .shadow(Color::srgba(0.0, 0.0, 0.0, 0.9))
            .align(Align::Center)
            .width(600.0),
        Transform::from_translation(virtual_to_world(Vec2::new(212.0, 92.0)).extend(0.9)),
        Visibility::Hidden,
    ));
    info!(
        "атмосфера: частиц {} в воздухе, всплесков {}, туман {}×{}",
        a.defs.images.len(),
        a.defs.drop_images.len(),
        a.defs.fog.size[0],
        a.defs.fog.size[1]
    );
    commands.insert_resource(a);
}

// ---------------------------------------------------------------- погода

fn strat_active(session: Option<&Session>, front: &Front) -> bool {
    session.is_some_and(|s| !s.political) && !front.visible()
}

/// Shift+W — отладочный цикл погоды (ясно → дождь → снег → туман).
fn debug_weather_key(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut now: ResMut<WeatherNow>,
    mut label: Query<(&mut WeatherLabel, &mut BitmapText)>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if !(shift && keys.just_pressed(KeyCode::KeyW)) {
        return;
    }
    let next = now.forced.unwrap_or(now.weather).next();
    now.forced = Some(next);
    let msg = format!("Погода: {} (Shift+W)", next.ru());
    info!("q26: {msg}");
    for (mut l, mut t) in &mut label {
        l.until = time.elapsed_secs() + LABEL_SECS;
        t.text = msg.clone();
    }
}

/// Погода эпохи: бросок `Stream::Atmosphere` от сида и климата провинции в центре вида.
#[allow(clippy::too_many_arguments)]
fn update_weather(
    time: Res<Time>,
    mut now: ResMut<WeatherNow>,
    world: Option<Res<SimWorldRes>>,
    strat: Option<Res<StratWorld>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    cam: Res<MapCam>,
) {
    let target = if let Some(f) = now.forced {
        f
    } else if let (Some(world), Some(strat), Some(data), Some(session)) =
        (world, strat, data, session.as_deref())
    {
        if session.political {
            now.weather
        } else {
            let epoch = weather_epoch(world.0.clock.game_ms);
            let climate = strat
                .province_at(cam.0.center)
                .and_then(|p| data.world.province(p))
                .and_then(|p| p.climate.clone());
            let w = roll_weather(world.0.seed, epoch, climate.as_deref());
            if now.epoch != Some(epoch) || w != now.weather {
                if now.epoch != Some(epoch) {
                    info!(
                        "q26: погода эпохи {epoch} — {} (климат {})",
                        w.ru(),
                        climate.as_deref().unwrap_or("умеренный")
                    );
                }
                now.epoch = Some(epoch);
            }
            w
        }
    } else {
        MapWeather::Clear
    };
    now.weather = target;
    // пасмурность догоняет погоду за ~2 с
    let goal = target.overcast();
    let k = (time.delta_secs() * 1.5).min(1.0);
    now.overcast += (goal - now.overcast) * k;
    if (goal - now.overcast).abs() < 1e-3 {
        now.overcast = goal;
    }
}

// ---------------------------------------------------------------- частицы

/// Простой генератор для разброса частиц (вид, не симуляция — детерминизм не нужен).
pub(crate) fn rnd(state: &mut u64) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 40) as f32 / (1u64 << 24) as f32
}

/// Скорость (виртуальные px/с, y вниз), кадр листа и покачивание частицы. Дождь: столбец листа —
/// наклон струи по ветру облаков, скорость по размеру (0 — крупные, ближние); снег — снос ветром
/// и покачивание. Общее для карты и поля боя (Q16).
pub(crate) fn particle_motion(
    sheet: &ParticleSheet,
    size: usize,
    snow: bool,
    seed: &mut u64,
) -> (Vec2, [u32; 4], f32) {
    if snow {
        let fall = 38.0 + rnd(seed) * 46.0;
        (
            Vec2::new(WIND.x * 0.8, fall),
            sheet.frame_rect(0, 0),
            8.0 + rnd(seed) * 16.0,
        )
    } else {
        let slope = WIND.x / (WIND.x + WIND.y * 10.0); // ≈ 0,26: струи чуть вправо, как дрейф облаков
        let col = rain_column(slope);
        let speed = RAIN_SPEED[size.min(2)] * (0.9 + rnd(seed) * 0.2);
        (
            Vec2::new(speed * (col as f32 - 2.0) * 0.33, speed),
            sheet.frame_rect(col, (rnd(seed) * sheet.rows as f32) as u32),
            0.0,
        )
    }
}

fn spawn_particle(
    commands: &mut Commands,
    root: Entity,
    a: &AtmoAssets,
    sheet: &ParticleSheet,
    size: usize,
    snow: bool,
    seed: &mut u64,
    screen: Vec2,
) {
    let pos = Vec2::new(rnd(seed), rnd(seed)) * screen;
    let (vel, rect, sway) = particle_motion(sheet, size, snow, seed);
    let mut sprite = atlas_sprite(&a.image(&sheet.file), rect);
    sprite.color = Color::srgba(1.0, 1.0, 1.0, sheet.opacity());
    commands.spawn((
        ChildOf(root),
        Particle {
            pos,
            vel,
            sway,
            phase: rnd(seed) * std::f32::consts::TAU,
            land_y: rnd(seed) * screen.y,
            splash: !snow && size == 0,
        },
        sprite,
        Anchor::TOP_LEFT,
        Transform::from_translation(
            screen_to_world(pos, screen).extend(0.1 + 0.01 * (2 - size.min(2)) as f32),
        ),
    ));
}

/// Пересоздаёт частицы при смене погоды или переключателя «Облака / дождь».
#[allow(clippy::too_many_arguments)]
fn sync_particles(
    mut commands: Commands,
    a: Option<Res<AtmoAssets>>,
    now: Res<WeatherNow>,
    settings: Res<AtmoSettings>,
    root: Option<Single<Entity, With<AtmoRoot>>>,
    particles: Query<Entity, With<Particle>>,
    cam: Res<MapCam>,
    mut last: Local<Option<(MapWeather, bool, Vec2)>>,
    mut seed: Local<u64>,
) {
    let (Some(a), Some(root)) = (a, root) else {
        return;
    };
    let key = (now.weather, settings.clouds_rain, cam.0.screen);
    if *last == Some(key) {
        return;
    }
    *last = Some(key);
    for e in &particles {
        commands.entity(e).despawn();
    }
    if !settings.clouds_rain || !now.weather.precipitation() {
        return;
    }
    if *seed == 0 {
        *seed = 0x9e37_79b9_7f4a_7c15;
    }
    let snow = now.weather == MapWeather::Snow;
    let sheets: Vec<&ParticleSheet> = a.defs.air(snow).collect();
    // плотность — как на экране 1024×768
    let screen = cam.0.screen;
    let n = (particle_count(now.weather) as f32 * screen.x * screen.y / (BASE_W * BASE_H)) as usize;
    for i in 0..n {
        // дождь: поровну крупных, средних, мелких; снег — по записям particles.in2 (snow2 — дважды)
        let k = i % sheets.len();
        spawn_particle(&mut commands, *root, &a, sheets[k], k, snow, &mut seed, screen);
    }
    info!("q26: частиц {n} ({})", now.weather.ru());
}

#[allow(clippy::too_many_arguments)]
fn move_particles(
    time: Res<Time>,
    a: Option<Res<AtmoAssets>>,
    cam: Res<MapCam>,
    strat: Option<Res<StratWorld>>,
    mut particles: Query<(&mut Particle, &mut Transform), Without<Splash>>,
    mut splashes: Query<
        (&mut Splash, &mut Sprite, &mut Transform, &mut Visibility),
        Without<Particle>,
    >,
    mut next: Local<usize>,
    mut seed: Local<u64>,
) {
    let Some(a) = a else { return };
    if *seed == 0 {
        *seed = 0x2545_f491_4f6c_dd1d;
    }
    let dt = time.delta_secs().min(0.1);
    let t = time.elapsed_secs();
    let mut land: Vec<Vec2> = Vec::new();
    let Vec2 { x: w, y: h } = cam.0.screen;
    for (mut p, mut tf) in &mut particles {
        let v = p.vel;
        p.pos += v * dt;
        let mut x = p.pos.x;
        if p.sway > 0.0 {
            x += (t * 1.3 + p.phase).sin() * p.sway;
        }
        if p.vel.y > 200.0 && p.pos.y > p.land_y {
            if p.splash {
                land.push(p.pos + Vec2::new(4.0, 12.0));
            }
            p.pos.y = -20.0 - rnd(&mut seed) * 60.0;
            p.pos.x = rnd(&mut seed) * w;
            p.land_y = 40.0 + rnd(&mut seed) * (h - 40.0);
        } else if p.pos.y > h + 10.0 {
            p.pos.y -= h + 20.0;
        }
        p.pos.x = p.pos.x.rem_euclid(w);
        tf.translation =
            screen_to_world(Vec2::new(x.rem_euclid(w), p.pos.y), cam.0.screen).extend(tf.translation.z);
    }
    if land.is_empty() || splashes.is_empty() {
        return;
    }
    // всплеск: вода или суша под точкой экрана (клетка realms.dt)
    let total = splashes.iter().count();
    for at in land {
        let water = strat.as_ref().is_some_and(|s| {
            let w = strat_to_world(cam.0.virtual_to_map(at));
            s.grids
                .realms
                .is_sea((w.x / 16.0).floor() as i64, (w.y / 16.0).floor() as i64)
        });
        let want: Vec<usize> = a
            .defs
            .drop_images
            .iter()
            .enumerate()
            .filter(|(_, s)| s.on_water == water)
            .map(|(i, _)| i)
            .collect();
        let sheet = want[(rnd(&mut seed) * want.len() as f32) as usize % want.len().max(1)];
        let idx = *next % total;
        *next += 1;
        if let Some((mut s, mut sprite, mut tf, mut vis)) = splashes.iter_mut().nth(idx) {
            let d = &a.defs.drop_images[sheet];
            s.t = 0.0;
            s.sheet = sheet;
            sprite.image = a.image(&d.file);
            sprite.rect = Some(rect(d.frame_rect(0, 0)));
            sprite.color = Color::srgba(1.0, 1.0, 1.0, d.opacity());
            tf.translation = screen_to_world(at, cam.0.screen).extend(tf.translation.z);
            *vis = Visibility::Inherited;
        }
    }
}

pub(crate) fn rect(r: [u32; 4]) -> Rect {
    Rect::new(
        r[0] as f32,
        r[1] as f32,
        (r[0] + r[2]) as f32,
        (r[1] + r[3]) as f32,
    )
}

fn animate_splashes(
    time: Res<Time>,
    a: Option<Res<AtmoAssets>>,
    mut q: Query<(&mut Splash, &mut Sprite, &mut Visibility)>,
) {
    let Some(a) = a else { return };
    let dt = time.delta_secs();
    for (mut s, mut sprite, mut vis) in &mut q {
        if *vis == Visibility::Hidden {
            continue;
        }
        let d = &a.defs.drop_images[s.sheet];
        s.t += dt;
        let frame = (s.t * SPLASH_FPS) as u32;
        if frame >= d.rows {
            *vis = Visibility::Hidden;
            continue;
        }
        sprite.rect = Some(rect(d.frame_rect(0, frame)));
    }
}

// ---------------------------------------------------------------- туман, облака, видимость

#[allow(clippy::too_many_arguments)]
fn update_overlays(
    time: Res<Time>,
    now: Res<WeatherNow>,
    settings: Res<AtmoSettings>,
    session: Option<Res<Session>>,
    front: Res<Front>,
    cam: Res<MapCam>,
    mut root: Query<&mut Visibility, With<AtmoRoot>>,
    mut fog: Query<(&mut Sprite, &mut Transform), (With<FogBand>, Without<Haze>)>,
    mut hazes: Query<&mut Sprite, (With<Haze>, Without<FogBand>)>,
    mut label: Query<(&WeatherLabel, &mut Visibility), Without<AtmoRoot>>,
) {
    let on = strat_active(session.as_deref(), &front);
    for mut v in &mut root {
        let want = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    }
    if !on {
        return;
    }
    let w = now.weather;
    // полоса wv_fog: своя альфа ≈ 48 % сверху; сила > 1 — дорисовываем пеленой
    let strength = if settings.distant_fog {
        fog_strength(cam.0.zoom, w)
    } else {
        0.0
    };
    for (mut s, mut tf) in &mut fog {
        // полоса — по верху экрана во всю его ширину
        let screen = cam.0.screen;
        let size = s.custom_size.map(|z| Vec2::new(screen.x, z.y));
        if s.custom_size != size {
            s.custom_size = size;
        }
        let at = screen_to_world(Vec2::new(0.0, FOG_TOP), screen).extend(tf.translation.z);
        tf.set_if_neq(Transform::from_translation(at));
        let c = Color::srgba(1.0, 1.0, 1.0, strength.min(1.0));
        if s.color != c {
            s.color = c;
        }
    }
    let h = haze(w) + (strength - 1.0).max(0.0) * 0.12;
    for mut s in &mut hazes {
        let c = Color::srgba(0.80, 0.82, 0.85, h);
        if s.color != c {
            s.color = c;
        }
    }
    let t = time.elapsed_secs();
    for (l, mut v) in &mut label {
        let want = if t < l.until {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    }
}

/// Облака: «Облака / дождь» и «Тени облаков»; в непогоду облака серее и плотнее, тени темнее.
fn update_clouds(
    now: Res<WeatherNow>,
    settings: Res<AtmoSettings>,
    mut q: Query<(&CloudPart, &mut Sprite, &mut Visibility)>,
) {
    let oc = now.overcast;
    for (part, mut sprite, mut vis) in &mut q {
        let show = settings.clouds_rain && (!part.shadow || settings.cl_shades);
        let want = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
        let c = if part.shadow {
            Color::srgba(1.0, 1.0, 1.0, (part.alpha * (1.0 + 0.35 * oc)).min(1.0))
        } else {
            let g = 1.0 - 0.42 * oc;
            Color::srgba(g, g, g * 1.03, (part.alpha + 0.05 * oc).min(1.0))
        };
        if sprite.color != c {
            sprite.color = c;
        }
    }
}

/// Кружки переключателей «Графики» в окне настроек — по [`AtmoSettings`].
fn sync_pref_radios(settings: Res<AtmoSettings>, mut q: Query<(&PrefRadio, &mut Sprite)>) {
    for (r, mut sprite) in &mut q {
        let Some(on) = settings.get(&r.0) else {
            continue;
        };
        let frame = if on { 1.0 } else { 0.0 };
        let want = Some(Rect::new(0.0, frame * 16.0, 17.0, frame * 16.0 + 16.0));
        if sprite.rect != want {
            sprite.rect = want;
        }
    }
}

/// Странице: игра готова рисовать меню — снять заставку `main preview` (`web/index.html`, атрибут
/// `data-koh-ready` у `<html>`).
fn signal_ready(
    data: Option<Res<GameData>>,
    layouts: Option<Res<super::front::FrontLayouts>>,
    roots: Query<&Children, With<super::front::FrontRoot>>,
    sprites: Query<&Sprite>,
    assets: Res<AssetServer>,
    mut done: Local<bool>,
) {
    if *done || data.is_none() {
        return;
    }
    if !super::front::quick_play() {
        // заставку снимаем, когда экран меню собран и его картинки догрузились (иначе на миг видна
        // карта с надписями меню поверх)
        let loaded = |s: &Sprite| {
            matches!(
                assets.load_state(&s.image),
                LoadState::Loaded | LoadState::Failed(_)
            )
        };
        let shown = !roots.is_empty()
            && roots
                .iter()
                .flatten()
                .all(|&c| sprites.get(c).map_or(true, loaded));
        if layouts.is_none() || !shown {
            return;
        }
    }
    *done = true;
    info!("q26: игра готова — заставка снята");
    #[cfg(target_arch = "wasm32")]
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = root.set_attribute("data-koh-ready", "1");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_toggle_by_prefs_name() {
        let mut s = AtmoSettings::default();
        assert_eq!(s.get("distant_fog"), Some(true));
        assert!(s.toggle("distant_fog"));
        assert_eq!(s.get("distant_fog"), Some(false));
        assert!(s.toggle("cl_shades"));
        assert!(!s.cl_shades);
        // музыка и автосохранение — не атмосфера
        assert_eq!(s.get("music"), None);
        assert!(!s.toggle("music"));
        // все переключатели «Графики» из particles.json — наши
        let d = ParticleDefs::from_json(
            &std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("web/assets/data/particles.json"),
            )
            .unwrap(),
        )
        .unwrap();
        for p in &d.prefs {
            assert!(AtmoSettings::default().get(p).is_some(), "{p}");
        }
    }

    #[test]
    fn rnd_stays_in_unit_range() {
        let mut s = 0x1234_5678u64;
        for _ in 0..1000 {
            let v = rnd(&mut s);
            assert!((0.0..1.0).contains(&v));
        }
    }
}
