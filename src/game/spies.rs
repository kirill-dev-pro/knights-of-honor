//! Шпионы (Q13) в окне двора: приказы-миссии внедрённого шпиона с шансами успеха и поимки, режим
//! «Шпионы» (наши шпионы за границей, чужие в нашей тюрьме, журнал), время шпионской службы.
//!
//! Подмодуль `court` (`#[path]` в `court.rs`): рисует теми же средствами, что окно двора. Сим —
//! [`crate::sim::spies_world`], [`crate::sim::spies_ai`]. Строки — свои, короткие.
//!
//! Отладка (smoke Q13): **Shift+H** — держава выбранной на карте провинции нанимает купца (найма у ИИ
//! пока нет — Q18); если наш шпион ждёт там найма и не занял место по шансу Q9, он занимает его
//! принудительно. **Shift+T** — шпион державы выбранной провинции схвачен при нашем дворе (пленник для
//! пытки и выкупа). **Shift+J** — только в консоль: чья провинция выбрана.

use bevy::prelude::*;

use super::{
    Act, CourtArt, CourtUi, INK, INK_RED, INK_SOFT, KnightTablesRes, Paint, RX, court_time,
    kingdom_ru, text_button,
};
use crate::game::load::{GameData, Session};
use crate::game::sim::{SimTablesRes, SimWorldRes};
use crate::game::text::Align;
use crate::sim::court::{Knight, KnightId, Task};
use crate::sim::knights::KnightTables;
use crate::sim::knights_spies::SpyRole;
use crate::sim::spies::{LogKind, MissionId, Outcome};
use crate::sim::tables::{Faith, Profession};
use crate::sim::{ActionError, SimTables, SimWorld};

pub struct SpiesPlugin;

impl Plugin for SpiesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (spies_time.after(court_time), spies_debug));
    }
}

/// ИИ-проверки миссий, таймеры и решения о пленниках — после времени двора.
fn spies_time(
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(tables), Some(kt), Some(mut world)) = (tables, kt, world) else {
        return;
    };
    let w = world.bypass_change_detection();
    let n = (w.events.len(), w.spies.log.len(), w.clock.game_ms / 1000);
    w.spies_update(&tables, &kt);
    if (w.events.len(), w.spies.log.len()) != (n.0, n.1) {
        if let Some(last) = w.spies.log.last() {
            info!("шпионы: {:?} ({} → {})", last.kind, last.owner, last.target);
        }
        world.set_changed();
    }
}

/// Отладка для smoke: Shift+H — найм у державы выбранной провинции, Shift+T — поймать её шпиона у нас.
fn spies_debug(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    session: Option<Res<Session>>,
) {
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if !shift {
        return;
    }
    let (h, t_key) = (
        keys.just_pressed(KeyCode::KeyH),
        keys.just_pressed(KeyCode::KeyT),
    );
    let probe = keys.just_pressed(KeyCode::KeyJ);
    if !(h || t_key || probe) {
        return;
    }
    let (Some(tables), Some(kt), Some(mut world), Some(session)) = (tables, kt, world, session)
    else {
        return;
    };
    let Some(p) = world.player else { return };
    if probe {
        let sel = session.selected;
        let owner = sel
            .and_then(|pid| world.province(pid))
            .and_then(|pr| pr.owner);
        let whose = match owner {
            Some(o) if o == p => "своя",
            Some(_) => "чужая",
            None => "ничья",
        };
        info!("шпионы: выбрана провинция {sel:?}, владелец {owner:?} ({whose})");
        return;
    }
    let Some(e) = session
        .selected
        .and_then(|pid| world.province(pid))
        .and_then(|pr| pr.owner)
        .filter(|&o| o != p)
    else {
        info!("шпионы: отладка — выберите провинцию чужой державы");
        return;
    };
    let t = &tables.0;
    let w = &mut **world;
    w.kingdoms[e].treasury.gold += 2000;
    if h {
        let waiting: Vec<KnightId> = w.kingdoms[e]
            .court
            .infiltrators
            .iter()
            .filter(|i| i.kingdom == p)
            .map(|i| i.knight)
            .collect();
        // купец: у личины-торговца больше всего миссий (кража казны, скандал, аннексия, город)
        let prof = Profession::Merchant;
        match w.hire_knight(t, &kt, e, prof, 0, None) {
            Ok(id) => {
                if let Some(&spy) = waiting.first()
                    && w.spy_cover(p, spy).is_none()
                    && w.kingdoms[e]
                        .court
                        .get(id)
                        .is_some_and(|kn| kn.spy_of.is_none())
                {
                    w.kingdoms[e]
                        .court
                        .infiltrators
                        .retain(|i| !(i.kingdom == p && i.knight == spy));
                    w.kingdoms[e].court.get_mut(id).unwrap().spy_of = Some((p, spy));
                    w.kingdoms[p].court.get_mut(spy).unwrap().task = Task::Infiltrated {
                        target: e,
                        puppet: id,
                    };
                    info!("шпионы: отладка — шпион внедрён принудительно");
                }
                let placed = waiting.iter().any(|&s| w.spy_cover(p, s).is_some());
                info!(
                    "шпионы: отладка — держава {e} наняла рыцаря {id}; наш шпион внедрён: {placed}"
                );
            }
            Err(err) => info!("шпионы: отладка — найм не удался: {err:?}"),
        }
    }
    if t_key {
        match w.hire_knight(t, &kt, e, Profession::Spy, 0, None) {
            Ok(spy) => {
                let face = w.kingdoms[e].court.get(spy).cloned().unwrap_or_default();
                let now = w.clock.game_ms;
                w.jail_spy(t, p, e, spy, face, now);
                info!("шпионы: отладка — шпион державы {e} схвачен при нашем дворе");
            }
            Err(err) => info!("шпионы: отладка — найм шпиона не удался: {err:?}"),
        }
    }
    w.refresh(t);
}

