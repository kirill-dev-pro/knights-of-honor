//! Двор на мире кампании (Q9): найм с кандидатами, обучение, опыт и навыки маршалов, наместники,
//! отзыв и назначение королевской семьи, внедрение шпионов и контрразведка, пленники.
//!
//! Таблицы — [`KnightTables`] (свои источники, `SimSources` не трогаем). Время двора идёт от
//! `clock.game_ms`: [`SimWorld::court_update`] вызывается после тактов (Bevy — каждый кадр).
//! Формулы и интерим-правила — `docs/SIM-KNIGHTS.md`.

use crate::data::politmap::ProvinceId;
use crate::data::world::WorldData;

use super::court::{
    COURT_SLOTS, Infiltrator, Knight, KnightId, Prisoner, RoyalRole, Task, hire_cost,
};
use super::knights::{Candidate, KnightTables, MAX_LEVEL, MAX_SKILL_LEVEL, MAX_SKILLS, Skill};
use super::knights_skills::MarshalBonuses;
use super::power::{KP_MAX, KP_MIN};
use super::rng::{SimRng, Stream};
use super::tables::{Faith, Profession, SimTables};
use super::world::{ActionError, SimEvent, SimWorld};

/// Почему рыцарь погиб.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeathCause {
    /// Пал в бою (Q15).
    Battle,
    /// Взят в плен, а мест в чужой тюрьме нет — маршала и шпиона убивают.
    NoRoom,
    Executed,
    Tortured,
    /// Умер от старости (Q10).
    Age,
    /// Клирик погиб при неудачном обращении провинции (Q12, `MissionaryKill*`).
    Martyred,
    /// Убит шпионом (Q13: «Убить короля», «Убить члена семьи»).
    Assassinated,
}

/// События двора (в общий поток [`SimEvent::Court`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CourtEvent {
    Hired {
        kingdom: usize,
        knight: KnightId,
    },
    /// Маршал получил уровень: можно взять навык.
    LevelUp {
        kingdom: usize,
        knight: KnightId,
        level: u32,
    },
    Educated {
        kingdom: usize,
        knight: KnightId,
        stars: u8,
    },
    /// Наш шпион устроился при дворе `target`.
    SpyPlaced {
        kingdom: usize,
        knight: KnightId,
        target: usize,
    },
    /// Наш шпион пойман при дворе `target` (сидит в тюрьме или убит, если мест нет).
    SpyCaught {
        kingdom: usize,
        knight: KnightId,
        target: usize,
    },
    /// Двор `kingdom` поймал чужого шпиона (чей — пока не знает).
    CaughtSpy {
        kingdom: usize,
    },
    /// Наш рыцарь в плену у `by`.
    Captured {
        kingdom: usize,
        knight: KnightId,
        by: usize,
    },
    Died {
        kingdom: usize,
        name: String,
        cause: DeathCause,
    },
    /// Пытка: умер ли пленник, признался ли шпион (держава-хозяин).
    Tortured {
        kingdom: usize,
        died: bool,
        confessed: Option<usize>,
    },
    Ransomed {
        kingdom: usize,
        owner: usize,
        gold: i64,
    },
    Freed {
        kingdom: usize,
        owner: Option<usize>,
    },
}

/// Ошибки двора, которых нет у общего [`ActionError`], сведены к нему: нет книг — `NoBooks`,
/// нет очков навыка — `NothingToDo`, навык на максимуме — `MaxLevel`.
impl SimWorld {
    pub(crate) fn court_event(&mut self, e: CourtEvent) {
        self.events.push(SimEvent::Court(e));
    }

    // -----------------------------------------------------------------------------------------
    // старт
    // -----------------------------------------------------------------------------------------

    /// Имена, титулы, портреты и навыки королей (`kings/<держава>;<эпоха>.txt`: `s_1`, `s_k`).
    /// Повторный вызов ничего не меняет.
    pub fn init_courts(&mut self, kt: &KnightTables, world: &WorldData) {
        let setup = world.period(self.period);
        for ki in 0..self.kingdoms.len() {
            let arab = self.kingdoms[ki].religion.faith() == Faith::Muslim;
            self.name_start_marshal(kt, ki);
            let king = self.kingdoms[ki].court.king_knight_mut();
            if king.is_none_or(|k| !k.name.is_empty()) {
                continue;
            }
            let person = setup
                .kingdoms
                .get(ki)
                .and_then(|k| k.family.as_ref())
                .and_then(|f| f.king.as_ref());
            let mut rng = SimRng::stream(self.seed, Stream::Knights, 1 << 60 | ki as u64);
            let roll = rng.next_u64();
            let k = self.kingdoms[ki].court.king_knight_mut().unwrap();
            k.title = "king".into();
            k.name = person.map_or_else(|| "Otto.m".into(), |p| format!("{}.m", p.name));
            // `icon` в kings/*.txt — номер лица в наборе Европы (флаг `KING_ICON`)
            k.portrait = match person.and_then(|p| p.icon) {
                Some(i) if !arab => {
                    let (first, n) = kt.portraits.euro_noble;
                    first + (i as u16).min(n.saturating_sub(1))
                }
                _ => kt.portrait_for(arab, roll),
            };
            for s in person.map(|p| p.skills.as_slice()).unwrap_or(&[]) {
                let Some(skill) = Skill::parse(&s.skill) else {
                    continue;
                };
                let lvl = (s.level as u8).clamp(1, MAX_SKILL_LEVEL);
                if let Some(e) = k.skills.iter_mut().find(|(x, _)| *x == skill) {
                    e.1 = e.1.max(lvl);
                } else if k.skills.len() < MAX_SKILLS {
                    k.skills.push((skill, lvl));
                }
            }
            k.xp = kt.xp_for_level(k.spent_levels());
        }
    }

