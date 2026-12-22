//! Королевская семья на мире кампании (Q10): старт семей, такт (рост детей, рождения, бездетность,
//! женитьба холостого короля, смерть от старости), смерть короля и наследование (сыновья, спор рыцарей
//! двора, случайный рыцарь), мятеж братьев, смута, претензии родственных домов, браки, служба членов
//! семьи при дворе, крючки талантов для других задач.
//!
//! Время семьи — `clock.game_ms`: [`SimWorld::family_update`] зовётся после тактов ядра (Bevy — каждый кадр),
//! такт семьи — раз в игровую минуту. Формулы и флаги — [`super::family`], `docs/SIM-FAMILY.md`.

use crate::data::politmap::ProvinceId;
use crate::data::world::WorldData;

use super::court::{Knight, KnightId, RoyalRole, Special, Task};
use super::family::*;
use super::happiness::{DynastyEvent, rebel_squads};
use super::knights::{KnightTables, MAX_SKILL_LEVEL, MAX_SKILLS, Skill};
use super::knights_world::DeathCause;
use super::power::{KP_MAX, KP_MIN, KpLoss};
use super::rng::{SimRng, Stream};
use super::tables::{Faith, Profession, SimTables};
use super::world::{ActionError, SimEvent, SimWorld};

/// Где рыцарь члена семьи.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Post {
    /// В слоте двора (служит; король при дворе детей не зачинает).
    Court(KnightId),
    /// В резерве (`court.reserve`): не служит.
    Reserve(usize),
}

/// Вестей в свитке игрока — не больше.
const NOTICES_CAP: usize = 32;

impl SimWorld {
    fn fam(&self, k: usize) -> &Family {
        &self.kingdoms[k].court.family
    }

    fn fam_mut(&mut self, k: usize) -> &mut Family {
        &mut self.kingdoms[k].court.family
    }

    /// Поток RNG семьи: держава, игровое время, назначение.
    fn family_rng(&self, k: usize, salt: u64) -> SimRng {
        SimRng::stream(
            self.seed,
            Stream::Family,
            (k as u64) << 52 ^ (salt & 0xff) << 44 ^ self.clock.game_ms,
        )
    }

    /// Событие семьи: в общий поток и в вести игрока, если касается его державы.
    fn family_event(&mut self, e: FamilyEvent) {
        // Q11: отношения (браки, претензии) и смена королей — в дипломатию
        self.diplomacy_family_hook(&e);
        if let Some(p) = self.player {
            let concerns = match &e {
                FamilyEvent::Born { kingdom, .. }
                | FamilyEvent::Grown { kingdom, .. }
                | FamilyEvent::Infertile { kingdom, .. }
                | FamilyEvent::KingDied { kingdom, .. }
                | FamilyEvent::Crowned { kingdom, .. }
                | FamilyEvent::BrothersRebel { kingdom, .. }
                | FamilyEvent::Spinoff { kingdom, .. }
                | FamilyEvent::ChildDied { kingdom, .. } => *kingdom == p,
                FamilyEvent::Married { a, b, .. } => *a == p || *b == Some(p),
                FamilyEvent::Claim {
                    claimant,
                    split,
                    outcome,
                    ..
                } => outcome.is_some() && (*claimant == p || *split == p),
                FamilyEvent::SpyCrowned { kingdom, spy_owner } => *kingdom == p || *spy_owner == p,
                FamilyEvent::Relation { .. } => false,
            };
            if concerns {
                let now = self.clock.game_ms;
                let n = &mut self.fam_mut(p).notices;
                n.push((now, e.clone()));
                if n.len() > NOTICES_CAP {
                    n.remove(0);
                }
            }
        }
        self.events.push(SimEvent::Family(e));
    }

    // -----------------------------------------------------------------------------------------
    // старт
    // -----------------------------------------------------------------------------------------

    /// Заведены ли семьи всех держав.
    pub fn families_ready(&self) -> bool {
        self.kingdoms.iter().all(|k| k.court.family.ready)
    }

    /// Семьи держав по `kings/<держава>;<эпоха>.txt`: король (рыцарь двора Q9), королева, принцы (рыцари
    /// резерва), принцессы. Каждому — срок жизни и стадия возраста Random(1, 4) (`FUN_005b6980`), таланты.
    /// Зовёт [`SimWorld::init_courts`]. Повторный вызов (и после загрузки сохранения) ничего не меняет.
    pub fn init_families(&mut self, t: &SimTables, kt: &KnightTables, world: &WorldData) {
        self.init_courts(kt, world);
        let setup = world.period(self.period);
        let now = self.clock.game_ms as i64;
        let mut any = false;
        for ki in 0..self.kingdoms.len() {
            if self.kingdoms[ki].court.family.ready {
                continue;
            }
            any = true;
            let arab = self.kingdoms[ki].religion.faith() == Faith::Muslim;
            let data = setup.kingdoms.get(ki).and_then(|k| k.family.clone());
            let mut rng = SimRng::stream(self.seed, Stream::Family, 1 << 60 | ki as u64);
            let mut fam = Family::default();
            let start_member = |fam: &mut Family, rng: &mut SimRng, sex, name: String, portrait| {
                let life = roll_lifespan(rng);
                let (born, die) =
                    born_at_stage(now, life, rng.range(ACCESSION_STAGES.0, ACCESSION_STAGES.1));
                let talents = roll_talents(rng);
                Member {
                    id: fam.alloc_id(),
                    sex,
                    name,
                    portrait,
                    born_ms: born,
                    die_ms: die,
                    talents,
                    origin: None,
                    spouse: None,
                    grown: true,
                }
            };
            if let Some(kid) = self.kingdoms[ki].court.king() {
                // у державы без `kings/*.txt` двор Q9 зовёт короля заглушкой «Otto» — имя из региона столицы
                if data.as_ref().and_then(|d| d.king.as_ref()).is_none() {
                    let name = self.new_face(kt, ki, Sex::Male, &mut rng).0;
                    self.kingdoms[ki].court.get_mut(kid).unwrap().name = name;
                }
                let kn = self.kingdoms[ki].court.get(kid).unwrap().clone();
                let m = start_member(&mut fam, &mut rng, Sex::Male, kn.name.clone(), kn.portrait);
                let kn = self.kingdoms[ki].court.get_mut(kid).unwrap();
                kn.member = Some(m.id);
                kn.royal_blood = true;
                fam.king = Some(m);
            }
            if let Some(d) = data {
                if fam.king.is_some()
                    && let Some(q) = &d.queen
                {
                    let portrait = lady_portrait(kt, arab, rng.next_u64());
                    let mut m = start_member(
                        &mut fam,
                        &mut rng,
                        Sex::Female,
                        format!("{}.f", q.name),
                        portrait,
                    );
                    m.talents = [0; TALENTS];
                    fam.queen = Some(m);
                }
                for (i, p) in d.princes.iter().take(MAX_SONS).enumerate() {
                    let portrait = match p.icon {
                        Some(ic) if !arab => {
                            let (first, n) = kt.portraits.euro_noble;
                            first + (ic as u16).min(n.saturating_sub(1))
                        }
                        _ => kt.portrait_for(arab, rng.next_u64()),
                    };
                    let m = start_member(
                        &mut fam,
                        &mut rng,
                        Sex::Male,
                        format!("{}.m", p.name),
                        portrait,
                    );
                    let mut kn = prince_knight(&m, i as u8);
                    // навыки принца из `kings/*.txt` (`s_1`) — как у короля в `init_courts`
                    for s in &p.skills {
                        let Some(skill) = Skill::parse(&s.skill) else {
                            continue;
                        };
                        if kn.skills.len() < MAX_SKILLS
                            && !kn.skills.iter().any(|(x, _)| *x == skill)
                        {
                            kn.skills
                                .push((skill, (s.level as u8).clamp(1, MAX_SKILL_LEVEL)));
                        }
                    }
                    kn.xp = kt.xp_for_level(kn.spent_levels());
                    self.kingdoms[ki].court.reserve.push(kn);
                    fam.children.push(m);
                }
                for p in d.princesses.iter().take(MAX_DAUGHTERS) {
                    let portrait = lady_portrait(kt, arab, rng.next_u64());
                    let m = start_member(
                        &mut fam,
                        &mut rng,
                        Sex::Female,
                        format!("{}.f", p.name),
                        portrait,
                    );
                    fam.children.push(m);
                }
                fam.children.sort_by_key(|c| c.born_ms);
            }
            fam.crowned_ms = self.clock.game_ms;
            fam.next_tick_ms = self.clock.game_ms + FAMILY_TICK_MS;
            fam.reigns = 1;
            fam.ready = true;
            self.kingdoms[ki].king_economy =
                fam.king.as_ref().map_or(0, |k| k.talent(Talent::Economy));
            self.kingdoms[ki].court.family = fam;
        }
        if any {
            self.refresh(t);
        }
    }