// ---------------------------------------------------------------------------------------------
// карточка внедрённого шпиона
// ---------------------------------------------------------------------------------------------

/// Приказы на карточке рыцаря: у внедрённого шпиона — раздел `spy_<роль>` и «Отозвать».
pub(super) fn card_orders(
    w: &SimWorld,
    kt: &KnightTables,
    k: usize,
    id: KnightId,
    kn: &Knight,
) -> Vec<String> {
    if matches!(kn.task, Task::Infiltrated { .. }) {
        let mut v = w.spy_orders(kt, k, id).to_vec();
        v.push("defiltrate_spy".into());
        v
    } else {
        kt.orders(kn).to_vec()
    }
}

/// Название державы в падеже `case` (`declension.json`; нет формы — как в списке держав).
pub(super) fn kingdom_case(
    data: &GameData,
    session: &Session,
    w: &SimWorld,
    k: usize,
    case: &str,
) -> String {
    w.kingdoms
        .get(k)
        .and_then(|kd| data.declension.form(&kd.key, case))
        .map_or_else(|| kingdom_ru(data, session, k), str::to_owned)
}

/// «Король» в падеже (для `INFKINGTITLE`; титулы держав — в окне семьи, здесь короткая своя форма).
fn king_title_case(case: &str) -> &'static str {
    match case {
        "acc" | "gen" => "короля",
        "dat" => "королю",
        "inst" => "королём",
        "prep" => "короле",
        _ => "король",
    }
}

fn faith_ru(f: Faith) -> &'static str {
    match f {
        Faith::Catholic => "католичество",
        Faith::Orthodox => "православие",
        Faith::Muslim => "ислам",
        Faith::Pagan => "язычество",
    }
}

/// Теги личины внедрённого шпиона в `cmddescr`/`ui_help`: `PUPPETTITLE` (должность личины), `PUPPETNAME`,
/// `PUPPETKINGDOM`/`INFKINGDOM` (двор цели), `INFKINGTITLE`, `INFTOWN`/`INFREALM` (город и провинция, где
/// личина — наместник), `INFOTHERKINGDOM` (третья держава — выбранной провинции), `PLAYERRELIGION`, `COST`
/// (цен у миссий нет — пусто).
#[allow(clippy::too_many_arguments)]
pub(super) fn puppet_tag(
    w: &SimWorld,
    kt: &KnightTables,
    data: &GameData,
    session: &Session,
    k: usize,
    id: KnightId,
    name: &str,
    case: &str,
) -> Option<String> {
    let (target, puppet) = w.spy_cover(k, id)?;
    let face = w.kingdoms[target].court.get(puppet)?;
    let gov = || w.governed_by(target, puppet);
    Some(match name {
        "PUPPETTITLE" | "PUPPETWORKTITLE" => kt.work_title(face, case),
        "PUPPETNAME" => kt.full_name(face),
        "PUPPETKINGDOM" | "INFKINGDOM" => kingdom_case(data, session, w, target, case),
        "INFKINGTITLE" => king_title_case(case).into(),
        "INFOTHERKINGDOM" => kingdom_case(data, session, w, third_of(w, session)?, case),
        "PLAYERRELIGION" => faith_ru(w.kingdoms[k].religion.faith()).into(),
        "COST" => String::new(),
        // личина не наместник — приказ недоступен, подсказка объясняет почему; вместо города — прочерк
        "INFTOWN" => gov().map_or_else(|| "—".into(), |p| super::town_ru(kt, data, p)),
        "INFREALM" => gov().map_or_else(|| "—".into(), |p| super::province_ru(data, p)),
        _ => return None,
    })
}