    /// Имя и лицо маршалу, с которым держава начинает партию, — как у нанятого в столице.
    fn name_start_marshal(&mut self, kt: &KnightTables, k: usize) {
        let court = &self.kingdoms[k].court;
        let nameless = |(_, kn): &(&KnightId, &Knight)| !kn.royal && kn.name.is_empty();
        let Some(id) = court.knights.iter().find(nameless).map(|x| *x.0) else {
            return;
        };
        let region = self.hire_region(kt, k, None);
        // номер найма вне счёта: первый нанятый после — другой человек
        let of = kt.candidates(self.seed, k, u32::MAX, Profession::Marshal, &region);
        if let (Some(c), Some(kn)) = (of.first(), self.kingdoms[k].court.get_mut(id)) {
            (kn.name, kn.title, kn.portrait) = (c.name.clone(), c.title.clone(), c.portrait);
        }
    }

    // -----------------------------------------------------------------------------------------
    // найм
    // -----------------------------------------------------------------------------------------

    /// Регион имён для найма: провинция, где появится рыцарь (у маршала — выбранная, кадр Q23a
    /// `36`), иначе столица.
    pub fn hire_region(&self, kt: &KnightTables, k: usize, province: Option<ProvinceId>) -> String {
        let key = province
            .or(self.kingdoms[k].capital)
            .and_then(|p| self.province(p))
            .map_or("", |p| p.key.as_str());
        kt.region_of(self.period, key).to_owned()
    }

    /// Кандидаты окна найма: имена региона провинции, портреты нужной расы, без звёзд.
    pub fn hire_candidates(
        &self,
        kt: &KnightTables,
        k: usize,
        profession: Profession,
        province: Option<ProvinceId>,
    ) -> Vec<Candidate> {
        let region = self.hire_region(kt, k, province);
        kt.candidates(
            self.seed,
            k,
            self.kingdoms[k].court.hires,
            profession,
            &region,
        )
    }

    /// Нанять кандидата `pick` (1000 золотых). Новый рыцарь может оказаться чужим шпионом из
    /// очереди при нашем дворе — кроме первого маршала кампании.
    pub fn hire_knight(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        profession: Profession,
        pick: usize,
        province: Option<ProvinceId>,
    ) -> Result<KnightId, ActionError> {
        let c = self
            .hire_candidates(kt, k, profession, province)
            .into_iter()
            .nth(pick)
            .ok_or(ActionError::NothingToDo)?;
        let cost = hire_cost(t, profession);
        let court = &self.kingdoms[k].court;
        if court.is_full() {
            return Err(ActionError::CourtFull);
        }
        let first_marshal = profession == Profession::Marshal && court.marshals_hired == 0;
        if !self.kingdoms[k].treasury.try_spend(cost, 0, 0) {
            return Err(ActionError::NoGold { need: cost });
        }
        let court = &mut self.kingdoms[k].court;
        let id = court
            .add(c.into_knight(profession))
            .map_err(|_| ActionError::CourtFull)?;
        court.hires += 1;
        if profession == Profession::Marshal {
            court.marshals_hired += 1;
        }
        if !first_marshal {
            self.infiltrate_on_hire(kt, k, id);
        }
        self.court_event(CourtEvent::Hired {
            kingdom: k,
            knight: id,
        });
        self.refresh(t);
        Ok(id)
    }

