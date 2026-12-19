//! Текстуры стратегической карты для шейдеров `strat_ground.wgsl` и `strat_trees.wgsl` — чистые функции
//! (данные → байты), Bevy-обёртка в `game::strat`.
//!
//! * массив текстур земли 640 × 360 (мипы): 320 × 180 — плиткой 2 × 2, 640 × 360 — как есть, прочие — ближайшим
//!   целым повтором (см. [`array_layer`]); вода — свой массив 192 × 114 × 60 кадров;
//! * атлас тайлов (ячейки 64 × 36): дороги 1…33, берега 1…24, реки 1…52;
//! * листы деревьев: 25 слоёв (5 наборов × 5 вариантов) 320 × 192, кадр 60 × 60 в ячейке 64 × 64;
//! * сетки: вершины (RG: слой текстуры, свет), клетки (RGBA: провинция, дорога, дерево), клетки 64 px (RGBA: берег, река, прибой, фаза);
//! * LUT 256 × 1: код провинции → цвет государства на политкарте и его номер.

use super::raster::{Rgba, array_layer, layer_major, mip_chain, recolor};
use crate::data::strat::StratDefs;
use crate::data::world::PeriodSetup;
use crate::data::worldmap::{CELLS, SEA_BASE, VERTS, WorldGrids};

/// Размер слоя массива текстур земли.
pub const TERRAIN_LAYER: (u32, u32) = (640, 360);
pub const TERRAIN_MIPS: u32 = 5;
/// Номер «слоя» глубокой/мелкой воды в вершинной сетке (вода — отдельный массив).
pub const WATER_DEEP: u8 = 250;
pub const WATER_SHALLOW: u8 = 251;
/// `idx` воды в `Defs/Terrain/World`.
const IDX_WATER_DEEP: u8 = 87;
const IDX_WATER_SHALLOW: u8 = 90;
pub const WATER_FRAMES: u32 = 30;
pub const WATER_MIPS: u32 = 3;
/// Атлас тайлов: ячейка, столбцов, первые ячейки групп (как в `strat_ground.wgsl`).
pub const TILE: (u32, u32) = (64, 36);
pub const TILE_COLS: u32 = 11;
pub const TILE_ROWS: u32 = 10;
pub const TILE_MIPS: u32 = 3;
pub const ROAD0: u32 = 0;
pub const SHORE0: u32 = 33;
pub const RIVER0: u32 = 57;
/// Листы деревьев.
pub const TREE_SHEET: (u32, u32) = (320, 192);
pub const TREE_FRAME: u32 = 64;
pub const TREE_MIPS: u32 = 4;

/// Массив текстур (или одна текстура, `layers = 1`) с мипами, байты — `LayerMajor`.
#[derive(Debug, Clone)]
pub struct ArrayTex {
    pub w: u32,
    pub h: u32,
    pub layers: u32,
    pub mips: u32,
    pub data: Vec<u8>,
}

fn array_of(layers: Vec<Rgba>, mips: u32) -> ArrayTex {
    let (w, h, n) = (layers[0].w, layers[0].h, layers.len() as u32);
    let chains: Vec<Vec<Rgba>> = layers.into_iter().map(|l| mip_chain(l, mips)).collect();
    ArrayTex {
        w,
        h,
        layers: n,
        mips,
        data: layer_major(&chains),
    }
}

/// Текстуры земли → (массив земли, массив воды, слой по `idx`: 0…N−1, 250/251 — вода).
/// `image(path)` отдаёт загруженную картинку `strat/terrain/t<idx>.png`.
pub fn terrain_arrays(
    defs: &StratDefs,
    image: impl Fn(&str) -> Option<Rgba>,
) -> Result<(ArrayTex, ArrayTex, [u8; 256]), String> {
    let mut layer_of = [0u8; 256];
    let mut layers = Vec::new();
    let mut water = Vec::new();
    let (lw, lh) = TERRAIN_LAYER;
    for idx in defs.terrain_indices() {
        let t = &defs.terrain[&idx.to_string()];
        let img = image(&t.file).ok_or_else(|| format!("нет {}", t.file))?;
        if idx == IDX_WATER_DEEP || idx == IDX_WATER_SHALLOW {
            continue;
        }
        layer_of[idx as usize] = layers.len() as u8;
        layers.push(array_layer(&img, lw, lh));
    }
    for (idx, code) in [
        (IDX_WATER_DEEP, WATER_DEEP),
        (IDX_WATER_SHALLOW, WATER_SHALLOW),
    ] {
        let t = defs
            .terrain
            .get(&idx.to_string())
            .ok_or_else(|| format!("нет воды idx {idx}"))?;
        let img = image(&t.file).ok_or_else(|| format!("нет {}", t.file))?;
        let (fw, fh) = (t.size[0], t.size[1]);
        if t.frames != WATER_FRAMES || img.w != fw || img.h != fh * WATER_FRAMES {
            return Err(format!("{}: ждали {WATER_FRAMES} кадров {fw}×{fh}", t.file));
        }
        for k in 0..WATER_FRAMES {
            water.push(img.crop(0, k * fh, fw, fh));
        }
        layer_of[idx as usize] = code;
    }
    if layers.is_empty() {
        return Err("нет текстур земли".into());
    }
    Ok((
        array_of(layers, TERRAIN_MIPS),
        array_of(water, WATER_MIPS),
        layer_of,
    ))
}