fn third_of(w: &SimWorld, session: &Session) -> Option<usize> {
    session
        .selected
        .and_then(|pid| w.province(pid))
        .and_then(|p| p.owner)
}

fn why(e: &ActionError, m: MissionId) -> String {
    match e {
        ActionError::Cooldown { .. } => "Шпион ещё не готов к новому заданию.".into(),
        ActionError::NoProvince => "Выберите на карте провинцию нужной державы.".into(),
        ActionError::AlreadyHave => "Там уже эта вера.".into(),
        ActionError::WrongProfession => "Не та личина для этого задания.".into(),
        ActionError::NothingToDo => match m {
            MissionId::SignPeace => "Мир возможен только во время войны с этой державой.".into(),
            MissionId::HandTownKeys | MissionId::RaiseIndependance => {
                "Личина шпиона должна быть наместником провинции.".into()
            }
            MissionId::ArrangeAnexion => {
                "Цель должна быть меньше вас или быть вашим вассалом.".into()
            }
            MissionId::DeclareWar => "Этой державе марионетка войну объявить не может.".into(),
            MissionId::Excomunicate => "Отлучить можно только католическую державу.".into(),
            _ => "Сейчас это задание невозможно.".into(),
        },
        _ => "Сейчас это задание невозможно.".into(),
    }
}

/// Доступность приказа-миссии и строки подсказки (шансы). `None` — это не миссия.
#[allow(clippy::too_many_arguments)]
pub(super) fn order_state(
    w: &SimWorld,
    t: &SimTables,
    kt: &KnightTables,
    session: &Session,
    k: usize,
    id: KnightId,
    order: &str,
) -> Option<(bool, String)> {
    let m = MissionId::parse(order)?;
    let third = third_of(w, session);
    Some(match w.mission_odds(t, kt, k, id, m, third) {
        Ok((s, c)) => {
            let mut tip = if m == MissionId::Defect {
                format!("\nПоймают при бегстве: {c} %.")
            } else {
                format!("\nУспех: {s} %. При провале схватят: {c} %.")
            };
            if m.needs_third()
                && let Some(o) = third
            {
                tip += &format!("\nЦель — держава выбранной провинции (№ {o}).");
            }
            (true, tip)
        }
        Err(e) => {
            let ready = w.spy_ready_in_ms(k, id);
            let mut tip = format!("\n{}", why(&e, m));
            if ready > 0 {
                tip += &format!(" Готов через {} с.", ready.div_ceil(1000));
            }
            (false, tip)
        }
    })
}

/// Выполнить приказ-миссию. `None` — это не миссия.
pub(super) fn run_order(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
    session: &Session,
    k: usize,
    id: KnightId,
    order: &str,
) -> Option<Result<String, ActionError>> {
    let m = MissionId::parse(order)?;
    let third = third_of(w, session);
    Some(w.spy_mission(t, kt, k, id, m, third).map(|o| {
        info!("шпионы: миссия {} → {o:?}", m.key());
        match (m, o) {
            (MissionId::Defect, Outcome::Success) => "Шпион бежал и вернулся ко двору.".into(),
            (_, Outcome::Success) => format!("{}: задание выполнено!", m.label_ru()),
            (_, Outcome::Failed) => format!("{}: провал, но шпиона не раскрыли.", m.label_ru()),
            (_, Outcome::Caught) => format!("{}: провал — шпион схвачен.", m.label_ru()),
        }
    }))
}

// ---------------------------------------------------------------------------------------------
// режим «Шпионы»
// ---------------------------------------------------------------------------------------------

fn role_ru(r: SpyRole) -> &'static str {
    match r {
        SpyRole::Marshal => "маршал",
        SpyRole::Spy => "шпион",
        SpyRole::Cleric => "клирик",
        SpyRole::Trader => "торговец",
        SpyRole::Farmer => "управляющий",
        SpyRole::Builder => "зодчий",
        SpyRole::Rebel => "мятежный маршал",
        SpyRole::Pope => "папа",
        SpyRole::Crusader => "крестоносец",
        SpyRole::King => "король-марионетка",
    }
}

fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Кнопка режима «Шпионы» под «Нанять рыцаря».
pub(super) fn spies_button(p: &mut Paint) {
    text_button(
        p,
        "Шпионы и журнал",
        24,
        500,
        220,
        true,
        Act::SpiesMode,
        "Наши шпионы за границей, пойманные чужие шпионы и журнал заданий.",
    );
}

