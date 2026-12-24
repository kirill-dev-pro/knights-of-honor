//! Двор державы: девять мест, рыцари, пленники, очередь чужих лазутчиков. Механика двора (найм с
//! кандидатами, опыт, навыки, обучение, внедрение, пленники) — [`super::knights`] и
//! [`super::knights_world`]; здесь — только состояние и жалованье.
//!
//! **Жалованье — кумулятивная лестница** (Q23b, вопрос 4, закрыт): `Upkeep<Класс>N` = **суммарное**
//! жалованье при N рыцарях одного класса (10, 30, 50, 100, 150, 300, 500, 1000, 2000), а не цена N-го:
//! маршалы 10 → 30 → 50. Классы считаются отдельно (шпион начинает свою лестницу с 10). Король не
//! считается (при короле-полководце сумма та же). **Торговцы бесплатны**: строки в книге для них нет,
//! `UpkeepTrader*` в 1.05 мёртвы ([`super::economy::SimConfig::traders_pay_wages`] = false). Клир,
//! управляющие и зодчие — платные по своим лестницам (строки в книге есть; суммы не мерились).
//!
//! **Места.** Девять мест на все профессии; чужие пленники в нашей тюрьме тоже занимают место
//! (FAQ). Свой рыцарь в чужом плену остаётся на своём месте (клетка на портрете).

use std::collections::BTreeMap;

use super::knights::Skill;
use super::tables::{Profession, SimTables};

pub type KnightId = u32;

/// Максимум рыцарей при дворе (руководство: 9 слотов; в данных числа нет).
pub const COURT_SLOTS: usize = 9;

/// Портрет: глобальный номер лица в атласах `ui/court/portraits_*.png` (538 лиц, `data/court.json`).
pub type Portrait = u16;

/// Особый статус рыцаря поверх профессии (`menu.in2`: pope, patriarch, crusader).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Special {
    #[default]
    None,
    /// Клирик, избранный папой (Q12). Начинает стареть.
    Pope,
    /// Клирик-патриарх автокефальной церкви (Q12). Начинает стареть.
    Patriarch,
    /// Маршал в крестовом походе (Q12).
    Crusader,
}

/// Кто из королевской семьи служит при дворе (бесплатно; отзывается и назначается заново с опытом).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RoyalRole {
    King,
    /// Принц № 0…2 (Q10).
    Prince(u8),
}

/// Где рыцарь сейчас. Наместничество и торговый путь хранятся у провинции и у пути, не здесь.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Task {
    #[default]
    Court,
    /// Шпион ждёт найма при чужом дворе (глаз под портретом).
    Infiltrating { target: usize, since_ms: u64 },
    /// Шпион служит при чужом дворе под личиной рыцаря `puppet`.
    Infiltrated { target: usize, puppet: KnightId },
    /// В плену у державы `by` (клетка на портрете).
    Imprisoned { by: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Knight {
    pub profession: Profession,
    /// Звёзды образования 0…5 (наместники, купцы, шпионы, клирики). У маршала — 0: его рост —
    /// уровни и навыки ([`Knight::level`]).
    pub stars: u8,
    /// Член королевской семьи — без жалованья.
    pub royal: bool,
    pub royal_role: Option<RoyalRole>,
    /// Ключ имени в `Texts/knights/eu_knights*.tsv` (`Jehan.m`); RU-формы — `data/court.json`.
    pub name: String,
    /// Ключ титула в `titles.tsv` (`count`, `earl`, `emir`…).
    pub title: String,
    pub portrait: Portrait,
    pub special: Special,
    /// Опыт маршала (суммарный).
    pub xp: u32,
    /// Навыки маршала: (навык, уровень 1…3), не больше шести; разучить нельзя.
    pub skills: Vec<(Skill, u8)>,
    pub task: Task,
    /// Скрыто от хозяина двора: на самом деле это шпион державы `.0` (её рыцарь `.1`).
    pub spy_of: Option<(usize, KnightId)>,
    /// Дворы, где этот шпион уже попадался: туда его схватят «за прежние преступления».
    pub burned: Vec<usize>,
    /// Игровое время рождения — только у стареющих (папа, патриарх). Возраст семьи — у члена семьи
    /// ([`super::family::Member`]): у рыцаря-члена семьи здесь `None`.
    pub born_ms: Option<u64>,
    /// Член королевской семьи, которому принадлежит этот рыцарь (король, принц; Q10).
    pub member: Option<super::family::MemberId>,
    /// Королевская кровь (флаг 1.05 `+0x30`): ставится члену семьи и не снимается — брат нового короля,
    /// оставшийся при дворе, в споре о троне получает +10 (`docs/SIM-FAMILY.md`).
    pub royal_blood: bool,
}

impl Default for Knight {
    fn default() -> Self {
        Self {
            profession: Profession::Marshal,
            stars: 0,
            royal: false,
            royal_role: None,
            name: String::new(),
            title: "count".into(),
            portrait: 0,
            special: Special::None,
            xp: 0,
            skills: Vec::new(),
            task: Task::Court,
            spy_of: None,
            burned: Vec::new(),
            born_ms: None,
            member: None,
            royal_blood: false,
        }
    }
}

impl Knight {
    pub fn new(profession: Profession, stars: u8) -> Self {
        Self {
            profession,
            stars,
            ..Self::default()
        }
    }

    /// Стареет ли (руководство: нанятые не стареют; папа и патриарх начинают стареть).
    pub fn ages(&self) -> bool {
        self.royal || matches!(self.special, Special::Pope | Special::Patriarch)
    }

    /// Сколько уровней маршал уже вложил в навыки.
    pub fn spent_levels(&self) -> u32 {
        self.skills.iter().map(|&(_, l)| l as u32).sum()
    }

    pub fn skill_level(&self, s: Skill) -> u8 {
        self.skills
            .iter()
            .find(|&&(x, _)| x == s)
            .map_or(0, |&(_, l)| l)
    }

    /// Свободен ли для поручений (при дворе, не в плену и не за границей).
    pub fn at_court(&self) -> bool {
        self.task == Task::Court
    }
}

/// Чужой рыцарь в нашей тюрьме (занимает место двора).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Prisoner {
    /// Каким его видим: имя, профессия, звёзды (у пойманного шпиона — его личина).
    pub knight: Knight,
    /// Держава-хозяин и его рыцарь там (`None` — хозяин от него отказался).
    pub origin: Option<(usize, KnightId)>,
    /// Знаем ли, на кого он работает (пленный маршал — сразу; шпион — после пытки).
    pub revealed: bool,
    /// Пойман как шпион (а не взят в бою).
    pub spy: bool,
    /// Когда посажен (игровые мс).
    pub since_ms: u64,
}