    // -----------------------------------------------------------------------------------------
    // время
    // -----------------------------------------------------------------------------------------

    /// Время семьи: разбор погибших (`knight_killed`), раз в минуту — такт (`FUN_005b9470`).
    /// Звать после тактов ядра.
    pub fn family_update(&mut self, t: &SimTables, ft: &FamilyTables, kt: &KnightTables) {
        let now = self.clock.game_ms;
        let mut changed = false;
        for k in 0..self.kingdoms.len() {
            if !self.fam(k).ready {
                continue;
            }
            changed |= self.process_family_deaths(t, ft, kt, k);
            if self.kingdoms[k].provinces.is_empty() || now < self.fam(k).next_tick_ms {
                continue;
            }
            self.fam_mut(k).next_tick_ms = now + FAMILY_TICK_MS;
            changed |= self.family_tick(t, ft, kt, k);
        }
        if changed {
            self.refresh(t);
        }
    }

    fn process_family_deaths(
        &mut self,
        t: &SimTables,
        ft: &FamilyTables,
        kt: &KnightTables,
        k: usize,
    ) -> bool {
        let mut any = false;
        while !self.fam(k).deaths.is_empty() {
            let (m, cause) = self.fam_mut(k).deaths.remove(0);
            any = true;
            if self.fam(k).is_king(m) {
                self.succession(t, ft, kt, k, cause);
            } else if let Some(i) = self.fam(k).children.iter().position(|c| c.id == m) {
                let c = self.fam_mut(k).children.remove(i);
                if self.fam(k).heir == Some(m) {
                    self.fam_mut(k).heir = None;
                }
                self.kingdoms[k]
                    .mood
                    .dynasty_event(&t.happiness, DynastyEvent::ChildDied);
                self.family_event(FamilyEvent::ChildDied {
                    kingdom: k,
                    name: c.name,
                });
            }
        }
        any
    }

    /// Такт семьи одной державы. `true` — что-то изменилось.
    fn family_tick(
        &mut self,
        t: &SimTables,
        ft: &FamilyTables,
        kt: &KnightTables,
        k: usize,
    ) -> bool {
        let now = self.clock.game_ms as i64;
        let mut changed = false;
        // 1. дети входят в возраст (стадия ≥ 1): у принца — рыцарь в резерве двора
        let growing: Vec<MemberId> = self
            .fam(k)
            .children
            .iter()
            .filter(|c| !c.grown && age_stage(c.born_ms, c.die_ms, now) >= 1)
            .map(|c| c.id)
            .collect();
        for id in growing {
            let sons_before = self.fam(k).sons().filter(|c| c.grown).count() as u8;
            let c = self.fam_mut(k).child_mut(id).unwrap();
            c.grown = true;
            let c = c.clone();
            if c.sex == Sex::Male {
                self.kingdoms[k]
                    .court
                    .reserve
                    .push(prince_knight(&c, sons_before));
            }
            self.family_event(FamilyEvent::Grown {
                kingdom: k,
                member: id,
                sex: c.sex,
                name: c.name,
            });
            changed = true;
        }
        // 2. король умирает от старости (королева и дети — нет)
        let Some(king) = self.fam(k).king.clone() else {
            return changed;
        };
        if now > king.die_ms {
            self.king_dies(t, ft, kt, k, DeathCause::Age);
            return true;
        }
        // 3. плодовитость: бездетность 1 из 20, иначе расписание 1…6 рождений
        let mut rng = self.family_rng(k, 2);
        match self.fam(k).fertility {
            Fertility::Unknown if self.fam(k).births.is_empty() => {
                if rng.range(1, INFERTILE_ONE_IN) == 13 {
                    let at = infertile_announce_ms(king.born_ms, king.die_ms, rng.next_u64());
                    self.fam_mut(k).fertility = Fertility::Infertile { announce_ms: at };
                } else {
                    let b = schedule_births(&mut rng, now, king.die_ms);
                    let f = self.fam_mut(k);
                    f.births = b;
                    f.fertility = Fertility::Decided;
                }
            }
            Fertility::Infertile { announce_ms } if now >= announce_ms => {
                self.fam_mut(k).fertility = Fertility::Decided;
                self.family_event(FamilyEvent::Infertile {
                    kingdom: k,
                    king: king.name.clone(),
                });
                changed = true;
            }
            _ => {}
        }
        // 4. подошедшие рождения: нужен брак; король на службе при дворе детей не зачинает
        while self.fam(k).births.first().is_some_and(|&b| b <= now) {
            self.fam_mut(k).births.remove(0);
            let at_court = KING_AT_COURT_NO_CHILDREN
                && matches!(self.member_post(k, king.id), Some(Post::Court(_)));
            if self.fam(k).queen.is_some() && !at_court {
                changed |= self.royal_birth(t, kt, k, None).is_some();
            }
        }
        // 5. холостой король через 10 минут после коронации женится на знатной девице
        if self.fam(k).queen.is_none()
            && !self.celibate(k)
            && self.fam(k).crowned_ms + AUTOMARRY_MS < now as u64
        {
            let _ = self.marry_noble(t, kt, k, king.id);
            changed = true;
        }
        changed
    }

