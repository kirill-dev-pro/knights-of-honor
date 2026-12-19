//! Королевская семья (Q10): состояние, таблицы и чистые формулы.
//!
//! Король, королева, до трёх принцев и трёх принцесс. У каждого — срок жизни и пять талантов 0…3★
//! (Экономика, Политика, Стратегия, Разведка, Религия). Возраст — восемь стадий от рождения до срока
//! (`kage.tsv`: младенец … старец); от старости умирает только король. Рождения расписаны на жизнь короля
//! вперёд, бездетность — 1 из 20. Действия над миром (такт семьи, смерть короля и наследование, браки,
//! претензии, служба при дворе) — [`super::family_world`].
//!
//! Числа — из `KoH.exe` 1.05 (`family.cpp`: `FUN_005b9470` такт, `FUN_005b68a0` новый член семьи,
//! `FUN_005b8bd0` наследование, `FUN_005b7870` претензия) и таблиц 1.05 (`Defs/Misc/claim.in2`, `econst`).
//! Формулы, флаги и крючки других задач — `docs/SIM-FAMILY.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::data::politmap::ProvinceId;
use crate::data::world::WorldData;

use super::court::Portrait;
use super::knights::Forms;
use super::knights_world::DeathCause;
use super::rng::SimRng;
use super::tables::{Profession, SimTables};
use crate::data::world::Period;

pub type MemberId = u32;

/// Талантов у члена семьи.
pub const TALENTS: usize = 5;
/// Наибольший талант (звёзды 0…3).
pub const TALENT_MAX: u8 = 3;
/// Принцев и принцесс — не больше трёх (`FUN_005b9470`: при трёх сыновьях рождается дочь и наоборот).
pub const MAX_SONS: usize = 3;
pub const MAX_DAUGHTERS: usize = 3;
/// Стадий возраста: стадия = (сейчас − рождение)·8 / (срок − рождение) (`kage.tsv`: age0…age7).
pub const AGE_STAGES: i64 = 8;
/// Такт семьи — раз в игровую минуту (`FUN_005b9470`: 60 000 мс).
pub const FAMILY_TICK_MS: u64 = 60_000;
/// Срок жизни: 5 400 000 + Random(0, 100) · 36 000 мс — от 90 до 150 игровых минут (`FUN_005b68a0`).
pub const LIFE_BASE_MS: i64 = 5_400_000;
pub const LIFE_STEP_MS: i64 = 36_000;
/// Первое рождение — не раньше чем через 3 минуты; последнее — за 11¼ минуты до срока короля.
pub const FIRST_BIRTH_MS: i64 = 180_000;
pub const LAST_BIRTH_MS: i64 = 675_000;
/// Сколько рождений расписывается: Random(1, 6).
pub const MAX_BIRTHS: u64 = 6;
/// Бездетность: Random(1, 20) == 13.
pub const INFERTILE_ONE_IN: u64 = 20;
/// Холостой король женится на знатной девице через 10 минут после коронации (`automarry`).
pub const AUTOMARRY_MS: u64 = 600_000;
/// Возраст нового короля при коронации и членов семьи на старте: стадия Random(1, 4).
pub const ACCESSION_STAGES: (u64, u64) = (1, 4);

// ---------------------------------------------------------------------------------------------
// флаги калибровки (интерим-правила там, где 1.05 не прочитан; см. docs/SIM-FAMILY.md)
// ---------------------------------------------------------------------------------------------

