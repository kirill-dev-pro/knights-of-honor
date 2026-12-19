//! Двор (Q9): таблицы рыцарей — 23 навыка маршала, опыт по уровням, цены обучения, приказы
//! `menu.in2`, миссии шпионов, имена и портреты; строки бонусов наместника по звёздам.
//!
//! Источники (1.05): `skills.json` (навыки, `education_costs_books`, `knight_menus`, `common`),
//! `constants.json` (`MXPBase`/`MXPInc`), `spies.json` (20 миссий), `court.json` (собирает
//! `web/prepare_court_assets.py`: имена по регионам `Maps/Europe/knights`, RU-формы имён и титулов,
//! строки двора, раскладка атласов). Формулы и флаги — `docs/SIM-KNIGHTS.md`.
//!
//! Механика на мире — [`super::knights_world`], эффекты навыков — [`super::knights_skills`],
//! миссии — [`super::knights_spies`].

use std::collections::BTreeMap;

use serde_json::Value;

use crate::data::world::Period;

use super::court::{Knight, Portrait, Special, Task};
use super::knights_spies::SpyMission;
use super::rng::{SimRng, Stream};
use super::tables::{Profession, SimTables};

/// 23 навыка маршала (`Defs/Knights/skills.in2`), в порядке файла.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Skill {
    Leadership,
    Dread,
    Swordsman,
    Archer,
    Spearman,
    Cavalry,
    Learning,
    Ballistics,
    Strategist,
    Healer,
    Conqueror,
    Admiral,
    Enforcer,
    Tactics,
    Logistics,
    Siegecraft,
    Engineering,
    Jousting,
    Endurance,
    Stalker,
    IronFist,
    Manoeuvre,
    Fanatic,
}

impl Skill {
    pub const ALL: [Skill; 23] = [
        Skill::Leadership,
        Skill::Dread,
        Skill::Swordsman,
        Skill::Archer,
        Skill::Spearman,
        Skill::Cavalry,
        Skill::Learning,
        Skill::Ballistics,
        Skill::Strategist,
        Skill::Healer,
        Skill::Conqueror,
        Skill::Admiral,
        Skill::Enforcer,
        Skill::Tactics,
        Skill::Logistics,
        Skill::Siegecraft,
        Skill::Engineering,
        Skill::Jousting,
        Skill::Endurance,
        Skill::Stalker,
        Skill::IronFist,
        Skill::Manoeuvre,
        Skill::Fanatic,
    ];

    /// id секции `skills.in2` (`leadership_m`…; у ристалищ в данных опечатка `joustling_m`).
    pub fn id(self) -> &'static str {
        match self {
            Skill::Leadership => "leadership_m",
            Skill::Dread => "dread_m",
            Skill::Swordsman => "swordsman_m",
            Skill::Archer => "archer_m",
            Skill::Spearman => "spearman_m",
            Skill::Cavalry => "cavalry_m",
            Skill::Learning => "learning_m",
            Skill::Ballistics => "ballistics_m",
            Skill::Strategist => "strategist_m",
            Skill::Healer => "healer_m",
            Skill::Conqueror => "conqueror_m",
            Skill::Admiral => "admiral_m",
            Skill::Enforcer => "enforcer_m",
            Skill::Tactics => "tactics_m",
            Skill::Logistics => "logistics_m",
            Skill::Siegecraft => "siegecraft_m",
            Skill::Engineering => "engineering_m",
            Skill::Jousting => "joustling_m",
            Skill::Endurance => "endurance_m",
            Skill::Stalker => "stalker_m",
            Skill::IronFist => "ironfist_m",
            Skill::Manoeuvre => "manuvers_m",
            Skill::Fanatic => "fanatic_m",
        }
    }

    pub fn index(self) -> usize {
        Skill::ALL.iter().position(|s| *s == self).unwrap()
    }

    /// По id из данных: `dread_m`, а также без суффикса и с написанием `kings/*.txt`
    /// (`dread`, `logistic`, `engineer`).
    pub fn parse(id: &str) -> Option<Skill> {
        let id = id.trim().to_ascii_lowercase();
        let base = id.trim_end_matches("_m");
        let base = match base {
            "logistic" => "logistics",
            "engineer" => "engineering",
            "jousting" => "joustling",
            "manoeuvre" | "maneuvers" => "manuvers",
            b => b,
        };
        Skill::ALL
            .into_iter()
            .find(|s| s.id().trim_end_matches("_m") == base)
    }
}