    /// Родить ребёнка королю `k` сейчас (такт семьи; событие «Королевский отпрыск» Q20). `sex = None` —
    /// пол по правилу 1.05. Нужна королева и свободное место (три сына и три дочери — не больше).
    pub fn royal_birth(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        sex: Option<Sex>,
    ) -> Option<MemberId> {
        self.fam(k).king.as_ref()?;
        self.fam(k).queen.as_ref()?;
        let mut rng = self.family_rng(k, 3 + self.fam(k).children.len() as u64);
        let sons = self.fam(k).sons().count();
        let daughters = self.fam(k).daughters().count();
        let sex = match sex {
            Some(Sex::Male) if sons < MAX_SONS => Sex::Male,
            Some(Sex::Female) if daughters < MAX_DAUGHTERS => Sex::Female,
            _ => birth_sex(rng.range(0, 100), sons, daughters)?,
        };
        let (name, portrait) = self.new_face(kt, k, sex, &mut rng);
        let now = self.clock.game_ms as i64;
        let life = roll_lifespan(&mut rng);
        let talents = roll_talents(&mut rng);
        let f = self.fam_mut(k);
        let id = f.alloc_id();
        f.children.push(Member {
            id,
            sex,
            name: name.clone(),
            portrait,
            born_ms: now,
            die_ms: now + life,
            talents,
            origin: None,
            spouse: None,
            grown: false,
        });
        self.kingdoms[k]
            .mood
            .dynasty_event(&t.happiness, DynastyEvent::HeirBorn);
        self.family_event(FamilyEvent::Born {
            kingdom: k,
            member: id,
            sex,
            name,
        });
        Some(id)
    }

    /// Имя и портрет нового лица державы `k` (регион имён столицы, `regions_<эпоха>.ini`), без повторов
    /// имён в семье.
    fn new_face(&self, kt: &KnightTables, k: usize, sex: Sex, rng: &mut SimRng) -> (String, u16) {
        let capital = self.kingdoms[k]
            .capital
            .and_then(|c| self.province(c))
            .map_or("", |p| p.key.as_str());
        let r = kt.region(kt.region_of(self.period, capital));
        let (list, suffix, fallback) = match sex {
            Sex::Male => (&r.male, "m", "Otto"),
            Sex::Female => (&r.female, "f", "Anna"),
        };
        let fam = self.fam(k);
        let mut name = format!("{fallback}.{suffix}");
        for _ in 0..8 {
            if list.is_empty() {
                break;
            }
            name = format!("{}.{suffix}", list[rng.below(list.len() as u64) as usize]);
            let taken = fam
                .king
                .iter()
                .chain(fam.queen.iter())
                .chain(fam.children.iter())
                .any(|m| m.name == name);
            if !taken {
                break;
            }
        }
        let portrait = match sex {
            Sex::Male => kt.portrait_for(r.arab, rng.next_u64()),
            Sex::Female => lady_portrait(kt, r.arab, rng.next_u64()),
        };
        (name, portrait)
    }

    // -----------------------------------------------------------------------------------------
    // смерть короля и наследование
    // -----------------------------------------------------------------------------------------

    /// Король державы `k` умер (старость, бой, убийство — Q13/Q15/Q20): его рыцарь уходит, трон
    /// наследуется сразу. `false` — короля нет.
    pub fn king_dies(
        &mut self,
        t: &SimTables,
        ft: &FamilyTables,
        kt: &KnightTables,
        k: usize,
        cause: DeathCause,
    ) -> bool {
        let Some(id) = self.fam(k).king.as_ref().map(|m| m.id) else {
            return false;
        };
        match self.member_post(k, id) {
            Some(Post::Court(kid)) => {
                // рыцарь уходит через двор (поручения, чужие дворы, событие `Died`); смерть — в очередь
                self.knight_killed(t, k, kid, cause);
            }
            Some(Post::Reserve(i)) => {
                self.kingdoms[k].court.reserve.remove(i);
                self.fam_mut(k).deaths.push((id, cause));
            }
            None => self.fam_mut(k).deaths.push((id, cause)),
        }
        self.process_family_deaths(t, ft, kt, k);
        self.refresh(t);
        true
    }

    /// Рыцари двора, которые могут взять трон, в порядке выбора (`FUN_005b8bd0`, `FUN_005b5120`): не папа
    /// и не патриарх, не свой шпион, не в плену и не за границей (чужой шпион под личиной — может: тогда
    /// держава становится марионеткой). Игроку — по убыванию очков, ИИ — по возрастанию (так в 1.05).
    pub fn throne_candidates(&self, kt: &KnightTables, k: usize) -> Vec<(KnightId, i64)> {
        let court = &self.kingdoms[k].court;
        let mut v: Vec<(KnightId, i64)> = court
            .knights
            .iter()
            .filter(|(_, kn)| {
                kn.member.is_none()
                    && kn.royal_role.is_none()
                    && !matches!(kn.special, Special::Pope | Special::Patriarch)
                    && !(kn.profession == Profession::Spy && kn.spy_of.is_none())
                    && kn.task == Task::Court
            })
            .map(|(&id, kn)| {
                let level = (kn.profession == Profession::Marshal).then(|| kt.level_for_xp(kn.xp));
                let gov = self.governed_by(k, id).is_some();
                (id, throne_score(level, kn.stars, kn.royal_blood, gov))
            })
            .collect();
        if self.player == Some(k) {
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        } else {
            v.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        }
        v
    }