/// Король, служащий при дворе (в слоте двора, а не в резерве), детей не зачинает: подошедшее рождение
/// пропадает (руководство и FAQ; в такте `FUN_005b9470` проверки не видно — сверить в VM, Q23d).
pub const KING_AT_COURT_NO_CHILDREN: bool = true;
/// Член семьи на службе получает звёзды профессии по таланту: купец, мажордом, строитель — Экономика,
/// клирик — Религия, шпион — Разведка, маршал — уровень по Стратегии (бриф Q10, FAQ).
pub const TALENT_STARS: bool = true;
/// Разведка: +5 % к успеху миссий за звезду таланта короля (бриф Q10; применяет Q13).
pub const ESPIONAGE_PCT_PER_STAR: i64 = 5;
/// Принцесса, выданная за границу (или наша дочь — королева там), даёт шпионам в той державе
/// интерим +10 % (величина в 1.05 не найдена; флаг `PRINCESS_SPY`).
pub const PRINCESS_SPY_PCT: i64 = 10;
/// Стратегия: +1 к боевому духу армий за звезду короля (интерим; применяет Q15).
pub const WARFARE_MORALE_PER_STAR: i64 = 1;
/// Смута: отпадают провинции не своей веры или культуры и недавно завоёванные (тоска по прежнему хозяину,
/// лоялисты) — условие `0xf` в `FUN_005b5f30` не расшифровано (флаг `SPINOFF_FOREIGN`).
pub const SPINOFF_FOREIGN: bool = true;
/// Согласие ИИ на брак — интерим до Q11 (`Texts/diplomacy/ai accept *.in2`): не воюют, и
/// `100·провинции(жених)/провинции(невеста) + 15·Политика + 10·Сила ≥ 50` (флаг `MARRIAGE_ACCEPT`).
pub const MARRIAGE_ACCEPT_MIN: i64 = 50;
/// Папская область (`Papacy`) в браки не вступает: Папа не женится, детей у него нет (интерим; в 1.05
/// не сверено, флаг `PAPACY_CELIBATE`).
pub const PAPACY_CELIBATE: bool = true;

// ---------------------------------------------------------------------------------------------
// таланты, пол, возраст
// ---------------------------------------------------------------------------------------------

/// Таланты короля и детей (`king_info.ini` ks_1…ks_5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Talent {
    Economy,
    Diplomacy,
    Warfare,
    Espionage,
    Religion,
}