    /// Шпион из очереди занимает место только что нанятого рыцаря (самый давний из дождавшихся,
    /// шанс `INFILTRATE_CHANCE` = база + за звезду).
    fn infiltrate_on_hire(&mut self, kt: &KnightTables, k: usize, id: KnightId) {
        let now = self.clock.game_ms;
        let r = &kt.rules;
        let hires = self.kingdoms[k].court.hires as u64;
        let queue = self.kingdoms[k].court.infiltrators.clone();
        for (qi, inf) in queue.iter().enumerate() {
            if now < inf.since_ms + r.infiltrate_min_wait_ms {
                continue;
            }
            let Some(spy) = self.kingdoms[inf.kingdom].court.get(inf.knight) else {
                continue;
            };
            let pct = r.infiltrate_base_pct + r.infiltrate_per_star_pct * spy.stars as i64;
            let mut rng = SimRng::stream(
                self.seed,
                Stream::Spies,
                (k as u64) << 48 | (inf.kingdom as u64) << 40 | (inf.knight as u64) << 20 | hires,
            );
            if !rng.chance_pct(pct) {
                continue;
            }
            self.kingdoms[k].court.infiltrators.remove(qi);
            self.kingdoms[k].court.get_mut(id).unwrap().spy_of = Some((inf.kingdom, inf.knight));
            self.kingdoms[inf.kingdom]
                .court
                .get_mut(inf.knight)
                .unwrap()
                .task = Task::Infiltrated {
                target: k,
                puppet: id,
            };
            self.court_event(CourtEvent::SpyPlaced {
                kingdom: inf.kingdom,
                knight: inf.knight,
                target: k,
            });
            return;
        }
    }

    // -----------------------------------------------------------------------------------------
    // обучение, опыт, навыки
    // -----------------------------------------------------------------------------------------

    /// Обучить: следующая звезда за книги (1000 за звезду, до 5; маршал учится только в бою).
    pub fn educate(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        id: KnightId,
    ) -> Result<u8, ActionError> {
        let kn = self.kingdoms[k]
            .court
            .get(id)
            .ok_or(ActionError::NoKnight)?;
        if kn.profession == Profession::Marshal {
            return Err(ActionError::WrongProfession);
        }
        if matches!(kn.task, Task::Imprisoned { .. }) {
            return Err(ActionError::Busy);
        }
        let cost = kt.educate_cost(kn).ok_or(ActionError::MaxLevel)?;
        if !self.kingdoms[k].treasury.try_spend(0, 0, cost) {
            return Err(ActionError::NoBooks { need: cost });
        }
        let kn = self.kingdoms[k].court.get_mut(id).unwrap();
        kn.stars += 1;
        let stars = kn.stars;
        self.court_event(CourtEvent::Educated {
            kingdom: k,
            knight: id,
            stars,
        });
        self.refresh(t);
        Ok(stars)
    }

    /// Уровень маршала (по опыту).
    pub fn knight_level(&self, kt: &KnightTables, k: usize, id: KnightId) -> u32 {
        self.kingdoms[k]
            .court
            .get(id)
            .map_or(0, |kn| kt.level_for_xp(kn.xp))
    }

    /// Нераспределённые уровни маршала.
    pub fn skill_points(&self, kt: &KnightTables, k: usize, id: KnightId) -> u32 {
        self.kingdoms[k].court.get(id).map_or(0, |kn| {
            kt.level_for_xp(kn.xp).saturating_sub(kn.spent_levels())
        })
    }

    /// Опыт маршалу (бой — Q15; убийство рыцаря/принца/короля — `kt.xp_kill`). Учёность добавляет
    /// процент. Возвращает новый уровень, если он вырос.
    pub fn add_marshal_xp(
        &mut self,
        kt: &KnightTables,
        k: usize,
        id: KnightId,
        xp: u32,
    ) -> Option<u32> {
        let kn = self.kingdoms[k].court.get_mut(id)?;
        if kn.profession != Profession::Marshal {
            return None;
        }
        let before = kt.level_for_xp(kn.xp);
        let gain = MarshalBonuses::of(kt, kn).scaled_xp(xp);
        kn.xp = (kn.xp + gain).min(kt.xp_for_level(MAX_LEVEL));
        let after = kt.level_for_xp(kn.xp);
        if after > before {
            self.court_event(CourtEvent::LevelUp {
                kingdom: k,
                knight: id,
                level: after,
            });
            Some(after)
        } else {
            None
        }
    }

    /// Что предложить при новом уровне: улучшения своих навыков и до трёх новых (если навыков меньше
    /// шести), детерминированно от зерна, рыцаря и уровня (флаг `SKILL_OFFER`).
    pub fn skill_choices(&self, kt: &KnightTables, k: usize, id: KnightId) -> Vec<Skill> {
        let Some(kn) = self.kingdoms[k].court.get(id) else {
            return Vec::new();
        };
        if kn.profession != Profession::Marshal || self.skill_points(kt, k, id) == 0 {
            return Vec::new();
        }
        let mut out: Vec<Skill> = kn
            .skills
            .iter()
            .filter(|(_, l)| *l < MAX_SKILL_LEVEL)
            .map(|(s, _)| *s)
            .collect();
        if kn.skills.len() < MAX_SKILLS {
            let mut pool: Vec<Skill> = Skill::ALL
                .into_iter()
                .filter(|s| kn.skill_level(*s) == 0)
                .collect();
            let mut rng = SimRng::stream(
                self.seed,
                Stream::Knights,
                (k as u64) << 40 | (id as u64) << 8 | kn.spent_levels() as u64,
            );
            for _ in 0..3.min(pool.len()) {
                let i = rng.below(pool.len() as u64) as usize;
                out.push(pool.swap_remove(i));
            }
        }
        out
    }