    /// Наследование (`FUN_005b8bd0` + вести `FUN_005b8350`).
    fn succession(
        &mut self,
        t: &SimTables,
        ft: &FamilyTables,
        kt: &KnightTables,
        k: usize,
        cause: DeathCause,
    ) {
        let now = self.clock.game_ms;
        let mut rng = self.family_rng(k, 1);
        let Some(old) = self.fam_mut(k).king.take() else {
            return;
        };
        // родство считаем до того, как семья распадётся
        let kin = self.kin_of(k);
        self.family_event(FamilyEvent::KingDied {
            kingdom: k,
            king: old.name.clone(),
            cause,
        });
        if cause != DeathCause::Age {
            self.kp_penalty(t, k, KpLoss::KingKilled);
        }
        self.kingdoms[k]
            .mood
            .dynasty_event(&t.happiness, DynastyEvent::KingDied);

        // 1. сыновья, вошедшие в возраст: назначенный наследник, иначе старший
        let mut sons: Vec<(i64, MemberId)> = self
            .fam(k)
            .children
            .iter()
            .filter(|c| c.sex == Sex::Male && c.grown)
            .map(|c| (c.born_ms, c.id))
            .collect();
        sons.sort();
        let (how, mut king, candidates) = if let Some(&(_, eldest)) = sons.first() {
            let pick = self
                .fam(k)
                .heir
                .filter(|h| sons.iter().any(|s| s.1 == *h))
                .unwrap_or(eldest);
            let how = if sons.len() == 1 {
                Accession::OnlySon
            } else if pick != eldest {
                Accession::Heir
            } else {
                Accession::Eldest
            };
            let i = self
                .fam(k)
                .children
                .iter()
                .position(|c| c.id == pick)
                .unwrap();
            let m = self.fam_mut(k).children.remove(i);
            (how, m, sons.len())
        } else {
            // 2. спор рыцарей двора; 3. никому не известный рыцарь
            self.kp_penalty(t, k, KpLoss::NoHeirs);
            let cands = self.throne_candidates(kt, k);
            if let Some(&(kid, _)) = cands.first() {
                let kn = self.kingdoms[k].court.get(kid).unwrap().clone();
                let m = self.crown_stranger(k, &kn, &mut rng);
                let kn = self.kingdoms[k].court.get_mut(kid).unwrap();
                kn.member = Some(m.id);
                (Accession::Noble, m, cands.len())
            } else {
                let sex = Sex::Male;
                let (name, portrait) = self.new_face(kt, k, sex, &mut rng);
                let region = {
                    let capital = self.kingdoms[k]
                        .capital
                        .and_then(|c| self.province(c))
                        .map_or("", |p| p.key.as_str());
                    kt.region(kt.region_of(self.period, capital)).title.clone()
                };
                let kn = Knight {
                    name,
                    title: region,
                    portrait,
                    ..Knight::new(Profession::Marshal, 0)
                };
                let m = self.crown_stranger(k, &kn, &mut rng);
                self.kingdoms[k].court.reserve.push(Knight {
                    member: Some(m.id),
                    ..kn
                });
                (Accession::Random, m, 0)
            }
        };
        // возраст нового короля при коронации: стадия Random(1, 4), срок жизни прежний
        let life = king.die_ms - king.born_ms;
        let (born, die) = born_at_stage(
            now as i64,
            life,
            rng.range(ACCESSION_STAGES.0, ACCESSION_STAGES.1),
        );
        king.born_ms = born;
        king.die_ms = die;
        king.grown = true;
        // рыцарь нового короля
        let spy_owner = match self.member_post(k, king.id) {
            Some(Post::Court(id)) => {
                let kn = self.kingdoms[k].court.get_mut(id).unwrap();
                crown_knight(kn);
                kn.spy_of.map(|(o, _)| o)
            }
            Some(Post::Reserve(i)) => {
                crown_knight(&mut self.kingdoms[k].court.reserve[i]);
                None
            }
            None => None,
        };
        // жена сына становится королевой
        let queen = king.spouse.take().map(|s| Member {
            id: 0,
            sex: Sex::Female,
            name: s.name,
            portrait: s.portrait,
            born_ms: king.born_ms,
            die_ms: king.die_ms,
            talents: [0; TALENTS],
            origin: s.kingdom,
            spouse: None,
            grown: true,
        });

        // братья: мятеж (только при сыне-наследнике), остальные члены семьи уходят
        let brothers: Vec<Member> = self
            .fam(k)
            .children
            .iter()
            .filter(|c| c.sex == Sex::Male && c.grown)
            .cloned()
            .collect();
        let son_heir = matches!(
            how,
            Accession::OnlySon | Accession::Eldest | Accession::Heir
        );
        let rebels: Vec<Member> =
            if son_heir && (rng.range(0, 100) as i64) < brothers_rebel_pct(brothers.len()) {
                brothers.iter().take(2).cloned().collect()
            } else {
                Vec::new()
            };
        let old_children = std::mem::take(&mut self.fam_mut(k).children);
        for c in &old_children {
            let rebel = rebels.iter().any(|r| r.id == c.id);
            match self.member_post(k, c.id) {
                // брат на службе остаётся рыцарем двора — уже не член семьи, с жалованьем
                Some(Post::Court(id)) if !rebel => {
                    let kn = self.kingdoms[k].court.get_mut(id).unwrap();
                    kn.royal = false;
                    kn.royal_role = None;
                    kn.member = None;
                    kn.title = "count".into();
                }
                Some(Post::Court(id)) => {
                    self.knight_leaves(k, id);
                }
                Some(Post::Reserve(i)) => {
                    self.kingdoms[k].court.reserve.remove(i);
                }
                None => {}
            }
        }
        if !rebels.is_empty() {
            if let Some(cap) = self.kingdoms[k].capital {
                let squads = rebel_squads(&t.rebels, 100).unwrap_or(4);
                for _ in &rebels {
                    // Q18: знаменитые бунтари — запись учёта + армия на карте (+ `RebelsRose`)
                    self.rebels_spawn(t, cap as u16, k, squads, false, true);
                }
            }
            self.family_event(FamilyEvent::BrothersRebel {
                kingdom: k,
                names: rebels.iter().map(|r| r.name.clone()).collect(),
            });
        }

        // новая семья
        let title = ft.kingdom_titles(self.period, &self.kingdoms[k].key).king;
        let name = king.name.clone();
        {
            let f = self.fam_mut(k);
            let qid = queen.as_ref().map(|_| f.alloc_id());
            f.queen = queen.map(|mut q| {
                q.id = qid.unwrap();
                q
            });
            f.king = Some(king);
            f.heir = None;
            f.crowned_ms = now;
            f.fertility = Fertility::Unknown;
            f.births.clear();
            f.reigns += 1;
        }
        self.kingdoms[k].king_economy = self
            .fam(k)
            .king
            .as_ref()
            .map_or(0, |m| m.talent(Talent::Economy));
        self.family_event(FamilyEvent::Crowned {
            kingdom: k,
            king: name,
            title,
            how,
        });
        if let Some(o) = spy_owner {
            self.family_event(FamilyEvent::SpyCrowned {
                kingdom: k,
                spy_owner: o,
            });
        }

        // смута: без сына-наследника и больше одной провинции
        if !son_heir
            && self.kingdoms[k].provinces.len() > 1
            && (rng.range(0, 100) as i64) <= spinoff_threshold(how, candidates)
        {
            self.spinoff(t, k);
        }
        // претензии родственных домов
        self.claims_on_death(t, ft, k, &kin, &old.name, &mut rng);
        self.refresh(t);
    }