impl Talent {
    pub const ALL: [Talent; TALENTS] = [
        Talent::Economy,
        Talent::Diplomacy,
        Talent::Warfare,
        Talent::Espionage,
        Talent::Religion,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Талант, который становится звёздами профессии на службе (`TALENT_STARS`).
    pub fn for_profession(p: Profession) -> Option<Talent> {
        match p {
            Profession::Merchant | Profession::Landlord | Profession::Builder => {
                Some(Talent::Economy)
            }
            Profession::Cleric => Some(Talent::Religion),
            Profession::Spy => Some(Talent::Espionage),
            Profession::Marshal => Some(Talent::Warfare),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sex {
    Male,
    Female,
}

/// Стадия возраста 0…7 (`kage.tsv` age0…age7). После срока — 7.
pub fn age_stage(born_ms: i64, die_ms: i64, now_ms: i64) -> u8 {
    let life = (die_ms - born_ms).max(1);
    ((now_ms - born_ms).max(0) * AGE_STAGES / life).clamp(0, AGE_STAGES - 1) as u8
}

/// Новый срок жизни: 5 400 000 + Random(0, 100) · 36 000 мс.
pub fn roll_lifespan(rng: &mut SimRng) -> i64 {
    LIFE_BASE_MS + rng.range(0, 100) as i64 * LIFE_STEP_MS
}

/// Пять талантов, каждый Random(0, 3) (`FUN_005b4ff0`; поправки за знатную мать в коде нет).
pub fn roll_talents(rng: &mut SimRng) -> [u8; TALENTS] {
    let mut t = [0u8; TALENTS];
    for v in &mut t {
        *v = rng.range(0, TALENT_MAX as u64) as u8;
    }
    t
}

/// Рождение и срок при стадии `stage`: рождение = сейчас − стадия·L/8, срок = рождение + L.
pub fn born_at_stage(now_ms: i64, life_ms: i64, stage: u64) -> (i64, i64) {
    let born = now_ms - stage as i64 * life_ms / AGE_STAGES;
    (born, born + life_ms)
}

/// Пол ребёнка: дочь, если Random(0, 100) > 50; при трёх дочерях — сын, при трёх сыновьях — дочь.
/// `None` — мест нет (три и три).
pub fn birth_sex(roll_0_100: u64, sons: usize, daughters: usize) -> Option<Sex> {
    if sons >= MAX_SONS && daughters >= MAX_DAUGHTERS {
        return None;
    }
    let mut sex = if roll_0_100 > 50 {
        Sex::Female
    } else {
        Sex::Male
    };
    if sex == Sex::Female && daughters >= MAX_DAUGHTERS {
        sex = Sex::Male;
    }
    if sex == Sex::Male && sons >= MAX_SONS {
        sex = Sex::Female;
    }
    Some(sex)
}

/// Расписание рождений на жизнь короля: `n` сроков в `[сейчас + 3 мин, срок − 11¼ мин]` (если окно
/// пустое — до самого срока), по возрастанию.
pub fn schedule_births(rng: &mut SimRng, now_ms: i64, die_ms: i64) -> Vec<i64> {
    let n = rng.range(1, MAX_BIRTHS);
    let lo = now_ms + FIRST_BIRTH_MS;
    let mut hi = die_ms - LAST_BIRTH_MS;
    if hi <= lo {
        hi = die_ms;
    }
    if hi <= lo {
        return Vec::new();
    }
    let mut v: Vec<i64> = (0..n)
        .map(|_| rng.range(lo as u64, hi as u64) as i64)
        .collect();
    v.sort_unstable();
    v
}

/// Когда объявить о бездетности: срок − 2·L/8 + (хеш mod L/8) — ближе к старости.
pub fn infertile_announce_ms(born_ms: i64, die_ms: i64, hash: u64) -> i64 {
    let eighth = ((die_ms - born_ms) / AGE_STAGES).max(1);
    die_ms - 2 * eighth + (hash % eighth as u64) as i64
}

// ---------------------------------------------------------------------------------------------
// состояние
// ---------------------------------------------------------------------------------------------

/// Член королевской семьи.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub id: MemberId,
    pub sex: Sex,
    /// Ключ имени (`Edward III.m`, `Alice.f`; RU-формы — `data/court.json`).
    pub name: String,
    pub portrait: Portrait,
    /// Игровое время рождения и срока (может быть отрицательным: на старте семья уже немолода).
    pub born_ms: i64,
    pub die_ms: i64,
    pub talents: [u8; TALENTS],
    /// Откуда родом: держава невесты (королева, жена принца); `None` — своя кровь или знатный род.
    pub origin: Option<usize>,
    /// Супруг(а) ребёнка; у короля жена — [`Family::queen`].
    pub spouse: Option<Spouse>,
    /// Вошёл в возраст (стадия ≥ 1): у принца появляется рыцарь (резерв двора), принцессу можно выдать.
    pub grown: bool,
}

impl Member {
    pub fn talent(&self, t: Talent) -> u8 {
        self.talents[t.index()]
    }

    pub fn stage(&self, now_ms: u64) -> u8 {
        age_stage(self.born_ms, self.die_ms, now_ms as i64)
    }
}

/// Супруг(а) члена семьи.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spouse {
    /// Держава супруга; `None` — знатный род своей державы («Аристократка», `automarry`).
    pub kingdom: Option<usize>,
    pub name: String,
    pub portrait: Portrait,
}

/// Плодовитость короля (`infertile`: 0 — не решено, 1 — бездетен, весть впереди, 2 — решено).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Fertility {
    #[default]
    Unknown,
    Infertile {
        announce_ms: i64,
    },
    Decided,
}

/// Королевская семья державы (в [`super::court::Court::family`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Family {
    pub king: Option<Member>,
    pub queen: Option<Member>,
    /// Принцы и принцессы в порядке рождения (выданная замуж принцесса остаётся в списке с супругом).
    pub children: Vec<Member>,
    /// Наследник, выбранный игроком (корона у портрета принца).
    pub heir: Option<MemberId>,
    pub crowned_ms: u64,
    pub fertility: Fertility,
    /// Расписанные рождения (игровые мс, по возрастанию).
    pub births: Vec<i64>,
    pub next_id: MemberId,
    pub next_tick_ms: u64,
    /// Семья заведена (`init_families`); у державы без файла семьи — тоже `true`.
    pub ready: bool,
    /// Погибшие члены семьи, ждущие разбора (`knight_killed` → `family_update`).
    pub deaths: Vec<(MemberId, DeathCause)>,
    /// Претензии, ждущие ответа игрока.
    pub claims: Vec<PendingClaim>,
    /// Вести семьи для свитка игрока (только у державы игрока).
    pub notices: Vec<(u64, FamilyEvent)>,
    /// Сколько королей сменилось (номер династии на щите — подпись окна).
    pub reigns: u32,
}