/// Навык из `skills.json`: RU-имя, параметры уровней, шаблон подсказки (`<L1>`, `<P1>`…).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillDef {
    pub skill: Skill,
    pub name: String,
    pub params: Vec<i64>,
    pub tooltip: String,
    pub comment: String,
}

impl SkillDef {
    /// Параметр `P<n>` (с 1), 0 — если нет.
    pub fn p(&self, n: usize) -> i64 {
        n.checked_sub(1)
            .and_then(|i| self.params.get(i))
            .copied()
            .unwrap_or(0)
    }

    /// Значение уровня 1…3 из первой тройки параметров (0 на уровне 0).
    pub fn at(&self, level: u8) -> i64 {
        if level == 0 {
            0
        } else {
            self.p(level.min(3) as usize)
        }
    }
}

/// Регион имён (`Maps/Europe/knights/<регион>.in2`): титул, раса портретов, мужские имена.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NameRegion {
    pub title: String,
    pub arab: bool,
    pub male: Vec<String>,
    pub female: Vec<String>,
}

/// Падежные формы (`eu_knights.tsv`, `titles.tsv`): base, gen, acc, dat, inst, prep (+ cap у титулов).
pub type Forms = BTreeMap<String, String>;

/// Раскладка атласов `ui/court/*.png` — нужна и UI, и генератору портретов.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PortraitSets {
    /// (первый номер, сколько): мужчины Европы, мужчины арабские, дамы Европы, дамы арабские.
    pub euro_noble: (u16, u16),
    pub arab_noble: (u16, u16),
    pub euro_lady: (u16, u16),
    pub arab_lady: (u16, u16),
}

/// Кандидаты в окне найма и состояние внедрения — интерим-правила, ждут замеров Q23c/Q13.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourtRules {
    /// Шанс шпиона из очереди занять место нового рыцаря: база + за звезду, % (`INFILTRATE_CHANCE`).
    pub infiltrate_base_pct: i64,
    pub infiltrate_per_star_pct: i64,
    /// Сколько шпион должен прождать в очереди (`INFILTRATE_WAIT`; legacy `infiltrate.in2 startup = 5`).
    pub infiltrate_min_wait_ms: u64,
    /// Контрразведка: проверка раз в `counter_check_ms`, шанс поймать каждого лазутчика =
    /// Σ по своим шпионам дома `counter_pct[звёзды]`, 5★ — всегда (FAQ; `COUNTER_SPY`).
    pub counter_check_ms: u64,
    pub counter_pct: [i64; 6],
    /// Выкуп = цена найма + за звезду / уровень (`RANSOM_PRICE`).
    pub ransom_per_star: i64,
    /// Пытка: шанс смерти и признания шпиона, % (`TORTURE`), потеря Силы (`TORTURE_KP`).
    pub torture_death_pct: i64,
    pub torture_confess_pct: i64,
    pub torture_kp: i64,
    /// Сколько кандидатов предлагает окно найма (`HIRE_CANDIDATES`).
    pub candidates: usize,
}

impl Default for CourtRules {
    fn default() -> Self {
        Self {
            infiltrate_base_pct: 20,
            infiltrate_per_star_pct: 10,
            infiltrate_min_wait_ms: 60_000,
            counter_check_ms: 60_000,
            counter_pct: [5, 10, 15, 25, 40, 100],
            ransom_per_star: 250,
            torture_death_pct: 20,
            torture_confess_pct: 50,
            torture_kp: 1,
            candidates: 3,
        }
    }
}

/// Максимум уровней маршала: 6 навыков × 3 уровня.
pub const MAX_SKILLS: usize = 6;
pub const MAX_SKILL_LEVEL: u8 = 3;
pub const MAX_LEVEL: u32 = (MAX_SKILLS as u32) * (MAX_SKILL_LEVEL as u32);
/// Максимум звёзд образования (`educatecosts.in2`: 5 цен).
pub const MAX_STARS: u8 = 5;