    /// Взять навык из [`Self::skill_choices`]: новый — уровень 1, свой — +1. Разучить нельзя.
    pub fn learn_skill(
        &mut self,
        kt: &KnightTables,
        k: usize,
        id: KnightId,
        skill: Skill,
    ) -> Result<u8, ActionError> {
        if self.kingdoms[k].court.get(id).is_none() {
            return Err(ActionError::NoKnight);
        }
        if self.skill_points(kt, k, id) == 0 {
            return Err(ActionError::NothingToDo);
        }
        if !self.skill_choices(kt, k, id).contains(&skill) {
            return Err(ActionError::MaxLevel);
        }
        let kn = self.kingdoms[k].court.get_mut(id).unwrap();
        if let Some(e) = kn.skills.iter_mut().find(|(s, _)| *s == skill) {
            e.1 += 1;
            Ok(e.1)
        } else {
            kn.skills.push((skill, 1));
            Ok(1)
        }
    }

    /// Сводка бонусов армии маршала.
    pub fn marshal_bonuses(
        &self,
        kt: &KnightTables,
        k: usize,
        id: KnightId,
    ) -> Option<MarshalBonuses> {
        self.kingdoms[k]
            .court
            .get(id)
            .map(|kn| MarshalBonuses::of(kt, kn))
    }

    // -----------------------------------------------------------------------------------------
    // наместники, поручения
    // -----------------------------------------------------------------------------------------

    /// Кого можно поставить наместником: при дворе, не маршал и не шпион.
    pub fn governor_candidates(&self, k: usize) -> Vec<KnightId> {
        self.kingdoms[k]
            .court
            .knights
            .iter()
            .filter(|(_, kn)| can_govern(kn))
            .map(|(&id, _)| id)
            .collect()
    }

    /// Провинция, где рыцарь наместник.
    pub fn governed_by(&self, k: usize, id: KnightId) -> Option<ProvinceId> {
        self.provinces
            .iter()
            .find(|p| p.owner == Some(k) && p.governor == Some(id))
            .map(|p| p.id)
    }

    /// Снять со всех поручений в своей державе: наместничество, торговые пути.
    pub(crate) fn release_duties(&mut self, k: usize, id: KnightId) {
        self.kingdoms[k].routes.retain(|r| r.merchant != id);
        for p in &mut self.provinces {
            if p.owner == Some(k) && p.governor == Some(id) {
                p.governor = None;
            }
        }
    }

    /// «Вернуть ко двору»: снять наместника, остановить торговлю, отозвать шпиона.
    pub fn back_to_court(
        &mut self,
        t: &SimTables,
        k: usize,
        id: KnightId,
    ) -> Result<(), ActionError> {
        let kn = self.kingdoms[k]
            .court
            .get(id)
            .ok_or(ActionError::NoKnight)?;
        if matches!(kn.task, Task::Imprisoned { .. }) {
            return Err(ActionError::Busy);
        }
        if matches!(
            kn.task,
            Task::Infiltrating { .. } | Task::Infiltrated { .. }
        ) {
            return self.defiltrate(t, k, id);
        }
        self.merchant_recalled(t, k, id);
        self.release_duties(k, id);
        self.refresh(t);
        Ok(())
    }

    /// Остановить торговлю купца.
    pub fn stop_trade(&mut self, t: &SimTables, k: usize, id: KnightId) -> Result<(), ActionError> {
        if !self.kingdoms[k].routes.iter().any(|r| r.merchant == id) {
            return Err(ActionError::NothingToDo);
        }
        self.merchant_recalled(t, k, id);
        self.refresh(t);
        Ok(())
    }

    /// Изгнать рыцаря (королевскую семью — нельзя, её отзывают). Шпион за границей отзывается,
    /// его личина при чужом дворе исчезает.
    pub fn exile(&mut self, t: &SimTables, k: usize, id: KnightId) -> Result<Knight, ActionError> {
        let kn = self.kingdoms[k]
            .court
            .get(id)
            .ok_or(ActionError::NoKnight)?;
        if kn.royal {
            return Err(ActionError::WrongProfession);
        }
        self.leave_abroad(k, id);
        self.dismiss(t, k, id)
    }