impl Family {
    pub fn alloc_id(&mut self) -> MemberId {
        self.next_id += 1;
        self.next_id
    }

    pub fn sons(&self) -> impl Iterator<Item = &Member> {
        self.children.iter().filter(|m| m.sex == Sex::Male)
    }

    pub fn daughters(&self) -> impl Iterator<Item = &Member> {
        self.children.iter().filter(|m| m.sex == Sex::Female)
    }

    pub fn child(&self, id: MemberId) -> Option<&Member> {
        self.children.iter().find(|m| m.id == id)
    }

    pub fn child_mut(&mut self, id: MemberId) -> Option<&mut Member> {
        self.children.iter_mut().find(|m| m.id == id)
    }

    /// Любой член семьи по номеру (король, королева, дети).
    pub fn member(&self, id: MemberId) -> Option<&Member> {
        self.king
            .iter()
            .chain(self.queen.iter())
            .chain(self.children.iter())
            .find(|m| m.id == id)
    }

    pub fn is_king(&self, id: MemberId) -> bool {
        self.king.as_ref().is_some_and(|k| k.id == id)
    }

    /// Державы, с которыми семья связана браком: родина королевы, супруги детей.
    pub fn ties(&self) -> impl Iterator<Item = usize> + '_ {
        self.queen
            .iter()
            .filter_map(|q| q.origin)
            .chain(
                self.children
                    .iter()
                    .filter_map(|c| c.spouse.as_ref().and_then(|s| s.kingdom)),
            )
    }

    /// Наша принцесса — жена в державе `b` (выдана за короля или принца `b`).
    pub fn daughter_married_into(&self, b: usize) -> bool {
        self.daughters()
            .any(|d| d.spouse.as_ref().is_some_and(|s| s.kingdom == Some(b)))
    }
}

/// Как взошёл на трон новый король (`family;2.ini`: inh_*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accession {
    /// Единственный сын (`inh_1prince`).
    OnlySon,
    /// Старший сын по праву (`inh_prince_right`).
    Eldest,
    /// Наследник, назначенный короной, не старший (`inh_prince_small`).
    Heir,
    /// Рыцарь двора захватил трон (`inh_noble`).
    Noble,
    /// Никому не известный рыцарь (`inh_random`).
    Random,
}

/// Отношение между державами для таблицы претензий (`claim.in2`: war / peace / nap / alliance).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Stance {
    War,
    Peace,
    Nap,
    Alliance,
}

impl Stance {
    pub const ALL: [Stance; 4] = [Stance::War, Stance::Peace, Stance::Nap, Stance::Alliance];

    pub fn key(self) -> &'static str {
        match self {
            Stance::War => "war",
            Stance::Peace => "peace",
            Stance::Nap => "nap",
            Stance::Alliance => "alliance",
        }
    }

    /// Суффикс строк `claim*.ini` (`_d_war`, `_d_peace`, `_d_alliance`; ненападение — как мир).
    pub fn text_suffix(self) -> &'static str {
        match self {
            Stance::War => "war",
            Stance::Peace | Stance::Nap => "peace",
            Stance::Alliance => "alliance",
        }
    }

    /// Суффикс итоговых вестей `claim;2.ini` (`_war`, `_peace`, `_ally`).
    pub fn result_suffix(self) -> &'static str {
        match self {
            Stance::War => "war",
            Stance::Peace | Stance::Nap => "peace",
            Stance::Alliance => "ally",
        }
    }
}

/// Чем кончилась претензия.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClaimOutcome {
    /// Претендент не стал настаивать (ИИ — бросок, игрок — «Нет»).
    Dropped,
    /// Земли отданы.
    Yielded,
    /// Отказ отдать.
    Refused,
}

/// Претензия, ждущая ответа игрока.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingClaim {
    pub claimant: usize,
    pub split: usize,
    pub provinces: Vec<ProvinceId>,
    pub stance: Stance,
    /// `true` — претендент игрок (предъявить ли права); `false` — игрок делится (отдать ли земли).
    pub by_player: bool,
    /// Имя покойного короля державы `split` (подпись свитка).
    pub dead_king: String,
}