/// Таблицы двора.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnightTables {
    pub skills: Vec<SkillDef>,
    /// `MXPBase`, `MXPInc`: уровень n стоит MXPBase + MXPInc × (n − 1) опыта сверх предыдущего.
    pub mxp_base: u32,
    pub mxp_inc: u32,
    /// Опыт маршалу за убитого в бою рыцаря / принца / короля (`ExperienceNobleKill` 300,
    /// `ExperiencePrinceKill` 500, `ExperienceKingKill` 1000) — начисляет бой (Q15).
    pub xp_kill: [u32; 3],
    /// Цена n-й звезды в книгах по [`Profession::ALL`] (у маршала — нули: учится только в бою).
    pub educate: [[i64; 5]; 6],
    /// `common fame` = 2, 6, 12 и `governor` = 100, 300, 500 (`skills.in2 [common]`; смысл не
    /// раскрыт — флаг `SKILLS_COMMON`).
    pub fame: Vec<i64>,
    pub governor_common: Vec<i64>,
    /// Приказы `menu.in2`: раздел → список.
    pub menus: BTreeMap<String, Vec<String>>,
    pub missions: Vec<SpyMission>,
    pub regions: BTreeMap<String, NameRegion>,
    /// Эпоха → (ключ провинции в нижнем регистре → регион имён).
    pub region_provinces: BTreeMap<String, BTreeMap<String, String>>,
    pub name_ru: BTreeMap<String, Forms>,
    pub titles: BTreeMap<String, Forms>,
    /// Строки двора `таблица;ключ` → RU (ui_help, cmddescr, skills, skillsdescr, prisoners, spy…).
    pub texts: BTreeMap<String, String>,
    pub portraits: PortraitSets,
    pub rules: CourtRules,
}

/// Байты исходников.
pub struct KnightSources<'a> {
    pub skills: &'a [u8],
    pub constants: &'a [u8],
    pub spies: &'a [u8],
    pub court: &'a [u8],
}

impl KnightSources<'_> {
    /// Файлы в `web/assets/data/`.
    pub const FILES: [&'static str; 4] =
        ["skills.json", "constants.json", "spies.json", "court.json"];
}