    /// Убрать следы рыцаря при чужих дворах: очередь лазутчиков, личина, место в чужой тюрьме.
    pub(crate) fn leave_abroad(&mut self, k: usize, id: KnightId) {
        let Some(kn) = self.kingdoms[k].court.get(id) else {
            return;
        };
        match kn.task {
            Task::Infiltrating { target, .. } => {
                self.kingdoms[target]
                    .court
                    .infiltrators
                    .retain(|i| !(i.kingdom == k && i.knight == id));
            }
            Task::Infiltrated { target, puppet } => {
                self.kingdoms[target].court.remove(puppet);
                self.release_duties(target, puppet);
            }
            Task::Imprisoned { by } => {
                for p in &mut self.kingdoms[by].court.prisoners {
                    if p.origin == Some((k, id)) {
                        p.origin = None;
                    }
                }
            }
            Task::Court => {}
        }
    }

    /// Отозвать короля или принца из двора (место освобождается, опыт и навыки сохраняются).
    pub fn recall_royal(
        &mut self,
        t: &SimTables,
        k: usize,
        id: KnightId,
    ) -> Result<(), ActionError> {
        let kn = self.kingdoms[k]
            .court
            .get(id)
            .ok_or(ActionError::NoKnight)?;
        if !kn.royal {
            return Err(ActionError::WrongProfession);
        }
        if !kn.at_court() {
            return Err(ActionError::Busy);
        }
        self.release_duties(k, id);
        let kn = self.kingdoms[k].court.remove(id).unwrap();
        self.kingdoms[k].court.reserve.push(kn);
        self.refresh(t);
        Ok(())
    }

    /// Назначить отозванного члена семьи (номер в `court.reserve`) на место двора в профессии.
    pub fn assign_royal(
        &mut self,
        t: &SimTables,
        k: usize,
        reserve: usize,
        profession: Profession,
    ) -> Result<KnightId, ActionError> {
        let court = &mut self.kingdoms[k].court;
        if reserve >= court.reserve.len() {
            return Err(ActionError::NoKnight);
        }
        if court.is_full() {
            return Err(ActionError::CourtFull);
        }
        let mut kn = court.reserve.remove(reserve);
        kn.profession = profession;
        let id = court.add(kn).map_err(|_| ActionError::CourtFull)?;
        self.refresh(t);
        Ok(id)
    }

    // -----------------------------------------------------------------------------------------
    // шпионы
    // -----------------------------------------------------------------------------------------

    /// «Заслать лазутчиком»: шпион встаёт в очередь при дворе `target` и ждёт, пока там наймут
    /// рыцаря (глаз под портретом).
    pub fn infiltrate(&mut self, k: usize, id: KnightId, target: usize) -> Result<(), ActionError> {
        if target == k || target >= self.kingdoms.len() {
            return Err(ActionError::NothingToDo);
        }
        if self.kingdoms[target].provinces.is_empty() {
            return Err(ActionError::NothingToDo);
        }
        let now = self.clock.game_ms;
        let kn = self.kingdoms[k]
            .court
            .get(id)
            .ok_or(ActionError::NoKnight)?;
        if kn.profession != Profession::Spy || kn.royal {
            return Err(ActionError::WrongProfession);
        }
        if !kn.at_court() {
            return Err(ActionError::Busy);
        }
        self.release_duties(k, id);
        self.kingdoms[k].court.get_mut(id).unwrap().task = Task::Infiltrating {
            target,
            since_ms: now,
        };
        self.kingdoms[target].court.infiltrators.push(Infiltrator {
            kingdom: k,
            knight: id,
            since_ms: now,
        });
        Ok(())
    }

    /// Отозвать шпиона (из очереди или из-под личины).
    pub fn defiltrate(&mut self, t: &SimTables, k: usize, id: KnightId) -> Result<(), ActionError> {
        let kn = self.kingdoms[k]
            .court
            .get(id)
            .ok_or(ActionError::NoKnight)?;
        if !matches!(
            kn.task,
            Task::Infiltrating { .. } | Task::Infiltrated { .. }
        ) {
            return Err(ActionError::NothingToDo);
        }
        self.leave_abroad(k, id);
        self.kingdoms[k].court.get_mut(id).unwrap().task = Task::Court;
        self.refresh(t);
        Ok(())
    }

    /// Шанс контрразведки двора `k` поймать одного лазутчика за проверку, %: сумма по своим
    /// шпионам дома `counter_pct[звёзды]`, шпион 5★ ловит всех (FAQ).
    pub fn counter_spy_pct(&self, kt: &KnightTables, k: usize) -> i64 {
        let pct: i64 = self.kingdoms[k]
            .court
            .knights
            .values()
            .filter(|kn| kn.profession == Profession::Spy && kn.at_court() && kn.spy_of.is_none())
            .map(|kn| kt.rules.counter_pct[kn.stars.min(5) as usize])
            .sum();
        pct.min(100)
    }