/// События семьи (в общий поток [`super::world::SimEvent::Family`] и в вести игрока).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FamilyEvent {
    Born {
        kingdom: usize,
        member: MemberId,
        sex: Sex,
        name: String,
    },
    Grown {
        kingdom: usize,
        member: MemberId,
        sex: Sex,
        name: String,
    },
    /// Король бездетен (`king_infertile`).
    Infertile {
        kingdom: usize,
        king: String,
    },
    /// Брак. `b = None` — знатная невеста своей державы (`automarry`).
    Married {
        a: usize,
        b: Option<usize>,
        groom: String,
        bride: String,
        /// Женился король (`dynkm`), иначе принц/принцесса (`dynpm`).
        king: bool,
    },
    KingDied {
        kingdom: usize,
        king: String,
        cause: DeathCause,
    },
    Crowned {
        kingdom: usize,
        king: String,
        title: String,
        how: Accession,
    },
    /// Брат(ья) нового короля подняли мятеж (`prince1_rebel`, `prince2_rebel`).
    BrothersRebel {
        kingdom: usize,
        names: Vec<String>,
    },
    /// Смута: отпали провинции (`spinoff`).
    Spinoff {
        kingdom: usize,
        provinces: Vec<ProvinceId>,
    },
    ChildDied {
        kingdom: usize,
        name: String,
    },
    /// Держава `claimant` предъявила права на земли `split` (родство домов).
    Claim {
        claimant: usize,
        split: usize,
        provinces: Vec<ProvinceId>,
        stance: Stance,
        by_player: bool,
        outcome: Option<ClaimOutcome>,
    },
    /// Прибавка к отношениям (брак `RelMarriage`, претензии). Сами отношения — Q11/Q20.
    Relation {
        a: usize,
        b: usize,
        delta: i64,
    },
    /// На трон сел чужой шпион (`patch01;spy_infking`): держава — марионетка `spy_owner` (Q13).
    SpyCrowned {
        kingdom: usize,
        spy_owner: usize,
    },
}

// ---------------------------------------------------------------------------------------------
// таблицы
// ---------------------------------------------------------------------------------------------

/// Действие пары таблицы претензий.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimAction {
    War,
    Peace,
}

/// Пара `claim.in2`: действие (объявить войну / заключить мир) и прибавка к отношениям.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClaimPair {
    pub action: Option<ClaimAction>,
    pub relation: i64,
}

/// Строка `claim.in2` для одного отношения.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClaimRow {
    pub player_yes: ClaimPair,
    pub player_no: ClaimPair,
    pub ai_yes: ClaimPair,
    pub ai_no: ClaimPair,
    pub chance: i64,
}

/// Титулы державы в эпохе (`kingdoms_<эпоха>.ini`): ключи `titles.tsv` / `Texts/map/kingdoms.tsv`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KingdomTitles {
    pub title: String,
    pub king: String,
    pub queen: String,
}

impl Default for KingdomTitles {
    fn default() -> Self {
        Self {
            title: "kingdom".into(),
            king: "king".into(),
            queen: "queen".into(),
        }
    }
}

/// Подписи таланта (`king_info.ini`, `ui_help;05RoyalFamily.ini`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalentText {
    pub name: String,
    pub tip: String,
    pub descr: String,
}

/// Таблицы семьи (`data/family.json`) и точки замков провинций (для выбора земель по претензии).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyTables {
    /// `таблица;ключ` → варианты строки (`family;prince_born`, `claim;ai_1`, `royalfamilywnd;claim`…).
    pub texts: BTreeMap<String, Vec<String>>,
    /// `kage.tsv` age0…age7: падежи `base`, `cap`.
    pub ages: Vec<Forms>,
    pub talents: Vec<TalentText>,
    /// эпоха (`800`…) → ключ державы (нижний регистр) → титулы.
    pub titles: BTreeMap<String, BTreeMap<String, KingdomTitles>>,
    /// Падежи титулов (`titles.tsv` + `titles;more.tsv`), ключ — нижний регистр.
    pub title_forms: BTreeMap<String, Forms>,
    /// «Королевство», «Империя»… (`Texts/map/kingdoms.tsv`).
    pub kinghood: BTreeMap<String, Forms>,
    /// `claim.in2`: претендент ИИ / игрок × отношение.
    pub ai_claims: BTreeMap<Stance, ClaimRow>,
    pub player_claims: BTreeMap<Stance, ClaimRow>,
    /// Точка замка провинции (индекс = id), сетка 1792×1792.
    pub castle_pt: Vec<[u32; 2]>,
}