fn ints(v: &Value) -> Vec<i64> {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn forms(v: &Value) -> BTreeMap<String, Forms> {
    v.as_object()
        .map(|o| {
            o.iter()
                .map(|(k, f)| {
                    let m = f
                        .as_object()
                        .map(|m| {
                            m.iter()
                                .filter_map(|(c, s)| Some((c.clone(), s.as_str()?.to_owned())))
                                .collect()
                        })
                        .unwrap_or_default();
                    (k.clone(), m)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn pair(v: &Value) -> (u16, u16) {
    let a = ints(v);
    (
        a.first().copied().unwrap_or(0) as u16,
        a.get(1).copied().unwrap_or(0) as u16,
    )
}

impl KnightTables {
    pub fn from_sources(src: &KnightSources) -> Result<Self, String> {
        let parse = |name: &str, b: &[u8]| -> Result<Value, String> {
            serde_json::from_slice(b).map_err(|e| format!("{name}: {e}"))
        };
        let skills_j = parse("skills.json", src.skills)?;
        let consts = parse("constants.json", src.constants)?;
        let spies = parse("spies.json", src.spies)?;
        let court = parse("court.json", src.court)?;

        let mut skills = Vec::new();
        let list = skills_j["marshal_skills"]
            .as_array()
            .ok_or("skills.json: нет marshal_skills")?;
        for s in Skill::ALL {
            let v = list
                .iter()
                .find(|x| x["id"].as_str() == Some(s.id()))
                .ok_or_else(|| format!("skills.json: нет навыка {}", s.id()))?;
            skills.push(SkillDef {
                skill: s,
                name: v["name"].as_str().unwrap_or(s.id()).to_owned(),
                params: ints(&v["params"]),
                tooltip: v["tooltip_template"].as_str().unwrap_or("").to_owned(),
                comment: v["designer_comment"].as_str().unwrap_or("").to_owned(),
            });
        }
        let econst = &consts["econst"];
        let mxp = |k: &str| -> Result<u32, String> {
            econst[k]
                .as_i64()
                .map(|v| v as u32)
                .ok_or_else(|| format!("constants.json: нет econst.{k}"))
        };
        let mut educate = [[0i64; 5]; 6];
        let costs = &skills_j["education_costs_books"];
        for (pi, p) in Profession::ALL.iter().enumerate() {
            if *p == Profession::Marshal {
                continue;
            }
            let key = p.econst_root().to_ascii_lowercase();
            let row = ints(&costs[key.as_str()]);
            if row.len() != 5 {
                return Err(format!(
                    "skills.json: education_costs_books.{key} — ожидалось 5 цен"
                ));
            }
            educate[pi].copy_from_slice(&row);
        }
        let menus = skills_j["knight_menus"]
            .as_object()
            .ok_or("skills.json: нет knight_menus")?
            .iter()
            .map(|(k, v)| (k.clone(), strs(v)))
            .collect();
        let missions = spies["actions"]
            .as_array()
            .ok_or("spies.json: нет actions")?
            .iter()
            .map(SpyMission::from_json)
            .collect::<Result<Vec<_>, _>>()?;

        let regions = court["regions"]
            .as_object()
            .ok_or("court.json: нет regions")?
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    NameRegion {
                        title: v["title"].as_str().unwrap_or("count").to_owned(),
                        arab: v["arab"].as_bool().unwrap_or(false),
                        male: strs(&v["male"]),
                        female: strs(&v["female"]),
                    },
                )
            })
            .collect();
        let region_provinces = court["region_provinces"]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(p, m)| {
                        let m = m
                            .as_object()
                            .map(|m| {
                                m.iter()
                                    .filter_map(|(k, r)| Some((k.clone(), r.as_str()?.to_owned())))
                                    .collect()
                            })
                            .unwrap_or_default();
                        (p.clone(), m)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let texts = court["texts"]
            .as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        let sets = &court["atlas"]["portraits"]["sets"];
        let portraits = PortraitSets {
            euro_noble: pair(&sets["euro_noble"]),
            arab_noble: pair(&sets["arab_noble"]),
            euro_lady: pair(&sets["euro_lady"]),
            arab_lady: pair(&sets["arab_lady"]),
        };
        if portraits.euro_noble.1 == 0 {
            return Err("court.json: нет портретов (atlas.portraits.sets)".into());
        }
        Ok(Self {
            skills,
            mxp_base: mxp("MXPBase")?,
            mxp_inc: mxp("MXPInc")?,
            xp_kill: [
                mxp("ExperienceNobleKill")?,
                mxp("ExperiencePrinceKill")?,
                mxp("ExperienceKingKill")?,
            ],
            educate,
            fame: ints(&skills_j["common"]["fame"]),
            governor_common: ints(&skills_j["common"]["governor"]),
            menus,
            missions,
            regions,
            region_provinces,
            name_ru: forms(&court["name_ru"]),
            titles: forms(&court["titles"]),
            texts,
            portraits,
            rules: CourtRules::default(),
        })
    }

    pub fn skill(&self, s: Skill) -> &SkillDef {
        &self.skills[s.index()]
    }

    /// RU-строка `таблица;ключ`.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.texts.get(key).map(String::as_str)
    }

    // ----------------------------------------------------------------------------------------
    // опыт маршала
    // ----------------------------------------------------------------------------------------

    /// Опыт, нужный для перехода с уровня n − 1 на n: `MXPBase + MXPInc × (n − 1)` (500, 750, 1000…).
    pub fn xp_step(&self, n: u32) -> u32 {
        self.mxp_base + self.mxp_inc * n.saturating_sub(1)
    }

    /// Суммарный опыт для уровня n (0 → 0, 1 → 500, 2 → 1250, 3 → 2250 …).
    pub fn xp_for_level(&self, n: u32) -> u32 {
        (1..=n.min(MAX_LEVEL)).map(|i| self.xp_step(i)).sum()
    }

    /// Уровень маршала по опыту (не выше 18).
    pub fn level_for_xp(&self, xp: u32) -> u32 {
        let mut n = 0;
        while n < MAX_LEVEL && xp >= self.xp_for_level(n + 1) {
            n += 1;
        }
        n
    }

    // ----------------------------------------------------------------------------------------
    // обучение
    // ----------------------------------------------------------------------------------------

    /// Цена следующей звезды в книгах (`None` — маршал или уже 5★).
    pub fn educate_cost(&self, k: &Knight) -> Option<i64> {
        if k.profession == Profession::Marshal || k.stars >= MAX_STARS {
            return None;
        }
        let pi = Profession::ALL
            .iter()
            .position(|p| *p == k.profession)
            .unwrap();
        Some(self.educate[pi][k.stars as usize])
    }

    // ----------------------------------------------------------------------------------------
    // приказы
    // ----------------------------------------------------------------------------------------

    /// Раздел `menu.in2` для своего рыцаря.
    pub fn menu_key(k: &Knight) -> &'static str {
        if matches!(k.task, Task::Imprisoned { .. }) {
            return "prisoner_there";
        }
        match k.special {
            Special::Pope => return "pope",
            Special::Patriarch => return "patriarch",
            Special::Crusader => return "crusader",
            Special::None => {}
        }
        match k.profession {
            Profession::Marshal => "marshal",
            Profession::Merchant => "trader",
            Profession::Cleric => "cleric",
            Profession::Landlord => "farmer",
            Profession::Builder => "builder",
            Profession::Spy => "spy",
        }
    }

    /// Приказы своего рыцаря (`menu.in2`).
    pub fn orders(&self, k: &Knight) -> &[String] {
        self.menus
            .get(Self::menu_key(k))
            .map_or(&[], |v| v.as_slice())
    }

    /// Приказы над пленником в нашей тюрьме.
    pub fn prisoner_orders(&self) -> &[String] {
        self.menus
            .get("prisoner_here")
            .map_or(&[], |v| v.as_slice())
    }

    // ----------------------------------------------------------------------------------------
    // имена и портреты
    // ----------------------------------------------------------------------------------------

    /// Регион имён провинции (`regions_<эпоха>.ini`); нет — `default`.
    pub fn region_of(&self, period: Period, province_key: &str) -> &str {
        self.region_provinces
            .get(period.key())
            .and_then(|m| m.get(&province_key.to_ascii_lowercase()))
            .map_or("default", String::as_str)
    }

    pub fn region(&self, key: &str) -> &NameRegion {
        self.regions
            .get(key)
            .or_else(|| self.regions.get("default"))
            .expect("court.json: регион default")
    }

    /// Мужской портрет по зерну: арабский набор для `race = arab`.
    pub fn portrait_for(&self, arab: bool, roll: u64) -> Portrait {
        let (first, n) = if arab {
            self.portraits.arab_noble
        } else {
            self.portraits.euro_noble
        };
        first + (roll % n.max(1) as u64) as u16
    }

    /// RU-имя в падеже (`base`, `gen`, `acc`, `dat`, `inst`, `prep`); нет перевода — ключ без `.m`.
    pub fn name(&self, key: &str, case: &str) -> String {
        self.name_ru
            .get(key)
            .and_then(|f| f.get(case).or_else(|| f.get("base")))
            .cloned()
            .unwrap_or_else(|| key.trim_end_matches(".m").trim_end_matches(".f").to_owned())
    }

    /// RU-титул в падеже (`base`, `cap`, `gen`…).
    pub fn title(&self, key: &str, case: &str) -> String {
        self.titles
            .get(&key.to_ascii_lowercase())
            .and_then(|f| f.get(case).or_else(|| f.get("base")))
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    /// «граф Джехан».
    pub fn full_name(&self, k: &Knight) -> String {
        let name = self.name(&k.name, "base");
        if k.title.is_empty() {
            name
        } else {
            format!("{} {}", self.title(&k.title, "base"), name)
        }
    }

    /// RU-название профессии (`titles.tsv`: marshal → полководец, farmer → мажордом…).
    pub fn work_title(&self, k: &Knight, case: &str) -> String {
        let key = match k.special {
            Special::Pope => "pope",
            Special::Patriarch => "patriarch",
            Special::Crusader => "crusader",
            Special::None => profession_key(k.profession),
        };
        self.title(key, case)
    }

    /// Кандидаты на найм: `n` рыцарей региона, детерминированно от (зерно, держава, номер найма,
    /// профессия). Новые рыцари приходят без звёзд (`HIRE_STARS`).
    pub fn candidates(
        &self,
        seed: u64,
        kingdom: usize,
        hires: u32,
        profession: Profession,
        region: &str,
    ) -> Vec<Candidate> {
        let r = self.region(region);
        let pi = Profession::ALL
            .iter()
            .position(|p| *p == profession)
            .unwrap() as u64;
        let mut rng = SimRng::stream(
            seed,
            Stream::Knights,
            (kingdom as u64) << 40 | (hires as u64) << 8 | pi,
        );
        let mut out: Vec<Candidate> = Vec::new();
        let mut guard = 0;
        while out.len() < self.rules.candidates && guard < 64 {
            guard += 1;
            let name = if r.male.is_empty() {
                "Otto".to_owned()
            } else {
                r.male[rng.below(r.male.len() as u64) as usize].clone()
            };
            let key = format!("{name}.m");
            let portrait = self.portrait_for(r.arab, rng.next_u64());
            if out.iter().any(|c| c.name == key || c.portrait == portrait) {
                continue;
            }
            out.push(Candidate {
                name: key,
                title: r.title.clone(),
                portrait,
                stars: 0,
            });
        }
        out
    }
}

/// Ключ профессии в `titles.tsv` / `menu.in2`.
pub fn profession_key(p: Profession) -> &'static str {
    match p {
        Profession::Marshal => "marshal",
        Profession::Merchant => "trader",
        Profession::Cleric => "cleric",
        Profession::Landlord => "farmer",
        Profession::Builder => "builder",
        Profession::Spy => "spy",
    }
}

/// Кандидат в окне найма.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub name: String,
    pub title: String,
    pub portrait: Portrait,
    pub stars: u8,
}

impl Candidate {
    pub fn into_knight(self, profession: Profession) -> Knight {
        Knight {
            profession,
            stars: self.stars,
            name: self.name,
            title: self.title,
            portrait: self.portrait,
            ..Knight::default()
        }
    }
}

// --------------------------------------------------------------------------------------------
// наместники: строки бонусов по звёздам (для карточки рыцаря и окна города)
// --------------------------------------------------------------------------------------------

/// Строка бонуса наместника: с какой звезды действует и что даёт.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GovernorLine {
    pub star: u8,
    pub text: String,
}