    fn kp_penalty(&mut self, t: &SimTables, k: usize, why: KpLoss) {
        let kd = &mut self.kingdoms[k];
        kd.power = (kd.power - why.amount(t)).clamp(KP_MIN, KP_MAX);
    }

    /// Член семьи для рыцаря двора, взявшего трон: новый срок жизни и таланты.
    fn crown_stranger(&mut self, k: usize, kn: &Knight, rng: &mut SimRng) -> Member {
        let now = self.clock.game_ms as i64;
        let life = roll_lifespan(rng);
        let talents = roll_talents(rng);
        let id = self.fam_mut(k).alloc_id();
        Member {
            id,
            sex: Sex::Male,
            name: kn.name.clone(),
            portrait: kn.portrait,
            born_ms: now,
            die_ms: now + life,
            talents,
            origin: None,
            spouse: None,
            grown: true,
        }
    }

    /// Рыцарь уходит из двора совсем (мятежный брат): поручения и следы за границей снимаются.
    fn knight_leaves(&mut self, k: usize, id: KnightId) {
        self.kingdoms[k].routes.retain(|r| r.merchant != id);
        for p in &mut self.provinces {
            if p.owner == Some(k) && p.governor == Some(id) {
                p.governor = None;
            }
        }
        self.kingdoms[k].court.remove(id);
    }

    /// Смута (`FUN_005b5f30`): отпадают провинции кроме столицы — чужой веры или культуры и недавно
    /// завоёванные (`SPINOFF_FOREIGN`). Провинция-столица павшей державы возрождает её, прочие — ничьи.
    fn spinoff(&mut self, t: &SimTables, k: usize) {
        let kd = &self.kingdoms[k];
        let faith = kd.religion.faith();
        let culture = kd.culture;
        let lost: Vec<ProvinceId> = kd
            .provinces
            .iter()
            .copied()
            .filter(|&id| Some(id) != kd.capital)
            .filter(|&id| {
                self.province(id).is_some_and(|p| {
                    SPINOFF_FOREIGN
                        && (p.faith != faith
                            || p.culture != culture
                            || p.mood.loyalists_ms > 0
                            || p.mood.nostalgia.value > 0)
                })
            })
            .collect();
        if lost.is_empty() {
            return;
        }
        for &id in &lost {
            let native = (0..self.kingdoms.len()).find(|&i| {
                i != k
                    && self.kingdoms[i].capital == Some(id)
                    && self.kingdoms[i].provinces.is_empty()
            });
            match native {
                Some(n) => {
                    let _ = self.conquer(t, id, n);
                }
                None => {
                    self.kingdoms[k].provinces.retain(|&x| x != id);
                    if let Some(p) = self.provinces.iter_mut().find(|p| p.id == id) {
                        p.owner = None;
                        p.governor = None;
                    }
                }
            }
        }
        self.family_event(FamilyEvent::Spinoff {
            kingdom: k,
            provinces: lost,
        });
    }

    // -----------------------------------------------------------------------------------------
    // претензии
    // -----------------------------------------------------------------------------------------

    /// Отношение для таблицы претензий: война, мир, пакт, союз (Q11 `diplomatic_stance`).
    pub fn claim_stance(&self, a: usize, b: usize) -> Stance {
        self.diplomatic_stance(a, b)
    }

    /// Провинции, которые требует претендент: Random(10, 39) / 10 ближайших к его столице, кроме
    /// столицы делящейся державы.
    pub fn claim_provinces(
        &self,
        ft: &FamilyTables,
        claimant: usize,
        split: usize,
        roll_10_39: u64,
    ) -> Vec<ProvinceId> {
        let kd = &self.kingdoms[split];
        let mut avail: Vec<ProvinceId> = kd
            .provinces
            .iter()
            .copied()
            .filter(|&p| Some(p) != kd.capital)
            .collect();
        let n = claim_count(
            roll_10_39,
            avail.len(),
            kd.provinces.len(),
            self.player == Some(split),
        );
        let home = self.kingdoms[claimant]
            .capital
            .or_else(|| self.kingdoms[claimant].provinces.first().copied());
        if let Some(h) = home {
            avail.sort_by_key(|&p| (ft.distance2(h, p), p));
        }
        avail.truncate(n);
        avail
    }

    /// Претензия при смерти короля `split` (`FUN_005b7870`): один родственный дом с живым королём.
    fn claims_on_death(
        &mut self,
        t: &SimTables,
        ft: &FamilyTables,
        split: usize,
        kin: &[usize],
        dead_king: &str,
        rng: &mut SimRng,
    ) {
        let cands: Vec<usize> = kin
            .iter()
            .copied()
            .filter(|&c| {
                c != split && !self.kingdoms[c].provinces.is_empty() && self.fam(c).king.is_some()
            })
            .collect();
        if cands.is_empty() {
            return;
        }
        let claimant = cands[rng.below(cands.len() as u64) as usize];
        let provinces = self.claim_provinces(ft, claimant, split, rng.range(10, 39));
        if provinces.is_empty() {
            return;
        }
        let stance = self.claim_stance(claimant, split);
        self.start_claim(t, ft, claimant, split, provinces, stance, dead_king, rng);
    }

    /// Претензия с известными землями и отношением (тесты таблицы `claim.in2`, события Q20).
    #[allow(clippy::too_many_arguments)]
    pub fn start_claim(
        &mut self,
        t: &SimTables,
        ft: &FamilyTables,
        claimant: usize,
        split: usize,
        provinces: Vec<ProvinceId>,
        stance: Stance,
        dead_king: &str,
        rng: &mut SimRng,
    ) {
        let pending = |by_player| PendingClaim {
            claimant,
            split,
            provinces: provinces.clone(),
            stance,
            by_player,
            dead_king: dead_king.to_owned(),
        };
        if self.player == Some(claimant) {
            self.fam_mut(claimant).claims.push(pending(true));
            self.claim_event(claimant, split, &provinces, stance, true, None);
            return;
        }
        let row = ft.claim_row(true, stance);
        if !ai_presses_claim(&row, rng.below(100)) {
            self.apply_claim_pair(t, claimant, split, row.ai_no);
            self.claim_event(
                claimant,
                split,
                &provinces,
                stance,
                false,
                Some(ClaimOutcome::Dropped),
            );
            return;
        }
        if self.player == Some(split) {
            self.fam_mut(split).claims.push(pending(false));
            self.claim_event(claimant, split, &provinces, stance, false, None);
            return;
        }
        self.ai_answers_claim(t, ft, claimant, split, &provinces, stance, false, rng);
    }