impl PartialOrd for Stance {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Stance {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (*self as u8).cmp(&(*o as u8))
    }
}

fn forms(v: &Value) -> Forms {
    v.as_object()
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}

fn claim_pair(v: &Value) -> ClaimPair {
    ClaimPair {
        action: match v["action"].as_str() {
            Some("war") => Some(ClaimAction::War),
            Some("peace") => Some(ClaimAction::Peace),
            _ => None,
        },
        relation: v["relation"].as_i64().unwrap_or(0),
    }
}

impl FamilyTables {
    /// `family.json` + точки замков из данных мира (`None` — претензии берут провинции по номеру).
    pub fn from_json(bytes: &[u8], world: Option<&WorldData>) -> Result<Self, String> {
        let j: Value = serde_json::from_slice(bytes).map_err(|e| format!("family.json: {e}"))?;
        let texts = j["texts"]
            .as_object()
            .ok_or("family.json: нет texts")?
            .iter()
            .map(|(k, v)| {
                let list = v
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| s.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                (k.clone(), list)
            })
            .collect();
        let ages: Vec<Forms> = j["ages"]
            .as_array()
            .ok_or("family.json: нет ages")?
            .iter()
            .map(forms)
            .collect();
        if ages.len() != AGE_STAGES as usize {
            return Err(format!("family.json: возрастов {} вместо 8", ages.len()));
        }
        let talents: Vec<TalentText> = j["talents"]
            .as_array()
            .ok_or("family.json: нет talents")?
            .iter()
            .map(|t| TalentText {
                name: t["name"].as_str().unwrap_or_default().to_owned(),
                tip: t["tip"].as_str().unwrap_or_default().to_owned(),
                descr: t["descr"].as_str().unwrap_or_default().to_owned(),
            })
            .collect();
        if talents.len() != TALENTS {
            return Err(format!("family.json: талантов {}", talents.len()));
        }
        let mut titles = BTreeMap::new();
        for (period, m) in j["titles"].as_object().ok_or("family.json: нет titles")? {
            let mut per = BTreeMap::new();
            for (k, v) in m.as_object().into_iter().flatten() {
                let s = |f: &str, d: &str| v[f].as_str().unwrap_or(d).to_ascii_lowercase();
                per.insert(
                    k.clone(),
                    KingdomTitles {
                        title: s("title", "kingdom"),
                        king: s("king", "king"),
                        queen: s("queen", "queen"),
                    },
                );
            }
            titles.insert(period.clone(), per);
        }
        let map = |key: &str| -> BTreeMap<String, Forms> {
            j[key]
                .as_object()
                .map(|o| o.iter().map(|(k, v)| (k.clone(), forms(v))).collect())
                .unwrap_or_default()
        };
        let rows = |side: &str| -> Result<BTreeMap<Stance, ClaimRow>, String> {
            let mut m = BTreeMap::new();
            for s in Stance::ALL {
                let r = &j["claims"][side][s.key()];
                if r.is_null() {
                    return Err(format!("family.json: нет claims.{side}.{}", s.key()));
                }
                m.insert(
                    s,
                    ClaimRow {
                        player_yes: claim_pair(&r["player_yes"]),
                        player_no: claim_pair(&r["player_no"]),
                        ai_yes: claim_pair(&r["ai_yes"]),
                        ai_no: claim_pair(&r["ai_no"]),
                        chance: r["chance"].as_i64().unwrap_or(0),
                    },
                );
            }
            Ok(m)
        };
        let mut castle_pt = Vec::new();
        if let Some(w) = world {
            castle_pt = vec![[0, 0]; w.provinces.len() + 1];
            for p in &w.provinces {
                if let Some(c) = castle_pt.get_mut(p.id as usize) {
                    *c = p.castle_pt;
                }
            }
        }
        Ok(Self {
            texts,
            ages,
            talents,
            titles,
            title_forms: map("title_forms"),
            kinghood: map("kinghood"),
            ai_claims: rows("ai")?,
            player_claims: rows("player")?,
            castle_pt,
        })
    }