/// Бонусы наместника профессии по звёздам 0…5 (`econst Farmer*/Builder*/Trader*/Cleric*`).
/// Это те же числа, что применяет [`super::economy::province_output`]; строки складываются.
/// Маршал и шпион наместниками не бывают — пустой список.
pub fn governor_bonus_lines(t: &SimTables, p: Profession) -> Vec<GovernorLine> {
    let e = &t.econ;
    let gi = match p {
        Profession::Landlord => 0,
        Profession::Builder => 1,
        Profession::Merchant => 2,
        Profession::Cleric => 3,
        Profession::Marshal | Profession::Spy => return Vec::new(),
    };
    let unit = ["еды", "молот", "золота", "благочестия"][gi];
    let mut out = Vec::new();
    for s in 0..=MAX_STARS {
        let b = e.governor_base[gi][s as usize];
        if b != 0 {
            out.push(GovernorLine {
                star: s,
                text: format!("+{b} {unit} в городе"),
            });
        }
    }
    let mut add = |star: u8, text: String| out.push(GovernorLine { star, text });
    match p {
        Profession::Landlord => {
            add(
                3,
                format!(
                    "+{} еды с каждой фермы; рождаемость ×{}%",
                    e.farmer3_farms, e.farmer3_birth
                ),
            );
            add(
                4,
                format!(
                    "ещё +{} еды с каждой фермы; население ×{}%",
                    e.farmer4_farms, e.farmer4_max_pop
                ),
            );
            add(
                5,
                format!("город держит осаду ×{}% дольше", e.farmer5_siege_time),
            );
        }
        Profession::Builder => {
            add(2, format!("рост зон ×{}%", e.builder2_zones_upgrade));
            add(
                3,
                format!(
                    "+{} молот с каждой деревни; рост зон ×{}%",
                    e.builder3_villages, e.builder3_zones_upgrade
                ),
            );
            add(
                5,
                format!("ещё +{} молота с каждой деревни", e.builder5_villages),
            );
        }
        Profession::Merchant => {
            add(
                3,
                format!("+{} золота с каждой деревни", e.trader3_villages),
            );
            add(
                5,
                format!(
                    "+{} с каждой зоны; +{} за каждый товар города",
                    e.trader5_zones, e.trader5_valuables
                ),
            );
        }
        Profession::Cleric => {
            add(0, format!("+{} книга", e.cleric0_books));
            add(2, format!("+{} книги при библиотеке", e.cleric2_library));
            add(
                3,
                format!("+{} благочестия с каждого монастыря", e.cleric3_monast),
            );
            add(4, format!("+{} к счастью провинции", e.cleric4_happiness));
            add(
                5,
                format!(
                    "ещё +{} с монастыря; +{} книг при университете",
                    e.cleric5_monast, e.cleric5_university
                ),
            );
        }
        Profession::Marshal | Profession::Spy => {}
    }
    out.sort_by_key(|l| l.star);
    out
}