/// Чужой шпион, который ждёт найма при нашем дворе (нам не виден).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Infiltrator {
    pub kingdom: usize,
    pub knight: KnightId,
    pub since_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Court {
    pub knights: BTreeMap<KnightId, Knight>,
    next_id: KnightId,
    /// Чужие рыцари в нашей тюрьме.
    pub prisoners: Vec<Prisoner>,
    /// Чужие шпионы в очереди на найм к нам.
    pub infiltrators: Vec<Infiltrator>,
    /// Сколько маршалов нанято за кампанию (первый гарантированно чист).
    pub marshals_hired: u32,
    /// Счётчик наймов — зерно списка кандидатов.
    pub hires: u32,
    /// Король и принцы без места при дворе (отозванные и вошедшие в возраст), с опытом и навыками.
    pub reserve: Vec<Knight>,
    /// Следующая проверка контрразведки (игровые мс).
    pub next_check_ms: u64,
    /// Королевская семья (Q10, [`super::family`]).
    pub family: super::family::Family,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourtError {
    Full,
    NoGold,
}

impl Court {
    /// Занято мест: рыцари (в том числе наши пленники за границей) + чужие пленники у нас.
    pub fn occupied(&self) -> usize {
        self.knights.len() + self.prisoners.len()
    }

    pub fn is_full(&self) -> bool {
        self.occupied() >= COURT_SLOTS
    }

    pub fn add(&mut self, k: Knight) -> Result<KnightId, CourtError> {
        if self.is_full() {
            return Err(CourtError::Full);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.knights.insert(id, k);
        Ok(id)
    }

    pub fn remove(&mut self, id: KnightId) -> Option<Knight> {
        self.knights.remove(&id)
    }

    pub fn get(&self, id: KnightId) -> Option<&Knight> {
        self.knights.get(&id)
    }

    pub fn get_mut(&mut self, id: KnightId) -> Option<&mut Knight> {
        self.knights.get_mut(&id)
    }

    /// Король при дворе (если служит).
    pub fn king(&self) -> Option<KnightId> {
        self.knights
            .iter()
            .find(|(_, k)| k.royal_role == Some(RoyalRole::King))
            .map(|(&id, _)| id)
    }

    /// Первый маршал двора: на старте — тот, кого движок даёт каждой державе.
    pub fn first_marshal(&self) -> Option<KnightId> {
        (self.knights.iter())
            .find(|(_, k)| k.profession == Profession::Marshal && k.task == Task::Court)
            .map(|(&id, _)| id)
    }

    /// Рыцарь короля, где бы он ни был: при дворе или без места.
    pub fn king_knight_mut(&mut self) -> Option<&mut Knight> {
        (self.knights.values_mut())
            .chain(self.reserve.iter_mut())
            .find(|k| k.royal_role == Some(RoyalRole::King))
    }

    /// Платных рыцарей профессии (без королевской семьи). Пленённые за границей считаются
    /// (флаг `PRISONER_WAGES`), шпион под личиной при чужом дворе — тоже (он наш рыцарь).
    pub fn paid_count(&self, p: Profession) -> usize {
        self.knights
            .values()
            .filter(|k| k.profession == p && !k.royal)
            .count()
    }

    /// Жалованье за такт по всем профессиям.
    pub fn wages(&self, t: &SimTables, traders_pay: bool) -> i64 {
        Profession::ALL
            .iter()
            .filter(|p| traders_pay || **p != Profession::Merchant)
            .map(|p| wage_for(t, *p, self.paid_count(*p)))
            .sum()
    }
}

/// Суммарное жалованье за такт при `n` платных рыцарях профессии (лестница кумулятивная).
/// Больше девяти не бывает (9 слотов двора); на всякий случай — значение девятой ступени.
pub fn wage_for(t: &SimTables, p: Profession, n: usize) -> i64 {
    if n == 0 {
        return 0;
    }
    let pi = Profession::ALL.iter().position(|x| *x == p).unwrap();
    t.econ.upkeep[pi][n.min(9) - 1]
}

/// Цена найма (`Hire<Профессия>` = 1000 у всех).
pub fn hire_cost(t: &SimTables, p: Profession) -> i64 {
    let pi = Profession::ALL.iter().position(|x| *x == p).unwrap();
    t.econ.hire[pi]
}