    /// Время двора: проверки контрразведки (раз в `counter_check_ms`). Звать после тактов.
    pub fn court_update(&mut self, t: &SimTables, kt: &KnightTables) {
        let now = self.clock.game_ms;
        let mut changed = false;
        for k in 0..self.kingdoms.len() {
            let next = self.kingdoms[k].court.next_check_ms;
            if next == 0 {
                self.kingdoms[k].court.next_check_ms = now + kt.rules.counter_check_ms;
                continue;
            }
            if now < next {
                continue;
            }
            self.kingdoms[k].court.next_check_ms = now + kt.rules.counter_check_ms;
            changed |= self.counter_check(t, kt, k, now);
        }
        if changed {
            self.refresh(t);
        }
    }

    fn counter_check(&mut self, t: &SimTables, kt: &KnightTables, k: usize, now: u64) -> bool {
        let base = self.counter_spy_pct(kt, k);
        let mut rng = SimRng::stream(
            self.seed,
            Stream::Spies,
            (1 << 62) | ((k as u64) << 40) | (now / 1000),
        );
        let mut caught = false;
        // личины
        let puppets: Vec<(KnightId, (usize, KnightId))> = self.kingdoms[k]
            .court
            .knights
            .iter()
            .filter_map(|(&id, kn)| kn.spy_of.map(|o| (id, o)))
            .collect();
        for (puppet, (owner, spy)) in puppets {
            let burned = self.kingdoms[owner]
                .court
                .get(spy)
                .is_some_and(|s| s.burned.contains(&k));
            let pct = if burned { 100 } else { base };
            if pct > 0 && rng.chance_pct(pct) {
                let face = self.kingdoms[k].court.remove(puppet).unwrap();
                self.release_duties(k, puppet);
                self.jail_spy(t, k, owner, spy, face, now);
                caught = true;
            }
        }
        // очередь
        let queue = self.kingdoms[k].court.infiltrators.clone();
        for inf in queue {
            let Some(spy) = self.kingdoms[inf.kingdom].court.get(inf.knight) else {
                continue;
            };
            let pct = if spy.burned.contains(&k) { 100 } else { base };
            if pct > 0 && rng.chance_pct(pct) {
                let face = spy.clone();
                self.kingdoms[k]
                    .court
                    .infiltrators
                    .retain(|i| !(i.kingdom == inf.kingdom && i.knight == inf.knight));
                self.jail_spy(t, k, inf.kingdom, inf.knight, face, now);
                caught = true;
            }
        }
        caught
    }

    /// Пойманный шпион в тюрьму `k` (или смерть, если мест нет).
    pub(crate) fn jail_spy(
        &mut self,
        t: &SimTables,
        k: usize,
        owner: usize,
        spy: KnightId,
        mut face: Knight,
        now: u64,
    ) {
        self.court_event(CourtEvent::CaughtSpy { kingdom: k });
        self.court_event(CourtEvent::SpyCaught {
            kingdom: owner,
            knight: spy,
            target: k,
        });
        if let Some(s) = self.kingdoms[owner].court.get_mut(spy)
            && !s.burned.contains(&k)
        {
            s.burned.push(k);
        }
        if self.kingdoms[k].court.is_full() {
            self.knight_killed(t, owner, spy, DeathCause::NoRoom);
            return;
        }
        face.spy_of = None;
        face.task = Task::Court;
        self.kingdoms[k].court.prisoners.push(Prisoner {
            knight: face,
            origin: Some((owner, spy)),
            revealed: false,
            spy: true,
            since_ms: now,
        });
        if let Some(s) = self.kingdoms[owner].court.get_mut(spy) {
            s.task = Task::Imprisoned { by: k };
        }
    }

    // -----------------------------------------------------------------------------------------
    // плен и смерть (крючки боя — Q15)
    // -----------------------------------------------------------------------------------------

    /// Рыцарь `id` державы `owner` взят в плен державой `by` (бой, Q15). Мест в тюрьме нет —
    /// маршала и шпиона убивают. Возвращает `true`, если он в плену, `false` — если погиб.
    pub fn capture_knight(&mut self, t: &SimTables, owner: usize, id: KnightId, by: usize) -> bool {
        let Some(kn) = self.kingdoms[owner].court.get(id) else {
            return false;
        };
        if self.kingdoms[by].court.is_full() {
            self.knight_killed(t, owner, id, DeathCause::NoRoom);
            return false;
        }
        let mut face = kn.clone();
        face.task = Task::Court;
        face.spy_of = None;
        self.leave_abroad(owner, id);
        self.release_duties(owner, id);
        let now = self.armies.time_ms;
        self.kingdoms[by].court.prisoners.push(Prisoner {
            knight: face,
            origin: Some((owner, id)),
            revealed: true,
            spy: false,
            since_ms: now,
        });
        self.kingdoms[owner].court.get_mut(id).unwrap().task = Task::Imprisoned { by };
        self.court_event(CourtEvent::Captured {
            kingdom: owner,
            knight: id,
            by,
        });
        self.refresh(t);
        true
    }