/// Атлас тайлов дорог, берегов и рек (из атласа объектов, ключи `road_N`, `shore_N`, `river_N`).
pub fn tile_atlas(defs: &StratDefs, objects: &Rgba) -> ArrayTex {
    let (cw, ch) = TILE;
    let mut atlas = Rgba::new(cw * TILE_COLS, ch * TILE_ROWS);
    for (prefix, first, count) in [
        ("road", ROAD0, 33),
        ("shore", SHORE0, 24),
        ("river", RIVER0, 52),
    ] {
        for v in 1..=count {
            let Some(s) = defs.sprites.get(&format!("{prefix}_{v}")) else {
                continue;
            };
            let [x, y, w, h] = s.rect;
            let cell = first + v - 1;
            let tile = objects.crop(x, y, w.min(cw), h.min(ch));
            atlas.paste(
                &tile,
                ((cell % TILE_COLS) * cw) as i32,
                ((cell / TILE_COLS) * ch) as i32,
            );
        }
    }
    array_of(vec![atlas], TILE_MIPS)
}

/// Листы деревьев (слой = (набор − 1) × 5 + вариант) и точки привязки наборов 1…5.
pub fn tree_sheets(defs: &StratDefs, objects: &Rgba) -> Result<(ArrayTex, [[f32; 2]; 6]), String> {
    let mut layers = Vec::new();
    let mut origins = [[25.0, 35.0]; 6];
    for kind in 1..=5u8 {
        for variant in 0..5u8 {
            let s = defs
                .tree_sprite(kind, variant)
                .ok_or_else(|| format!("нет листа деревьев {kind}/{variant}"))?;
            let [x, y, w, h] = s.rect;
            let (fw, fh) = (w / s.cols.max(1), h / s.rows.max(1));
            let mut sheet = Rgba::new(TREE_SHEET.0, TREE_SHEET.1);
            for r in 0..s.rows.min(3) {
                for c in 0..s.cols.min(5) {
                    let frame = objects.crop(x + c * fw, y + r * fh, fw.min(60), fh.min(60));
                    sheet.paste(&frame, (c * TREE_FRAME) as i32, (r * TREE_FRAME) as i32);
                }
            }
            layers.push(sheet);
            if variant == 0 {
                origins[kind as usize] = [s.origin[0] as f32, s.origin[1] as f32];
            }
        }
    }
    Ok((array_of(layers, TREE_MIPS), origins))
}

/// Вершинная сетка для шейдера: RG8 1793² (слой текстуры, свет).
pub fn vertex_texture(g: &WorldGrids, layer_of: &[u8; 256]) -> Vec<u8> {
    let mut out = Vec::with_capacity(VERTS * VERTS * 2);
    for (&t, &l) in g.textures.data.iter().zip(&g.light.data) {
        out.push(layer_of[t as usize]);
        out.push(l);
    }
    out
}

/// Сетка клеток: RGBA8 1792² (код провинции, тайл дороги, дерево, 0).
pub fn cell_texture(g: &WorldGrids) -> Vec<u8> {
    let mut out = Vec::with_capacity(CELLS * CELLS * 4);
    for y in 0..CELLS {
        for x in 0..CELLS {
            out.extend([
                g.realms.data[y * CELLS + x],
                g.roads.get(x, y),
                g.trees.get(x, y),
                0,
            ]);
        }
    }
    out
}