    /// Первый вариант строки `таблица;ключ`.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.texts
            .get(&key.to_ascii_lowercase())
            .and_then(|v| v.first())
            .map(String::as_str)
    }

    /// Вариант `n` (по кругу) — `king_dies` 1…7 и т. п.
    pub fn text_variant(&self, key: &str, n: usize) -> Option<&str> {
        let v = self.texts.get(&key.to_ascii_lowercase())?;
        (!v.is_empty()).then(|| v[n % v.len()].as_str())
    }

    /// Возраст стадии в падеже (`base`, `cap`).
    pub fn age(&self, stage: u8, case: &str) -> &str {
        let f = &self.ages[(stage as usize).min(self.ages.len() - 1)];
        f.get(case)
            .or_else(|| f.get("base"))
            .map_or("", String::as_str)
    }

    /// Титулы державы в эпохе; не заданы — король / королева / королевство.
    pub fn kingdom_titles(&self, period: Period, key: &str) -> KingdomTitles {
        self.titles
            .get(period.key())
            .and_then(|m| m.get(&key.to_ascii_lowercase()))
            .cloned()
            .unwrap_or_default()
    }

    /// Титул в падеже (`king` → «король», `empress` → «императрица»).
    pub fn title(&self, key: &str, case: &str) -> String {
        self.title_forms
            .get(&key.to_ascii_lowercase())
            .and_then(|f| f.get(case).or_else(|| f.get("base")))
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    /// «Королевство», «Империя» в падеже (`base`, `gen`…).
    pub fn kinghood(&self, key: &str, case: &str) -> String {
        self.kinghood
            .get(&key.to_ascii_lowercase())
            .and_then(|f| f.get(case).or_else(|| f.get("base")))
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    pub fn claim_row(&self, by_ai: bool, s: Stance) -> ClaimRow {
        let m = if by_ai {
            &self.ai_claims
        } else {
            &self.player_claims
        };
        m.get(&s).copied().unwrap_or_default()
    }

    /// Квадрат расстояния между замками провинций (нет точек — по разнице номеров).
    pub fn distance2(&self, a: ProvinceId, b: ProvinceId) -> u64 {
        match (self.castle_pt.get(a as usize), self.castle_pt.get(b as usize)) {
            (Some(p), Some(q)) => {
                let dx = p[0] as i64 - q[0] as i64;
                let dy = p[1] as i64 - q[1] as i64;
                (dx * dx + dy * dy) as u64
            }
            _ => (a as i64 - b as i64).unsigned_abs(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// формулы
// ---------------------------------------------------------------------------------------------

/// `econst` по имени (0, если нет).
pub fn econst(t: &SimTables, key: &str) -> i64 {
    t.econst_raw.get(key).copied().unwrap_or(0)
}

/// Претенденту ИИ хватает решимости: Random(0, 99) > `chance` строки `ai_claims` (на войне 100 —
/// не настаивает никогда; мир 80 — 19 %, ненападение 65 — 34 %, союз 50 — 49 %).
pub fn ai_presses_claim(row: &ClaimRow, roll_0_99: u64) -> bool {
    roll_0_99 as i64 > row.chance
}

/// Делящаяся держава ИИ уступает: Random(0, 99) ≤ `chance` строки `player_claims` (70 / 70 / 70 / 50).
pub fn ai_yields_claim(row: &ClaimRow, roll_0_99: u64) -> bool {
    roll_0_99 as i64 <= row.chance
}

/// Сколько провинций требует претендент: Random(10, 39) / 10 = 1…3, не больше доступных; у игрока
/// не отнимают последнюю (`n == всего` → `n − 1`).
pub fn claim_count(roll_10_39: u64, available: usize, total: usize, split_is_player: bool) -> usize {
    let mut n = ((roll_10_39 / 10) as usize).min(available);
    if split_is_player && n > 0 && n >= total {
        n -= 1;
    }
    n
}

/// Очки кандидата на трон из двора (`FUN_005b5120`): маршал — уровень, прочие — звёзды × 3;
/// +10 королевской крови, +3 наместнику.
pub fn throne_score(marshal_level: Option<u32>, stars: u8, royal_blood: bool, governor: bool) -> i64 {
    let base = match marshal_level {
        Some(l) => l as i64,
        None => stars as i64 * 3,
    };
    base + if royal_blood { 10 } else { 0 } + if governor { 3 } else { 0 }
}

/// Порог смуты (`FUN_005b8350`): случайный рыцарь — 50, кандидатов больше одного — 20, один — 5;
/// смута, если Random(0, 100) ≤ порога.
pub fn spinoff_threshold(how: Accession, candidates: usize) -> i64 {
    match how {
        Accession::Random => 50,
        _ if candidates > 1 => 20,
        _ => 5,
    }
}

/// Шанс мятежа братьев нового короля: один брат — 20 %, двое — 40 % (Random(0, 100) < порога).
pub fn brothers_rebel_pct(brothers: usize) -> i64 {
    match brothers {
        0 => 0,
        1 => 20,
        _ => 40,
    }
}

/// Строка вести о смуте по числу отпавших (`spin1/2/3`, `spinseveral` < 8, `spinmany` < 16, `spinvast`,
/// `spineur` — больше половины Европы).
pub fn spinoff_text_key(lost: usize, europe_half: bool) -> &'static str {
    match lost {
        _ if europe_half => "family;spineur",
        1 => "family;spin1",
        2 => "family;spin2",
        3 => "family;spin3",
        n if n < 8 => "family;spinseveral",
        n if n < 16 => "family;spinmany",
        _ => "family;spinvast",
    }
}

/// Звёзды профессии члена семьи на службе (`TALENT_STARS`): талант профессии; маршал — 0 (его рост —
/// уровень, см. [`marshal_level_for_talent`]).
pub fn service_stars(talents: &[u8; TALENTS], p: Profession) -> u8 {
    if !TALENT_STARS || p == Profession::Marshal {
        return 0;
    }
    Talent::for_profession(p).map_or(0, |t| talents[t.index()])
}

/// Уровень маршала из семьи на службе: Стратегия.
pub fn marshal_level_for_talent(talents: &[u8; TALENTS]) -> u32 {
    if TALENT_STARS {
        talents[Talent::Warfare.index()] as u32
    } else {
        0
    }
}

/// Поправки Религии короля (`econst`, за звезду): провал и гибель миссионера меньше, язычники
/// присоединяются, смена веры провинции, обращение. Применяют Q5 (вера) и Q12 (папа, миссионеры).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReligionBonus {
    pub missionary_fail_pct: i64,
    pub missionary_kill_pct: i64,
    pub pagan_join_pct: i64,
    pub change_rel_non_pagan_pct: i64,
    pub change_rel_pagan_pct: i64,
    pub conversion_pct: i64,
}

pub fn religion_bonus(t: &SimTables, stars: u8) -> ReligionBonus {
    let s = stars as i64;
    ReligionBonus {
        missionary_fail_pct: econst(t, "MissionaryFailPerKingStar") * s,
        missionary_kill_pct: econst(t, "MissionaryKillPerKingStar") * s,
        pagan_join_pct: econst(t, "PaganJoinPercPerKingStar") * s,
        change_rel_non_pagan_pct: econst(t, "ChangeRelNonPaganPercPerKingSkill") * s,
        change_rel_pagan_pct: econst(t, "ChangeRelPaganPercPerPaganKingSkill") * s,
        conversion_pct: econst(t, "ccConvPercPerKingSkill") * s,
    }
}

/// Очки согласия ИИ на брак (`MARRIAGE_ACCEPT`, интерим до Q11).
pub fn marriage_score(groom_provinces: usize, bride_provinces: usize, diplomacy: u8, power: i64) -> i64 {
    100 * groom_provinces as i64 / bride_provinces.max(1) as i64 + 15 * diplomacy as i64 + 10 * power
}