    /// Рыцарь погиб (бой, казнь, пытка, нет мест в тюрьме). Член семьи уходит в очередь
    /// `family.deaths`: король — наследование, принц — траур (Q10, [`SimWorld::family_update`]).
    pub fn knight_killed(
        &mut self,
        t: &SimTables,
        k: usize,
        id: KnightId,
        cause: DeathCause,
    ) -> Option<Knight> {
        self.kingdoms[k].court.get(id)?;
        self.leave_abroad(k, id);
        self.release_duties(k, id);
        let kn = self.kingdoms[k].court.remove(id)?;
        let name = kn.name.clone();
        self.court_event(CourtEvent::Died {
            kingdom: k,
            name,
            cause,
        });
        // король или принц: наследование и прочее разбирает семья (Q10, `family_update`)
        if let Some(m) = kn.member {
            self.kingdoms[k].court.family.deaths.push((m, cause));
        }
        self.refresh(t);
        Some(kn)
    }

    /// Цена выкупа пленника: цена найма + `ransom_per_star` × (звёзды или уровень) (`RANSOM_PRICE`).
    pub fn ransom_price(&self, t: &SimTables, kt: &KnightTables, p: &Prisoner) -> i64 {
        let grade = (p.knight.stars as u32).max(kt.level_for_xp(p.knight.xp)) as i64;
        hire_cost(t, p.knight.profession) + kt.rules.ransom_per_star * grade
    }

    fn prisoner(&self, k: usize, pi: usize) -> Result<&Prisoner, ActionError> {
        self.kingdoms[k]
            .court
            .prisoners
            .get(pi)
            .ok_or(ActionError::NoKnight)
    }

    /// Отпустить пленника `pi` из тюрьмы `k` домой (хозяин жив — его рыцарь снова при дворе).
    pub(crate) fn release_prisoner(&mut self, k: usize, pi: usize) -> Prisoner {
        let p = self.kingdoms[k].court.prisoners.remove(pi);
        if let Some((owner, id)) = p.origin
            && let Some(kn) = self.kingdoms[owner].court.get_mut(id)
        {
            kn.task = Task::Court;
        }
        p
    }

    /// Пытать: пленник может умереть (`TORTURE`), шпион — признаться, на кого работает. Держава
    /// теряет Силу (`TORTURE_KP`).
    pub fn torture_prisoner(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        pi: usize,
    ) -> Result<(), ActionError> {
        let p = self.prisoner(k, pi)?.clone();
        let r = &kt.rules;
        let mut rng = SimRng::stream(
            self.seed,
            Stream::Spies,
            (2 << 60) | ((k as u64) << 40) | ((pi as u64) << 24) | (self.clock.game_ms / 1000),
        );
        let kd = &mut self.kingdoms[k];
        kd.power = (kd.power - r.torture_kp).clamp(KP_MIN, KP_MAX);
        let died = rng.chance_pct(r.torture_death_pct);
        let mut confessed = None;
        if !died && p.spy && !p.revealed && rng.chance_pct(r.torture_confess_pct) {
            self.kingdoms[k].court.prisoners[pi].revealed = true;
            confessed = p.origin.map(|(o, _)| o);
        }
        if died {
            self.kingdoms[k].court.prisoners.remove(pi);
            if let Some((owner, id)) = p.origin {
                self.knight_killed(t, owner, id, DeathCause::Tortured);
            }
        }
        self.court_event(CourtEvent::Tortured {
            kingdom: k,
            died,
            confessed,
        });
        self.refresh(t);
        Ok(())
    }

    /// Объявить войну хозяину пленника (если он известен).
    pub fn declare_war_prisoner(
        &mut self,
        t: &SimTables,
        k: usize,
        pi: usize,
    ) -> Result<(), ActionError> {
        let p = self.prisoner(k, pi)?;
        let owner = match (p.revealed, p.origin) {
            (true, Some((o, _))) => o,
            _ => return Err(ActionError::NothingToDo),
        };
        if self.at_war(k, owner) {
            return Err(ActionError::AtWar);
        }
        self.declare_war(t, k, owner);
        Ok(())
    }