/// Сетка клеток 64 px: RGBA8 448² (берег, река, прибой, фаза прибоя). Прибой (Q26) — столбец листа пены + 1
/// (0 — нет): в клетке, где среди её 5 × 5 вершин есть и вода (`water deep`/`water shallow`), и суша, волна
/// катится от воды к суше ([`super::atmosphere::shore_wave`], окно 9 × 9); фаза — хеш клетки, чтобы волны
/// не шли в ногу.
pub fn coarse_texture(g: &WorldGrids) -> Vec<u8> {
    let side = g.shores.side;
    let step = (VERTS - 1) / side; // 4 вершины на клетку 64 px
    let mut out = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            // берег — в своих 5 × 5 вершинах есть и вода, и суша; направление — по окну 9 × 9 вокруг
            // (плавнее: 5 × 5 даёт лишь 13 направлений из 32)
            let mut water = [[false; 9]; 9];
            for (j, row) in water.iter_mut().enumerate() {
                for (i, w) in row.iter_mut().enumerate() {
                    let vx = (x * step + i).saturating_sub(2);
                    let vy = (y * step + j).saturating_sub(2);
                    let t = g.textures.get(vx, vy);
                    *w = t == IDX_WATER_DEEP || t == IDX_WATER_SHALLOW;
                }
            }
            let inner = water[2..7].iter().flat_map(|r| &r[2..7]);
            let (wet, dry) = inner.fold((false, false), |(a, b), &w| (a || w, b || !w));
            let wave = if wet && dry {
                super::atmosphere::shore_wave(&water).map_or(0, |d| d + 1)
            } else {
                0
            };
            let phase = (x as u32)
                .wrapping_mul(73_856_093)
                .wrapping_add((y as u32).wrapping_mul(19_349_663))
                .wrapping_shr(7) as u8;
            out.extend([g.shores.get(x, y), g.rivers.get(x, y), wave, phase]);
        }
    }
    out
}

/// LUT владельцев: 256 × RGBA8 — цвет государства на политкарте (`polit_color`) и его номер + 1.
pub fn kingdom_lut(setup: &PeriodSetup) -> Vec<u8> {
    let mut out = vec![0u8; 256 * 4];
    for code in 1..SEA_BASE {
        if let Some(k) = setup.owner_index(code) {
            let c = setup.kingdoms[k].polit_color;
            out[code as usize * 4..code as usize * 4 + 4].copy_from_slice(&[
                c[0],
                c[1],
                c[2],
                (k + 1).min(255) as u8,
            ]);
        }
    }
    out
}