    /// Делящаяся держава ИИ отвечает (`player_claims`: уступить, если Random(0, 99) ≤ chance).
    #[allow(clippy::too_many_arguments)]
    fn ai_answers_claim(
        &mut self,
        t: &SimTables,
        ft: &FamilyTables,
        claimant: usize,
        split: usize,
        provinces: &[ProvinceId],
        stance: Stance,
        by_player: bool,
        rng: &mut SimRng,
    ) -> ClaimOutcome {
        let row = ft.claim_row(false, stance);
        let outcome = if ai_yields_claim(&row, rng.below(100)) {
            self.apply_claim_pair(t, claimant, split, row.ai_yes);
            self.transfer_claim(t, claimant, split, provinces);
            ClaimOutcome::Yielded
        } else {
            self.apply_claim_pair(t, claimant, split, row.ai_no);
            ClaimOutcome::Refused
        };
        self.claim_event(claimant, split, provinces, stance, by_player, Some(outcome));
        outcome
    }

    /// Ответ игрока на претензию `idx` (`user_yes`/`user_no` претендента, `ai_yes`/`ai_no` делящегося).
    pub fn answer_claim(
        &mut self,
        t: &SimTables,
        ft: &FamilyTables,
        idx: usize,
        yes: bool,
    ) -> Result<ClaimOutcome, ActionError> {
        let p = self.player.ok_or(ActionError::NothingToDo)?;
        if idx >= self.fam(p).claims.len() {
            return Err(ActionError::NothingToDo);
        }
        let c = self.fam_mut(p).claims.remove(idx);
        let out = if c.by_player {
            let row = ft.claim_row(false, c.stance);
            if yes {
                self.apply_claim_pair(t, c.claimant, c.split, row.player_yes);
                let mut rng = self.family_rng(c.split, 4);
                self.ai_answers_claim(
                    t,
                    ft,
                    c.claimant,
                    c.split,
                    &c.provinces,
                    c.stance,
                    true,
                    &mut rng,
                )
            } else {
                self.apply_claim_pair(t, c.claimant, c.split, row.player_no);
                self.claim_event(
                    c.claimant,
                    c.split,
                    &c.provinces,
                    c.stance,
                    true,
                    Some(ClaimOutcome::Dropped),
                );
                ClaimOutcome::Dropped
            }
        } else {
            let row = ft.claim_row(true, c.stance);
            let out = if yes {
                self.apply_claim_pair(t, c.claimant, c.split, row.player_yes);
                self.transfer_claim(t, c.claimant, c.split, &c.provinces);
                ClaimOutcome::Yielded
            } else {
                self.apply_claim_pair(t, c.claimant, c.split, row.player_no);
                ClaimOutcome::Refused
            };
            self.claim_event(
                c.claimant,
                c.split,
                &c.provinces,
                c.stance,
                false,
                Some(out),
            );
            out
        };
        self.refresh(t);
        Ok(out)
    }

    fn claim_event(
        &mut self,
        claimant: usize,
        split: usize,
        provinces: &[ProvinceId],
        stance: Stance,
        by_player: bool,
        outcome: Option<ClaimOutcome>,
    ) {
        self.family_event(FamilyEvent::Claim {
            claimant,
            split,
            provinces: provinces.to_vec(),
            stance,
            by_player,
            outcome,
        });
    }

    /// Пара `claim.in2`: война или мир, затем прибавка к отношениям (`FUN_005b4050`).
    fn apply_claim_pair(&mut self, t: &SimTables, a: usize, b: usize, p: ClaimPair) {
        match p.action {
            Some(ClaimAction::War) if !self.at_war(a, b) => self.declare_war(t, a, b),
            Some(ClaimAction::Peace) if self.at_war(a, b) => self.make_peace(t, a, b),
            _ => {}
        }
        if p.relation != 0 {
            self.family_event(FamilyEvent::Relation {
                a,
                b,
                delta: p.relation,
            });
        }
    }