/// Правая часть окна в режиме «Шпионы».
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_spies(
    p: &mut Paint,
    _art: &CourtArt,
    kt: &KnightTables,
    w: &SimWorld,
    data: &GameData,
    session: &Session,
    k: usize,
    _ui: &CourtUi,
) {
    let name = |kn: &Knight| kt.full_name(kn);
    let kname = |o: usize| kingdom_case(data, session, w, o, "base");
    let kprep = |o: usize| kingdom_case(data, session, w, o, "prep");
    p.text(
        "Шпионская служба",
        "mon_cor_14",
        INK,
        RX,
        50,
        None,
        Align::Left,
    );
    let mut y = 72;
    let court = &w.kingdoms[k].court;
    let mut any = false;
    for (&id, kn) in &court.knights {
        let line = match kn.task {
            Task::Infiltrating { target, .. } => {
                format!("{} — ждёт найма при дворе: {}", name(kn), kname(target))
            }
            Task::Infiltrated { target, .. } => {
                let role = w.spy_role(k, id).map_or("?", role_ru);
                let ready = w.spy_ready_in_ms(k, id);
                let st = if ready > 0 {
                    format!(", готов через {} с", ready.div_ceil(1000))
                } else {
                    ", готов к заданию".into()
                };
                format!("{} — {}: {role}{st}", name(kn), kname(target))
            }
            Task::Imprisoned { by } if kn.profession == Profession::Spy => {
                format!("{} — в тюрьме: {}", name(kn), kname(by))
            }
            _ => continue,
        };
        any = true;
        p.text(line, "arial_10", INK, RX, y, Some(450.0), Align::Left);
        y += 14;
    }
    if !any {
        p.text(
            "Наших шпионов за границей нет. Шпиона засылают приказом «Заслать лазутчиком» с выбранной провинцией.",
            "arial_10",
            INK_SOFT,
            RX,
            y,
            Some(450.0),
            Align::Left,
        );
        y += 28;
    }
    let caught = court.prisoners.iter().filter(|pr| pr.spy).count();
    y += 6;
    p.text(
        format!(
            "Чужих шпионов в нашей тюрьме: {caught}. Пытка: смерть 9,9 % (10-я — наверняка), признание 29,7 % — только у личины."
        ),
        "arial_10",
        INK_SOFT,
        RX,
        y,
        Some(450.0),
        Align::Left,
    );
    y += 32;
    p.text("Журнал", "mon_cor_14", INK, RX, y, None, Align::Left);
    y += 20;
    let rows: Vec<_> = w
        .spies
        .log
        .iter()
        .rev()
        .filter(|l| {
            l.owner == k
                || (l.target == k
                    && matches!(
                        l.kind,
                        LogKind::Mission {
                            outcome: Outcome::Caught,
                            ..
                        } | LogKind::Tortured { .. }
                            | LogKind::Rearrested
                    ))
        })
        .take(18)
        .collect();
    if rows.is_empty() {
        p.text(
            "Записей пока нет.",
            "arial_10",
            INK_SOFT,
            RX,
            y,
            None,
            Align::Left,
        );
    }
    for l in rows {
        let who = if l.owner == k {
            format!("Наш {}", kt.name(&l.spy_name, "base"))
        } else {
            format!("Шпион ({})", kt.name(&l.puppet_name, "base"))
        };
        let what = match &l.kind {
            LogKind::Mission {
                mission,
                outcome,
                success_pct,
                caught_pct,
            } => {
                let o = match outcome {
                    Outcome::Success => "успех",
                    Outcome::Failed => "провал",
                    Outcome::Caught => "схвачен",
                };
                format!(
                    "{} в {}: «{}» — {o} ({success_pct} % / {caught_pct} %)",
                    who,
                    kprep(l.target),
                    mission.label_ru()
                )
            }
            LogKind::Rearrested => format!(
                "{who} схвачен в {} за прежние преступления",
                kprep(l.target)
            ),
            LogKind::PlacedByAi => format!("{who} внедрён в {}", kprep(l.target)),
            LogKind::HostGone => {
                format!(
                    "{who}: двор {} пал, шпион вернулся",
                    kingdom_case(data, session, w, l.target, "gen")
                )
            }
            LogKind::Tortured { died, confessed } => {
                let r = if *died {
                    "умер под пыткой"
                } else if *confessed {
                    "признался"
                } else {
                    "молчит"
                };
                format!("{who} пытан в {}: {r}", kprep(l.target))
            }
        };
        let color = if l.owner == k { INK } else { INK_RED };
        p.text(
            format!("[{}] {what}", mmss(l.at_ms)),
            "arial_10",
            color,
            RX,
            y,
            Some(450.0),
            Align::Left,
        );
        y += 13;
        if y > 488 {
            break;
        }
    }
}