/// Анимированный флаг государства (столбик из `frames` кадров): полотнище (столбец 0 листа) в рампе
/// `color1`, фигура `ornament` (столбец `ornament`, 0 — без фигуры) в рампе `color2` — как герб (Q3).
pub fn kingdom_flag(
    sheet: &Rgba,
    wmap: &Rgba,
    row: (u32, u32, u32, u32),
    ramps: &[Vec<[u8; 3]>],
    color1: u8,
    color2: u8,
    ornament: u8,
) -> Rgba {
    let (y, fw, fh, count) = row;
    let cut = |img: &Rgba, col: u32| img.crop(col * fw, y, fw, fh);
    let ramp = |c: u8| &ramps[c as usize % ramps.len()];
    let mut flag = recolor(&cut(sheet, 0), &cut(wmap, 0), ramp(color1));
    if ornament > 0 && (ornament as u32) < count {
        let shape = recolor(
            &cut(sheet, ornament as u32),
            &cut(wmap, ornament as u32),
            ramp(color2),
        );
        flag.blend(&shape, 0, 0);
    }
    flag
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::world::{Kingdom, LocalName, Period, PeriodSetup};

    fn defs() -> StratDefs {
        let json = r#"{
          "terrain": {"0": {"file": "a", "size": [320, 180], "name": "g"},
                      "13": {"file": "b", "size": [640, 360], "name": "r"},
                      "87": {"file": "w", "size": [4, 2], "frames": 30, "name": "wd"},
                      "90": {"file": "w", "size": [4, 2], "frames": 30, "name": "ws"}},
          "tree_types": {}, "objects_atlas": "", "sprites": {
            "road_1": {"origin": [0, 0], "rect": [0, 0, 16, 9]},
            "river_2": {"origin": [0, 0], "rect": [0, 0, 64, 36]}},
          "object_names": [], "objects": [], "towns_atlas": "", "towns": {}, "zones_atlas": "", "zones": {},
          "zone_list": [], "army": {"file": "", "w": "", "frame": [1, 1], "dirs": 8, "walk_rows": 1,
          "idle_rows": 1, "origin": [0, 0]}, "flags": {"file": "", "w": "",
          "army": {"y": 0, "frame": [1, 1], "frames": 1, "count": 1, "origin": [0, 0]},
          "castle": {"y": 0, "frame": [1, 1], "frames": 1, "count": 1, "origin": [0, 0]}},
          "clouds_atlas": "", "clouds": {}, "devlevels": {}
        }"#;
        StratDefs::from_json(json.as_bytes()).unwrap()
    }

    fn solid(w: u32, h: u32, v: u8) -> Rgba {
        Rgba::from_raw(w, h, vec![v; (w * h * 4) as usize]).unwrap()
    }

    #[test]
    fn terrain_layers_and_water() {
        let d = defs();
        let (t, w, layer_of) = terrain_arrays(&d, |f| {
            Some(match f {
                "a" => solid(320, 180, 10),
                "b" => solid(640, 360, 20),
                _ => solid(4, 60, 30),
            })
        })
        .unwrap();
        assert_eq!((t.w, t.h, t.layers, t.mips), (640, 360, 2, TERRAIN_MIPS));
        assert_eq!((w.w, w.h, w.layers), (4, 2, 60));
        assert_eq!(
            (layer_of[0], layer_of[13], layer_of[87], layer_of[90]),
            (0, 1, WATER_DEEP, WATER_SHALLOW)
        );
        let per_layer: u32 = (0..TERRAIN_MIPS).map(|m| (640 >> m) * (360 >> m) * 4).sum();
        assert_eq!(t.data.len() as u32, per_layer * 2);
        assert!(terrain_arrays(&d, |_| None).is_err());
    }

    #[test]
    fn tiles_land_in_their_cells() {
        let d = defs();
        let objects = solid(64, 36, 200);
        let t = tile_atlas(&d, &objects);
        assert_eq!((t.w, t.h, t.layers), (704, 360, 1));
        let base = Rgba::from_raw(704, 360, t.data[..704 * 360 * 4].to_vec()).unwrap();
        // дорога 1 — ячейка 0 (16 × 9 в углу), река 2 — ячейка 58
        assert_eq!(base.px(15, 8)[3], 200);
        assert_eq!(base.px(16, 8)[3], 0);
        let (cx, cy) = ((58 % 11) * 64, (58 / 11) * 36);
        assert_eq!(base.px(cx + 63, cy + 35)[3], 200);
    }

    #[test]
    fn lut_marks_owners() {
        let k = Kingdom {
            id: 1,
            key: "England".into(),
            name: LocalName::new("England", "Англия"),
            capital: Some(34),
            religion: "catholic".into(),
            fame: 0,
            human: false,
            provinces: vec![34],
            suzerain: None,
            polit_color: [1, 2, 3],
            polit_color_index: 0,
            color1: 0,
            color2: 0,
            ornament: 0,
            shield: 0,
            family: None,
            family_source: Default::default(),
        };
        let mut owner = vec![None; 256];
        owner[34] = Some(0);
        let setup = PeriodSetup {
            period: Period::High,
            label: LocalName::new("", ""),
            kingdoms: vec![k],
            owner,
        };
        let lut = kingdom_lut(&setup);
        assert_eq!(&lut[34 * 4..34 * 4 + 4], &[1, 2, 3, 1]);
        assert_eq!(&lut[35 * 4..35 * 4 + 4], &[0, 0, 0, 0]);
        assert_eq!(lut[SEA_BASE as usize * 4 + 3], 0);
    }

    #[test]
    fn flag_composes_shape_over_field() {
        // лист: 2 столбца 1×1, столбец 0 — поле, 1 — фигура; W = 1 везде
        let sheet = Rgba::from_raw(2, 1, vec![100, 100, 100, 255, 100, 100, 100, 255]).unwrap();
        let wmap = solid(2, 1, 255);
        let ramps = vec![vec![[255, 0, 0]; 256], vec![[0, 0, 255]; 256]];
        let f = kingdom_flag(&sheet, &wmap, (0, 1, 1, 2), &ramps, 0, 1, 1);
        assert_eq!(f.px(0, 0), [0, 0, 255, 255]);
        let plain = kingdom_flag(&sheet, &wmap, (0, 1, 1, 2), &ramps, 0, 1, 0);
        assert_eq!(plain.px(0, 0), [255, 0, 0, 255]);
    }
}