    /// Земли по претензии переходят претенденту (`k1_inheritlandfrom_k2`) — те, что ещё у делящейся.
    fn transfer_claim(
        &mut self,
        t: &SimTables,
        claimant: usize,
        split: usize,
        provinces: &[ProvinceId],
    ) {
        for &id in provinces {
            if self.province(id).is_some_and(|p| p.owner == Some(split)) {
                let _ = self.conquer(t, id, claimant);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // браки
    // -----------------------------------------------------------------------------------------

    /// Пол жениха/невесты, если член семьи может вступить в брак: король без королевы, взрослый
    /// холостой принц или незамужняя принцесса.
    fn marriageable(&self, k: usize, m: MemberId) -> Option<Sex> {
        if self.celibate(k) {
            return None;
        }
        let f = self.fam(k);
        if f.is_king(m) {
            return f.queen.is_none().then_some(Sex::Male);
        }
        let c = f.child(m)?;
        (c.grown && c.spouse.is_none()).then_some(c.sex)
    }

    /// Есть ли у державы кого женить и кого выдать замуж: (жених, невеста).
    pub fn marriage_prospects(&self, k: usize) -> (bool, bool) {
        let f = &self.kingdoms[k].court.family;
        let has = |sex: Sex| {
            f.king
                .iter()
                .chain(&f.children)
                .any(|c| self.marriageable(k, c.id) == Some(sex))
        };
        (has(Sex::Male), has(Sex::Female))
    }

    /// Держава без браков (`PAPACY_CELIBATE`): Папская область.
    pub fn celibate(&self, k: usize) -> bool {
        PAPACY_CELIBATE && self.kingdoms[k].key.eq_ignore_ascii_case("papacy")
    }

    /// Пары для брака члена семьи `m` державы `k`: (держава, член семьи) другого пола в других живых
    /// державах. Король женится только на принцессе (королей-женщин нет).
    pub fn marriage_candidates(&self, k: usize, m: MemberId) -> Vec<(usize, MemberId)> {
        let Some(sex) = self.marriageable(k, m) else {
            return Vec::new();
        };
        let mut v = Vec::new();
        for (o, kd) in self.kingdoms.iter().enumerate() {
            if o == k || kd.provinces.is_empty() {
                continue;
            }
            let f = &kd.court.family;
            for c in f.king.iter().chain(f.children.iter()) {
                if self.marriageable(o, c.id).is_some_and(|s| s != sex) {
                    v.push((o, c.id));
                }
            }
        }
        v
    }

    /// Согласна ли держава ИИ `to` на брак с `from` (`MARRIAGE_ACCEPT`, интерим до Q11).
    pub fn marriage_accepted(&self, from: usize, to: usize) -> bool {
        if self.at_war(from, to) {
            return false;
        }
        let dip = self.king_talent(from, Talent::Diplomacy);
        marriage_score(
            self.kingdoms[from].provinces.len(),
            self.kingdoms[to].provinces.len(),
            dip,
            self.kingdoms[from].power,
        ) >= MARRIAGE_ACCEPT_MIN
    }

    /// Предложить брак `(a, ma)` × `(b, mb)`: ИИ решает по [`SimWorld::marriage_accepted`] (держава игрока
    /// соглашается всегда — предложение от неё). `Ok(false)` — отказ.
    pub fn propose_marriage(
        &mut self,
        t: &SimTables,
        a: usize,
        ma: MemberId,
        b: usize,
        mb: MemberId,
    ) -> Result<bool, ActionError> {
        self.check_marriage(a, ma, b, mb)?;
        if self.player != Some(b) && !self.marriage_accepted(a, b) {
            return Ok(false);
        }
        self.marry(t, a, ma, b, mb)?;
        Ok(true)
    }

    pub(super) fn check_marriage(
        &self,
        a: usize,
        ma: MemberId,
        b: usize,
        mb: MemberId,
    ) -> Result<(Sex, Sex), ActionError> {
        if a == b || a >= self.kingdoms.len() || b >= self.kingdoms.len() {
            return Err(ActionError::NothingToDo);
        }
        let sa = self.marriageable(a, ma).ok_or(ActionError::NothingToDo)?;
        let sb = self.marriageable(b, mb).ok_or(ActionError::NothingToDo)?;
        if sa == sb {
            return Err(ActionError::NothingToDo);
        }
        Ok((sa, sb))
    }

    /// Брак между домами: родство (`kin`), отношения +`RelMarriage` (событие для Q11), голос +`VoteMarriageVal`
    /// (Q19, [`SimWorld::vote_marriage_bonus`]), счастье: женитьба короля `dynkm` +10, брак детей `dynpm` +10.
    pub fn marry(
        &mut self,
        t: &SimTables,
        a: usize,
        ma: MemberId,
        b: usize,
        mb: MemberId,
    ) -> Result<(), ActionError> {
        let (sa, _) = self.check_marriage(a, ma, b, mb)?;
        let ((gk, gm), (bk, bm)) = if sa == Sex::Male {
            ((a, ma), (b, mb))
        } else {
            ((b, mb), (a, ma))
        };
        let groom = self.fam(gk).member(gm).unwrap().clone();
        let bride = self.fam(bk).member(bm).unwrap().clone();
        let king = self.fam(gk).is_king(gm);
        if king {
            let f = self.fam_mut(gk);
            let id = f.alloc_id();
            f.queen = Some(Member {
                id,
                origin: Some(bk),
                spouse: None,
                ..bride.clone()
            });
        } else {
            self.fam_mut(gk).child_mut(gm).unwrap().spouse = Some(Spouse {
                kingdom: Some(bk),
                name: bride.name.clone(),
                portrait: bride.portrait,
            });
        }
        self.fam_mut(bk).child_mut(bm).unwrap().spouse = Some(Spouse {
            kingdom: Some(gk),
            name: groom.name.clone(),
            portrait: groom.portrait,
        });
        let groom_event = if king {
            DynastyEvent::KingMarried
        } else {
            DynastyEvent::ChildMarried
        };
        self.kingdoms[gk]
            .mood
            .dynasty_event(&t.happiness, groom_event);
        self.kingdoms[bk]
            .mood
            .dynasty_event(&t.happiness, DynastyEvent::ChildMarried);
        self.family_event(FamilyEvent::Married {
            a: gk,
            b: Some(bk),
            groom: groom.name,
            bride: bride.name,
            king,
        });
        self.family_event(FamilyEvent::Relation {
            a,
            b,
            delta: econst(t, "RelMarriage"),
        });
        self.refresh(t);
        Ok(())
    }

    /// Брак с знатным родом своей державы (внутренний; `automarry` холостого короля): без родства и
    /// отношений, счастье — как у брака.
    pub fn marry_noble(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        m: MemberId,
    ) -> Result<(), ActionError> {
        if self.marriageable(k, m) != Some(Sex::Male) {
            return Err(ActionError::NothingToDo);
        }
        let mut rng = self.family_rng(k, 5);
        let (name, portrait) = self.new_face(kt, k, Sex::Female, &mut rng);
        let king = self.fam(k).is_king(m);
        let groom = self.fam(k).member(m).unwrap().clone();
        if king {
            let f = self.fam_mut(k);
            let id = f.alloc_id();
            f.queen = Some(Member {
                id,
                sex: Sex::Female,
                name: name.clone(),
                portrait,
                born_ms: groom.born_ms,
                die_ms: groom.die_ms,
                talents: [0; TALENTS],
                origin: None,
                spouse: None,
                grown: true,
            });
        } else {
            self.fam_mut(k).child_mut(m).unwrap().spouse = Some(Spouse {
                kingdom: None,
                name: name.clone(),
                portrait,
            });
        }
        let e = if king {
            DynastyEvent::KingMarried
        } else {
            DynastyEvent::ChildMarried
        };
        self.kingdoms[k].mood.dynasty_event(&t.happiness, e);
        self.family_event(FamilyEvent::Married {
            a: k,
            b: None,
            groom: groom.name,
            bride: name,
            king,
        });
        self.refresh(t);
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // наследник и служба
    // -----------------------------------------------------------------------------------------

    /// Назначить наследником сына `m` (корона у портрета; повторный щелчок по нему же — снять).
    pub fn set_heir(&mut self, k: usize, m: MemberId) -> Result<(), ActionError> {
        let f = self.fam_mut(k);
        if !f.child(m).is_some_and(|c| c.sex == Sex::Male) {
            return Err(ActionError::NothingToDo);
        }
        f.heir = if f.heir == Some(m) { None } else { Some(m) };
        Ok(())
    }

    /// Где рыцарь члена семьи: в слоте двора или в резерве.
    pub fn member_post(&self, k: usize, m: MemberId) -> Option<Post> {
        let court = &self.kingdoms[k].court;
        if let Some((&id, _)) = court.knights.iter().find(|(_, kn)| kn.member == Some(m)) {
            return Some(Post::Court(id));
        }
        court
            .reserve
            .iter()
            .position(|kn| kn.member == Some(m))
            .map(Post::Reserve)
    }

    /// Рыцарь члена семьи (где бы ни был).
    pub fn member_knight(&self, k: usize, m: MemberId) -> Option<&Knight> {
        match self.member_post(k, m)? {
            Post::Court(id) => self.kingdoms[k].court.get(id),
            Post::Reserve(i) => self.kingdoms[k].court.reserve.get(i),
        }
    }

    /// Назначить короля или принца на службу при дворе: бесплатно, звёзды профессии — по таланту
    /// (`TALENT_STARS`; выученное не теряется), маршалу — уровень по Стратегии.
    pub fn assign_family(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        m: MemberId,
        profession: Profession,
    ) -> Result<KnightId, ActionError> {
        let Some(Post::Reserve(i)) = self.member_post(k, m) else {
            return Err(if self.member_post(k, m).is_some() {
                ActionError::Busy
            } else {
                ActionError::NoKnight
            });
        };
        let talents = self.fam(k).member(m).ok_or(ActionError::NoKnight)?.talents;
        let kn = &mut self.kingdoms[k].court.reserve[i];
        kn.stars = kn.stars.max(service_stars(&talents, profession));
        if profession == Profession::Marshal {
            kn.xp = kn
                .xp
                .max(kt.xp_for_level(marshal_level_for_talent(&talents)));
        }
        self.assign_royal(t, k, i, profession)
    }

    /// Отозвать члена семьи со службы (место двора освобождается).
    pub fn recall_family(
        &mut self,
        t: &SimTables,
        k: usize,
        m: MemberId,
    ) -> Result<(), ActionError> {
        match self.member_post(k, m) {
            Some(Post::Court(id)) => self.recall_royal(t, k, id),
            Some(Post::Reserve(_)) => Err(ActionError::NothingToDo),
            None => Err(ActionError::NoKnight),
        }
    }

    // -----------------------------------------------------------------------------------------
    // крючки талантов и родства (Q11, Q12, Q13, Q15, Q19)
    // -----------------------------------------------------------------------------------------

    /// Таланты короля → держава: «Экономика» — бонус городов, скидки ввоза и цены Силы (`king_economy`).
    /// Зовётся при старте и коронации; после правки талантов вручную (тесты, события) — тоже.
    pub fn apply_king_talents(&mut self, t: &SimTables, k: usize) {
        self.kingdoms[k].king_economy = self.king_talent(k, Talent::Economy);
        self.refresh(t);
    }

    /// Талант короля державы (нет короля — 0).
    pub fn king_talent(&self, k: usize, t: Talent) -> u8 {
        self.fam(k).king.as_ref().map_or(0, |m| m.talent(t))
    }

    /// Дома `a` и `b` в родстве (брак: королева или супруг ребёнка родом из другой державы).
    pub fn kin(&self, a: usize, b: usize) -> bool {
        a != b && (self.fam(a).ties().any(|x| x == b) || self.fam(b).ties().any(|x| x == a))
    }

    /// Все родственные дома державы.
    pub fn kin_of(&self, a: usize) -> Vec<usize> {
        (0..self.kingdoms.len())
            .filter(|&b| self.kin(a, b))
            .collect()
    }

    /// Наша принцесса замужем в державе `b` (или наша дочь — там королева).
    pub fn princess_abroad(&self, a: usize, b: usize) -> bool {
        a != b
            && (self.fam(a).daughter_married_into(b)
                || self
                    .fam(b)
                    .queen
                    .as_ref()
                    .is_some_and(|q| q.origin == Some(a)))
    }

    /// Прибавка к успеху шпионов (%, Q13): Разведка короля × 5, плюс `PRINCESS_SPY_PCT` в державе, куда
    /// выдана наша принцесса.
    pub fn espionage_bonus_pct(&self, k: usize, target: Option<usize>) -> i64 {
        ESPIONAGE_PCT_PER_STAR * self.king_talent(k, Talent::Espionage) as i64
            + target.map_or(0, |b| {
                if self.princess_abroad(k, b) {
                    PRINCESS_SPY_PCT
                } else {
                    0
                }
            })
    }

    /// Голос за кандидата на выборах (Q19): `VoteMarriageVal` (+5), если дома в родстве.
    pub fn vote_marriage_bonus(&self, t: &SimTables, voter: usize, candidate: usize) -> i64 {
        if self.kin(voter, candidate) {
            econst(t, "VoteMarriageVal")
        } else {
            0
        }
    }

    /// Боевой дух армий от Стратегии короля (Q15).
    pub fn army_morale_bonus(&self, k: usize) -> i64 {
        WARFARE_MORALE_PER_STAR * self.king_talent(k, Talent::Warfare) as i64
    }

    /// Поправки Религии короля (Q5 вера, Q12 миссионеры).
    pub fn king_religion_bonus(&self, t: &SimTables, k: usize) -> ReligionBonus {
        religion_bonus(t, self.king_talent(k, Talent::Religion))
    }

    /// Стадия возраста члена семьи сейчас.
    pub fn member_stage(&self, k: usize, m: MemberId) -> Option<u8> {
        Some(self.fam(k).member(m)?.stage(self.clock.game_ms))
    }
}

/// Рыцарь вошедшего в возраст принца (в резерве двора, без жалованья).
fn prince_knight(m: &Member, n: u8) -> Knight {
    Knight {
        royal: true,
        royal_role: Some(RoyalRole::Prince(n.min(2))),
        name: m.name.clone(),
        title: "prince".into(),
        portrait: m.portrait,
        member: Some(m.id),
        royal_blood: true,
        ..Knight::new(Profession::Marshal, 0)
    }
}

/// Рыцарь становится королём: без жалованья, королевская кровь, титул короля.
fn crown_knight(kn: &mut Knight) {
    kn.royal = true;
    kn.royal_role = Some(RoyalRole::King);
    kn.royal_blood = true;
    kn.title = "king".into();
}

/// Женский портрет (наборы `Euro lady` / `Arab lady` атласа двора).
pub fn lady_portrait(kt: &KnightTables, arab: bool, roll: u64) -> u16 {
    let (first, n) = if arab {
        kt.portraits.arab_lady
    } else {
        kt.portraits.euro_lady
    };
    first + (roll % n.max(1) as u64) as u16
}