/// Подстановка `<L1>`/`<P1>`… в шаблон подсказки навыка: строки уровней, текущий выделен «»
/// (уровень 0 — все строки как есть). Разделитель уровней в данных — « / ».
pub fn skill_tooltip(t: &KnightTables, s: Skill, level: u8) -> String {
    let d = t.skill(s);
    let mut text = d.tooltip.clone();
    for n in (1..=d.params.len()).rev() {
        text = text.replace(&format!("<P{n}>"), &d.p(n).to_string());
    }
    for (n, key) in [
        (1, "skills;basic"),
        (2, "skills;expert"),
        (3, "skills;master"),
    ] {
        let label = t.text(key).map_or(format!("Уровень {n}:"), str::to_owned);
        text = text.replace(&format!("<L{n}>"), &label);
    }
    let mut parts: Vec<String> = text
        .split(" / ")
        .map(|p| p.trim().trim_end_matches('/').trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect();
    if level > 0 && (level as usize) < parts.len() + 1 {
        let i = level as usize;
        if let Some(p) = parts.get_mut(i) {
            *p = format!("» {p}");
        }
    }
    parts.join("\n")
}

// --------------------------------------------------------------------------------------------
// строки с подстановками (`ui_help`, `cmddescr`: `<WORKTITLE:cap>`, `<TITLE:base>`, `<NOBLE>`…)
// --------------------------------------------------------------------------------------------

/// Подставить теги `<ИМЯ>` / `<ИМЯ:падеж>` через `f(имя, падеж)`; неизвестные остаются как есть.
/// Метки выделения `%1…%` снимаются, `%%` → `%`, `@@` → перевод строки.
pub fn fill_tags(text: &str, f: impl Fn(&str, &str) -> Option<String>) -> String {
    let text = text.replace("%%", "\u{1}").replace("@@", "\n");
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('>') else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        let tag = &rest[i + 1..i + j];
        let (name, case) = tag.split_once(':').unwrap_or((tag, "base"));
        match f(&name.to_ascii_uppercase(), case) {
            Some(v) => out.push_str(&v),
            None => out.push_str(&rest[i..=i + j]),
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out.replace("%1", "").replace('%', "").replace('\u{1}', "%")
}

impl KnightTables {
    /// Теги рыцаря: `WORKTITLE` (профессия), `TITLE` (титул), `NOBLE` (имя).
    pub fn knight_tag(&self, k: &Knight, name: &str, case: &str) -> Option<String> {
        Some(match name {
            "WORKTITLE" => self.work_title(k, case),
            "TITLE" => self.title(&k.title, case),
            "NOBLE" => self.name(&k.name, case),
            _ => return None,
        })
    }

    /// Строка `таблица;ключ` с тегами рыцаря и `extra` для прочих (`KINGDOM`, `REALM`, `TOWN`).
    pub fn knight_text(
        &self,
        key: &str,
        k: &Knight,
        extra: impl Fn(&str, &str) -> Option<String>,
    ) -> Option<String> {
        let t = self.text(key)?;
        Some(fill_tags(t, |n, c| {
            self.knight_tag(k, n, c).or_else(|| extra(n, c))
        }))
    }
}