    /// Потребовать выкуп: хозяин платит, если может (ответ ИИ — интерим `RANSOM_AI`, Q11).
    pub fn ask_ransom_prisoner(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        pi: usize,
    ) -> Result<i64, ActionError> {
        let p = self.prisoner(k, pi)?;
        let owner = match (p.revealed, p.origin) {
            (true, Some((o, _))) => o,
            _ => return Err(ActionError::NothingToDo),
        };
        let price = self.ransom_price(t, kt, p);
        if !self.kingdoms[owner].treasury.try_spend(price, 0, 0) {
            return Err(ActionError::NoGold { need: price });
        }
        self.kingdoms[k].treasury.gold += price;
        self.release_prisoner(k, pi);
        self.court_event(CourtEvent::Ransomed {
            kingdom: k,
            owner,
            gold: price,
        });
        self.refresh(t);
        Ok(price)
    }

    /// Отпустить пленника.
    pub fn free_prisoner(&mut self, t: &SimTables, k: usize, pi: usize) -> Result<(), ActionError> {
        self.prisoner(k, pi)?;
        let p = self.release_prisoner(k, pi);
        self.court_event(CourtEvent::Freed {
            kingdom: k,
            owner: p.origin.map(|(o, _)| o),
        });
        self.refresh(t);
        Ok(())
    }

    /// Казнить пленника (отношения — Q11).
    pub fn execute_prisoner(
        &mut self,
        t: &SimTables,
        k: usize,
        pi: usize,
    ) -> Result<(), ActionError> {
        self.prisoner(k, pi)?;
        let p = self.kingdoms[k].court.prisoners.remove(pi);
        if let Some((owner, id)) = p.origin {
            self.knight_killed(t, owner, id, DeathCause::Executed);
        } else {
            let name = p.knight.name.clone();
            self.court_event(CourtEvent::Died {
                kingdom: k,
                name,
                cause: DeathCause::Executed,
            });
        }
        self.refresh(t);
        Ok(())
    }

    /// Свой рыцарь в чужом плену: где сидит и номер в чужой тюрьме.
    fn jail_of(&self, k: usize, id: KnightId) -> Option<(usize, usize)> {
        let Task::Imprisoned { by } = self.kingdoms[k].court.get(id)?.task else {
            return None;
        };
        let pi = self.kingdoms[by]
            .court
            .prisoners
            .iter()
            .position(|p| p.origin == Some((k, id)))?;
        Some((by, pi))
    }

    /// Предложить выкуп за своего пленника (тюремщик-ИИ соглашается — интерим `RANSOM_AI`).
    pub fn offer_ransom(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        id: KnightId,
    ) -> Result<i64, ActionError> {
        let (by, pi) = self.jail_of(k, id).ok_or(ActionError::NothingToDo)?;
        let price = self.ransom_price(t, kt, &self.kingdoms[by].court.prisoners[pi]);
        if !self.kingdoms[k].treasury.try_spend(price, 0, 0) {
            return Err(ActionError::NoGold { need: price });
        }
        self.kingdoms[by].treasury.gold += price;
        self.release_prisoner(by, pi);
        self.court_event(CourtEvent::Ransomed {
            kingdom: by,
            owner: k,
            gold: price,
        });
        self.refresh(t);
        Ok(price)
    }

    /// Отказаться от своего пленника: место при дворе освобождается.
    pub fn abandon_prisoner(
        &mut self,
        t: &SimTables,
        k: usize,
        id: KnightId,
    ) -> Result<Knight, ActionError> {
        self.jail_of(k, id).ok_or(ActionError::NothingToDo)?;
        self.leave_abroad(k, id);
        self.dismiss(t, k, id)
    }

    // -----------------------------------------------------------------------------------------
    // чтение для UI
    // -----------------------------------------------------------------------------------------

    /// Свободных мест при дворе.
    pub fn free_slots(&self, k: usize) -> usize {
        COURT_SLOTS.saturating_sub(self.kingdoms[k].court.occupied())
    }

    /// Ждёт ли наш шпион при чужом дворе (глаз под портретом).
    pub fn is_waiting_spy(&self, k: usize, id: KnightId) -> bool {
        self.kingdoms[k]
            .court
            .get(id)
            .is_some_and(|kn| matches!(kn.task, Task::Infiltrating { .. }))
    }

    /// Король (если при дворе).
    pub fn king_knight(&self, k: usize) -> Option<(KnightId, &Knight)> {
        let id = self.kingdoms[k].court.king()?;
        Some((id, self.kingdoms[k].court.get(id)?))
    }

    /// Королевская роль → может ли быть отозван (король и принцы).
    pub fn is_royal(&self, k: usize, id: KnightId) -> bool {
        self.kingdoms[k]
            .court
            .get(id)
            .is_some_and(|kn| matches!(kn.royal_role, Some(RoyalRole::King | RoyalRole::Prince(_))))
    }
}

/// Может ли рыцарь быть наместником: при дворе, не маршал и не шпион.
pub fn can_govern(kn: &Knight) -> bool {
    kn.at_court() && !matches!(kn.profession, Profession::Marshal | Profession::Spy)
}
