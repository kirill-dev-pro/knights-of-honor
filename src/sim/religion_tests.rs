//! Тесты веры Q12 на таблицах 1.05 (`docs/data/json-full/constants.json` → `econst`, `religion.json`).

use crate::data::politmap::ProvinceId;
use crate::data::world::Period;

use super::court::{Knight, Special};
use super::economy::SimConfig;
use super::family::Talent;
use super::religion::*;
use super::save::SaveGame;
use super::tables::{Faith, Profession, ReligionState};
use super::tests::{kingdom, t, wd};
use super::world::{SimEvent, SimWorld};

fn world(player: Option<&str>) -> SimWorld {
    let mut w = SimWorld::new(wd(), t(), Period::High, 3, SimConfig::default());
    w.player = player.map(|p| kingdom(&w, p));
    w.refresh(t());
    w.init_diplomacy(t());
    w.diplomacy.ai_paused = true;
    w.init_religion(t());
    w
}

fn rt() -> RelTables {
    RelTables::from_sim(t())
}

fn pid(w: &SimWorld, key: &str) -> ProvinceId {
    w.province_by_key(key)
        .unwrap_or_else(|| panic!("нет провинции {key}"))
        .id
}

fn rich(w: &mut SimWorld, k: usize) {
    let tr = &mut w.kingdoms[k].treasury;
    tr.gold = 100_000;
    tr.piety = tr.max_piety;
    tr.books = tr.max_books;
}

/// Клирик `stars`★ при дворе (не королевской крови).
fn cleric(w: &mut SimWorld, k: usize, stars: u8) -> super::court::KnightId {
    w.kingdoms[k]
        .court
        .add(Knight::new(Profession::Cleric, stars))
        .expect("место при дворе")
}

fn rel_events(w: &mut SimWorld) -> Vec<ReligionEvent> {
    w.take_events()
        .into_iter()
        .filter_map(|e| match e {
            SimEvent::Religion(r) => Some(r),
            _ => None,
        })
        .collect()
}

fn run_ms(w: &mut SimWorld, ms: u64) {
    let n = ms.div_ceil(w.clock.tick_ms);
    w.run_ticks(t(), n);
}

#[test]
fn econst_105_values() {
    let r = rt();
    assert_eq!((r.fail_base, r.fail_star, r.fail_king), (75, 10, 5));
    assert_eq!((r.kill_base, r.kill_star, r.kill_king), (80, 10, 10));
    assert_eq!((r.missionary_piety, r.missionary_gold_level, r.missionary_gold_monastery), (1000, 1000, 2000));
    assert_eq!((r.missionary_time_level, r.missionary_time_monastery), (10_000, 10_000));
    assert_eq!(r.adopt_books, 100);
    assert_eq!((r.realm_convert_gold, r.realm_convert_piety), (6000, 1000));
    assert_eq!(r.cc_ms, (600_000, 1_800_000));
    assert_eq!(r.pagan_ms, (180_000, 300_000));
    assert_eq!((r.pagan_base, r.pagan_king, r.cc_pct_king), (30, 10, 20));
    assert_eq!((r.change_piety, r.change_gold_other, r.change_gold_pagan), (1000, 100, 20));
    assert_eq!((r.change_realms_other_pct, r.change_realms_pagan, r.change_kp), (30, 1, -5));
    assert_eq!((r.change_old_rel, r.change_new_rel, r.change_new_rel_pagan), (-500, 300, 500));
    assert_eq!((r.donate_piety, r.donate_pope_rel, r.donate_ne_rel), (1000, 200, 50));
    assert_eq!((r.ask_piety, r.ask_pope_rel, r.ask_ne_rel), (1000, 1000, 100));
    assert_eq!((r.cex_rel_div, r.cex_wars_mul, r.cex_cathedral), (100, -2, 5));
    assert_eq!((r.cex_threshold, r.cex_restore), (-5, -2));
    assert_eq!((r.cex_err_ms, r.cex_err_val), (300_000, 1));
    assert_eq!(r.cex_check_ms, (1_200_000, 2_400_000));
    assert_eq!((r.c_muslim, r.c_pagan, r.c_cath_ex, r.c_orth_dep), (5, 5, 2, 2));
    assert_eq!((r.c_under_muslim, r.c_under_pagan, r.c_wars_vs_cath, r.c_threshold), (3, 3, 3, 10));
    assert_eq!((r.c_refuse_err, r.c_refuse_rel_ne, r.c_agree_rel_ne), (-3, -100, 100));
    assert_eq!((r.rome_destroyed, r.rome_back_cath, r.rome_back_pope), (-800, 200, 1000));
    assert_eq!((r.orth_ind_piety, r.orth_ind_gold_realm, r.orth_ind_rel), (1000, 1000, -500));
    assert_eq!((r.jihad_piety, r.jihad_gold, r.jihad_range), (1000, 1000, 700));
    assert_eq!(r.jihad_ms, (7000, 15_000));
    assert_eq!(r.jihad_mosque_ms, (60_000, 120_000));
    assert_eq!(r.orth_hq_pct, 10);
    // модификаторы 1.05 (`religion.json`) — данные главнее таблицы разбора (IGN/демо)
    let m = |s| t().religion_mod(s);
    assert_eq!(m(ReligionState::Catholic).gold_pct, 30);
    assert_eq!(m(ReligionState::OrthodoxDependent).gold_pct, 10);
    assert_eq!(m(ReligionState::OrthodoxDependent).piety_pct, 30);
    assert_eq!(m(ReligionState::OrthodoxDependent).morale, -3);
    assert_eq!(m(ReligionState::OrthodoxIndependent).books_pct, 30);
    assert_eq!(m(ReligionState::Muslim).morale, 3);
    assert_eq!(m(ReligionState::Pagan).gold_pct, -30);
    assert!(t().pope_names.len() >= 30);
}

#[test]
fn formulas() {
    let r = rt();
    let c = convert_cost(&r, 3, 2, 0);
    assert_eq!((c.piety, c.gold, c.ms), (1000, 3000 + 4000, 50_000));
    let c = convert_cost(&r, 3, 2, 1);
    assert_eq!((c.gold, c.ms), (9000, 60_000));
    assert_eq!(convert_fail_pct(&r, 2, 1), 50);
    assert_eq!(convert_fail_pct(&r, 5, 3), 10);
    assert_eq!(convert_kill_pct(&r, 2, 1), 50);
    assert_eq!(convert_kill_pct(&r, 5, 3), 0);
    assert_eq!(adopt_cost(&r, -10), 1000);
    assert_eq!(adopt_cost(&r, -4), 400);
    assert_eq!(change_need(&r, false, 10), 3);
    assert_eq!(change_need(&r, false, 8), 3);
    assert_eq!(change_need(&r, true, 8), 1);
    assert_eq!(change_cost(&r, false, 40), (1000, 4000));
    assert_eq!(change_cost(&r, true, 40), (1000, 800));
    assert_eq!(change_spin_pct(&r, false, 0, 0), 100);
    assert_eq!(change_spin_pct(&r, false, 2, 0), 40);
    assert_eq!(change_spin_pct(&r, true, 1, 3), 10);
    // отношение 250 → 2, две начатые войны −4, собор +5, ошибки −3 → 0
    assert_eq!(excom_score(&r, 250, 2, 1, -3), 0);
    assert_eq!(excom_score(&r, -600, 0, 0, 0), -6);
    assert_eq!(cathedral_pct(&r, 2), 40);
    assert_eq!(pagan_join_pct(&r, 2), 50);
    assert_eq!(autocephaly_cost(&r, 4), (1000, 4000));
    assert!(burning_icon(ReligionState::CatholicExcommunicated));
    assert!(burning_icon(ReligionState::OrthodoxIndependent));
    assert!(!burning_icon(ReligionState::Catholic));
    // одна палитра с легендой фильтра «Религии» (Q3)
    use crate::view::polit_lut::religion_rgb as legend;
    assert_eq!(religion_rgb(ReligionState::Catholic), legend("catholic"));
    assert_eq!(religion_rgb(ReligionState::CatholicExcommunicated), legend("catholic_ex"));
    assert_eq!(religion_rgb(ReligionState::OrthodoxDependent), legend("orthodox"));
    assert_eq!(religion_rgb(ReligionState::OrthodoxIndependent), legend("orthodox_ind"));
    assert_eq!(religion_rgb(ReligionState::Muslim), legend("muslim"));
    assert_eq!(religion_rgb(ReligionState::Pagan), legend("pagan"));
}

#[test]
fn conversion_by_cleric() {
    let mut w = world(Some("England"));
    let en = kingdom(&w, "England");
    let york = pid(&w, "York");
    w.provinces[york as usize - 1].faith = Faith::Orthodox;
    assert_eq!(w.convert_quote(t(), york), Err(RelError::NoCleric));
    let c = cleric(&mut w, en, 3);
    w.appoint_governor(t(), york, Some(c)).unwrap();
    let q = w.convert_quote(t(), york).unwrap();
    let lvl = w.province(york).unwrap().town.level as i64;
    let mon = w.monasteries(york) as i64;
    assert_eq!(q.cost.piety, 1000);
    assert_eq!(q.cost.gold, 1000 * lvl + 2000 * mon);
    assert_eq!(q.cost.ms as i64, 10_000 * (lvl + mon));
    let s = w.king_talent(en, Talent::Religion) as i64;
    assert_eq!(q.fail_pct, (75 - 30 - 5 * s).clamp(0, 100));
    assert_eq!(q.kill_pct, (80 - 30 - 10 * s).clamp(0, 100));
    w.kingdoms[en].treasury.piety = 0;
    assert_eq!(w.start_conversion(t(), york), Err(RelError::NoPiety(1000)));
    rich(&mut w, en);
    let gold0 = w.kingdoms[en].treasury.gold;
    w.start_conversion(t(), york).unwrap();
    assert!(w.province(york).unwrap().mood.converting);
    assert_eq!(w.start_conversion(t(), york), Err(RelError::Busy));
    assert!(w.kingdoms[en].treasury.gold <= gold0 - q.cost.gold + w.kingdoms[en].balance.total.abs() + 1);
    rel_events(&mut w);
    run_ms(&mut w, q.cost.ms + 5000);
    let ev = rel_events(&mut w);
    let p = w.province(york).unwrap();
    assert!(!p.mood.converting);
    assert!(w.conversion_of(york).is_none());
    let ok = ev.iter().any(|e| matches!(e, ReligionEvent::Converted { by: ConvertedBy::Cleric, .. }));
    let failed = ev.iter().find_map(|e| match e {
        ReligionEvent::ConversionFailed { cleric_died, .. } => Some(*cleric_died),
        _ => None,
    });
    assert!(ok ^ failed.is_some(), "{ev:?}");
    if ok {
        assert_eq!(p.faith, Faith::Catholic);
        assert_eq!(w.kingdoms[en].court.get(c).unwrap().stars, 4);
    } else {
        assert_eq!(p.faith, Faith::Orthodox);
        assert_eq!(w.kingdoms[en].court.get(c).is_none(), failed.unwrap());
    }
}

#[test]
fn conversion_outcomes_follow_chances() {
    // 0★, без таланта: провал 75 %, гибель при провале 80 %
    let mut conv = 0;
    let mut died = 0;
    let mut failed = 0;
    for seed in 0..40u64 {
        let mut w = SimWorld::new(wd(), t(), Period::High, seed, SimConfig::default());
        w.player = Some(kingdom(&w, "England"));
        w.diplomacy.ai_paused = true;
        w.init_diplomacy(t());
        w.init_religion(t());
        let en = kingdom(&w, "England");
        if w.king_talent(en, Talent::Religion) != 0 {
            continue;
        }
        let york = pid(&w, "York");
        w.provinces[york as usize - 1].faith = Faith::Muslim;
        let c = cleric(&mut w, en, 0);
        w.appoint_governor(t(), york, Some(c)).unwrap();
        rich(&mut w, en);
        let q = w.start_conversion(t(), york).unwrap();
        run_ms(&mut w, q.ms + 5000);
        for e in rel_events(&mut w) {
            match e {
                ReligionEvent::Converted { .. } => conv += 1,
                ReligionEvent::ConversionFailed { cleric_died, .. } => {
                    failed += 1;
                    died += cleric_died as u32;
                }
                _ => {}
            }
        }
    }
    let n = conv + failed;
    assert!(n >= 10, "мало проб: {n}");
    assert!(failed > conv, "провал 75 %: {failed} из {n}");
    assert!(died > 0 && died <= failed);
}

#[test]
fn adopt_and_take_authority() {
    let mut w = world(Some("England"));
    let (en, fr) = (kingdom(&w, "England"), kingdom(&w, "France"));
    let id = w.kingdoms[fr].provinces[1];
    w.declare_war(t(), en, fr);
    w.conquer(t(), id, en).unwrap();
    let nost = w.province(id).unwrap().mood.nostalgia.value;
    assert_eq!(nost, t().happiness.nostalgy_val);
    assert!(w.authority_pending(id));
    // взятие власти: 6000 золота + 1000 благочестия
    w.kingdoms[en].treasury.gold = 5999;
    w.kingdoms[en].treasury.piety = 1000;
    assert_eq!(w.take_authority(t(), id), Err(RelError::NoGold(6000)));
    rich(&mut w, en);
    let (g, p) = (w.kingdoms[en].treasury.gold, w.kingdoms[en].treasury.piety);
    w.take_authority(t(), id).unwrap();
    assert_eq!(w.kingdoms[en].treasury.gold, g - 6000);
    assert_eq!(w.kingdoms[en].treasury.piety, p - 1000);
    assert!(!w.authority_pending(id));
    assert_eq!(w.take_authority(t(), id), Err(RelError::NothingToDo));
    // ассимиляция: 100 книг за очко ностальгии, нужен клирик-наместник
    assert_eq!(w.adopt_quote(t(), id), Err(RelError::NoCleric));
    let c = cleric(&mut w, en, 1);
    w.appoint_governor(t(), id, Some(c)).unwrap();
    let books = w.adopt_quote(t(), id).unwrap();
    assert_eq!(books, 100 * nost.abs());
    w.kingdoms[en].treasury.books = books;
    assert_eq!(w.adopt_population(t(), id), Ok(books));
    assert_eq!(w.province(id).unwrap().mood.nostalgia.value, 0);
    assert_eq!(w.kingdoms[en].treasury.books, 0);
}

#[test]
fn change_state_religion() {
    let mut w = world(Some("England"));
    let (en, fr, se) = (
        kingdom(&w, "England"),
        kingdom(&w, "France"),
        kingdom(&w, "Serbia"),
    );
    assert_eq!(w.change_quote(t(), en, Faith::Pagan), Err(RelError::PaganForbidden));
    let n = w.kingdoms[en].provinces.len();
    let q = w.change_quote(t(), en, Faith::Orthodox).unwrap();
    assert_eq!(q.need, (n * 30).div_ceil(100));
    rich(&mut w, en);
    assert_eq!(
        w.change_religion(t(), en, Faith::Orthodox),
        Err(RelError::FewProvinces(0, q.need))
    );
    let cap = w.kingdoms[en].capital;
    let ids: Vec<ProvinceId> = w.kingdoms[en].provinces.clone();
    for &id in ids.iter().filter(|&&id| Some(id) != cap).take(q.need) {
        w.provinces[id as usize - 1].faith = Faith::Orthodox;
    }
    let q = w.change_quote(t(), en, Faith::Orthodox).unwrap();
    let levels: i64 = ids.iter().map(|&id| w.province(id).unwrap().town.level as i64).sum();
    assert_eq!((q.piety, q.gold), (1000, 100 * levels));
    let kp0 = w.kingdoms[en].power;
    let (rf, rs) = (w.relation(en, fr), w.relation(en, se));
    let gold0 = w.kingdoms[en].treasury.gold;
    let spun = w.change_religion(t(), en, Faith::Orthodox).unwrap();
    assert_eq!(w.kingdoms[en].religion, ReligionState::OrthodoxDependent);
    assert_eq!(w.kingdoms[en].power, (kp0 - 5).max(super::power::KP_MIN));
    assert_eq!(w.relation(en, fr), (rf - 500).max(-1000));
    assert_eq!(w.relation(en, se), (rs + 300).min(1000));
    assert_eq!(w.kingdoms[en].treasury.gold, gold0 - q.gold);
    assert!(spun.len() <= q.at_risk);
    if q.spin_pct == 100 {
        assert_eq!(spun.len(), q.at_risk);
    }
    for id in spun {
        assert!(w.rebels.armies.iter().any(|a| a.province == id && a.kingdom == en));
        assert_ne!(Some(id as ProvinceId), cap);
    }
}

#[test]
fn donate_and_excommunication_cycle() {
    let mut w = world(Some("England"));
    let (en, fr, pa) = (
        kingdom(&w, "England"),
        kingdom(&w, "France"),
        kingdom(&w, "Papacy"),
    );
    rich(&mut w, en);
    let (rp, rf) = (w.relation(en, pa), w.relation(en, fr));
    w.donate_to_pope(t(), en).unwrap();
    assert_eq!(w.relation(en, pa), rp + 200);
    assert_eq!(w.relation(en, fr), rf + 50);
    assert_eq!(w.kingdoms[en].treasury.piety, w.kingdoms[en].treasury.max_piety - 1000);
    assert_eq!(w.ask_forgiveness(t(), en), Err(RelError::NotExcommunicated));
    // три начатые войны: 200/100 + 3 × (−2) = −4 > −5; отношение с папой −300 → −3 − 6 = −9 ≤ −5
    w.diplomacy.relations.set(en, pa, -300);
    for key in ["Scotland", "Ireland", "Wales"] {
        let o = kingdom(&w, key);
        w.declare_war(t(), en, o);
    }
    let cath = w.cathedrals_of(t(), en) as i64;
    assert_eq!(w.excom_score_of(t(), en), -3 - 6 + 5 * cath);
    if w.excom_score_of(t(), en) > -5 {
        w.diplomacy.relations.set(en, pa, -1000);
    }
    run_ms(&mut w, 2_400_000 + 10_000);
    assert!(w.excommunicated(en), "счёт {}", w.excom_score_of(t(), en));
    assert!(rel_events(&mut w).iter().any(|e| matches!(e, ReligionEvent::Excommunicated { abuse: false, .. })));
    assert_eq!(w.kingdoms[en].religion, ReligionState::CatholicExcommunicated);
    // мир, просьба о прощении (+1000 к папе) → прощён сразу
    for key in ["Scotland", "Ireland", "Wales"] {
        let o = kingdom(&w, key);
        w.make_peace(t(), en, o);
    }
    rich(&mut w, en);
    assert_eq!(w.ask_forgiveness(t(), en), Ok(true));
    assert!(!w.excommunicated(en));
}

#[test]
fn errors_decay_toward_zero() {
    let mut w = world(None);
    let en = kingdom(&w, "England");
    w.religion.cex[en].errors = -3;
    run_ms(&mut w, 300_000 * 2 + 5000);
    assert_eq!(w.religion.cex[en].errors, -1);
    run_ms(&mut w, 300_000 * 3);
    assert_eq!(w.religion.cex[en].errors, 0);
}

/// Мусульманская держава с католическими провинциями — цель похода.
fn crusade_target(w: &mut SimWorld) -> usize {
    let al = kingdom(w, "Almohads");
    let ids: Vec<ProvinceId> = w.kingdoms[al].provinces.iter().copied().take(2).collect();
    for id in ids {
        w.provinces[id as usize - 1].faith = Faith::Catholic;
    }
    al
}

#[test]
fn crusade_score_and_ai_crusade() {
    let mut w = world(None);
    let al = crusade_target(&mut w);
    let base = 5 + 2 * 3;
    assert_eq!(w.crusade_score(t(), al), base);
    assert!(base >= 10);
    let en = kingdom(&w, "England");
    assert_eq!(w.crusade_score(t(), en), 0);
    run_ms(&mut w, 600_000 + 10_000);
    let c = w.religion.crusade.clone().expect("поход");
    assert_eq!(c.target, al);
    assert!(w.at_war(c.leader, al));
    assert!(w.catholic_realm(c.leader));
    // война похода не идёт в «начатые войны» вождя
    assert!(!w.war_started_by(c.leader, al));
    if let Some(id) = c.crusader {
        assert_eq!(w.kingdoms[c.leader].court.get(id).unwrap().special, Special::Crusader);
    }
    // мир — конец похода
    w.make_peace(t(), c.leader, al);
    run_ms(&mut w, 5000);
    assert!(w.religion.crusade.is_none());
}

#[test]
fn crusade_offer_refused_by_player() {
    let mut w = world(None);
    let al = crusade_target(&mut w);
    // вождь — сильнейший католик; ставим игрока туда
    run_ms(&mut w, 0);
    let leader = {
        let dt = super::diplomacy::DiplTables::from_sim(t());
        (0..w.kingdoms.len())
            .filter(|&k| k != al && w.alive(k) && w.catholic_realm(k) && !w.is_vassal(k))
            .max_by_key(|&k| (w.power_rating(&dt, k), std::cmp::Reverse(k)))
            .unwrap()
    };
    w.player = Some(leader);
    // казна — в рейтинг Силы: держим игрока сильнейшим до проверки похода
    w.kingdoms[leader].treasury.gold = 50_000_000;
    let fr = (0..w.kingdoms.len())
        .find(|&k| k != leader && w.catholic_realm(k) && w.alive(k))
        .unwrap();
    let r0 = w.relation(leader, fr);
    // проверка похода — раз в 5–10 мин; просьба ждёт ответа 2 мин
    for _ in 0..200 {
        if w.religion.crusade_offer.is_some() {
            break;
        }
        w.run_ticks(t(), 1);
    }
    let o = w.religion.crusade_offer.clone().unwrap_or_else(|| {
        panic!(
            "просьба вести поход: поход {:?}, след {} сейчас {} игрок {leader} очки {}",
            w.religion.crusade,
            w.religion.crusade_next_ms,
            w.tick_time_ms(),
            w.crusade_score(t(), al)
        )
    });
    assert_eq!((o.kingdom, o.target), (leader, al));
    assert!(w.religion.crusade.is_none());
    w.answer_crusade(t(), false).unwrap();
    assert_eq!(w.religion.cex[leader].errors, -3);
    assert_eq!(w.relation(leader, fr), r0 - 100);
    assert!(w.religion.crusade_offer.is_none());
}

#[test]
fn pope_election_own_pope_and_abuse() {
    let mut w = world(Some("England"));
    let (en, fr) = (kingdom(&w, "England"), kingdom(&w, "France"));
    assert!(w.religion.pope.holder.is_none());
    assert!(!w.religion.pope.name.is_empty());
    let c = cleric(&mut w, en, 5);
    for k in 0..w.kingdoms.len() {
        if k != en {
            w.kingdoms[k].court.knights.retain(|_, kn| kn.profession != Profession::Cleric);
        }
    }
    w.religion.pope.die_ms = w.tick_time_ms();
    run_ms(&mut w, 5000);
    assert_eq!(w.religion.pope.holder, Some((en, c)));
    assert_eq!(w.own_pope(en), Some(c));
    let kn = w.kingdoms[en].court.get(c).unwrap();
    assert_eq!(kn.special, Special::Pope);
    assert!(kn.born_ms.is_some());
    assert!(w.religion.pope.die_ms > w.tick_time_ms());
    // свой папа: отлучить Францию, которая с Ватиканом не ссорилась, — злоупотребление
    rich(&mut w, en);
    assert_eq!(w.excommunicate(t(), en, fr), Ok(false));
    assert!(w.excommunicated(en));
    assert!(!w.excommunicated(fr));
    assert!(w.religion.pope.holder.is_none());
    assert!(w.kingdoms[en].court.get(c).is_none());
}

#[test]
fn own_pope_legit_excommunication_and_crusade() {
    let mut w = world(Some("England"));
    let (en, fr, pa) = (kingdom(&w, "England"), kingdom(&w, "France"), kingdom(&w, "Papacy"));
    let c = cleric(&mut w, en, 5);
    let now = w.tick_time_ms();
    w.religion.pope.holder = Some((en, c));
    w.religion.pope.die_ms = now + 3_600_000;
    w.kingdoms[en].court.get_mut(c).unwrap().special = Special::Pope;
    w.diplomacy.relations.set(fr, pa, -1000);
    rich(&mut w, en);
    if w.excom_score_of(t(), fr) >= -2 {
        w.religion.cex[fr].errors = -20;
    }
    assert_eq!(w.excommunicate(t(), en, fr), Ok(true));
    assert!(w.excommunicated(fr));
    assert_eq!(w.own_pope(en), Some(c));
    // поход через своего папу на отлучённую Францию
    rich(&mut w, en);
    w.call_crusade(t(), en, fr).unwrap();
    let cr = w.religion.crusade.clone().unwrap();
    assert_eq!((cr.leader, cr.target), (en, fr));
    assert!(w.at_war(en, fr));
}

#[test]
fn autocephaly_and_kneel() {
    let mut w = world(Some("Serbia"));
    let se = kingdom(&w, "Serbia");
    assert_eq!(w.kingdoms[se].religion, ReligionState::OrthodoxDependent);
    assert_eq!(w.declare_autocephaly(t(), se), Err(RelError::NoPatriarchCandidate));
    let royal = cleric(&mut w, se, 5);
    w.kingdoms[se].court.get_mut(royal).unwrap().royal_blood = true;
    assert_eq!(w.declare_autocephaly(t(), se), Err(RelError::NoPatriarchCandidate));
    let c = cleric(&mut w, se, 5);
    let other = (0..w.kingdoms.len())
        .find(|&k| k != se && w.alive(k) && w.kingdoms[k].religion == ReligionState::OrthodoxDependent)
        .unwrap();
    let r0 = w.relation(se, other);
    rich(&mut w, se);
    let n = w.kingdoms[se].provinces.len() as i64;
    let g0 = w.kingdoms[se].treasury.gold;
    w.declare_autocephaly(t(), se).unwrap();
    assert_eq!(w.kingdoms[se].treasury.gold, g0 - 1000 * n);
    assert_eq!(w.kingdoms[se].religion, ReligionState::OrthodoxIndependent);
    assert_eq!(w.kingdoms[se].court.get(c).unwrap().special, Special::Patriarch);
    assert_eq!(w.relation(se, other), r0 - 500);
    if let Some(byz) = w.byzantium() {
        assert!(w.at_war(byz, se));
    }
    w.kneel(t(), se).unwrap();
    assert_eq!(w.kingdoms[se].religion, ReligionState::OrthodoxDependent);
    assert!(w.kingdoms[se].court.get(c).is_none());
    assert!(w.religion.patriarchs.is_empty());
    if let Some(byz) = w.byzantium() {
        assert!(!w.at_war(byz, se));
    }
}

#[test]
fn patriarch_death_without_heir_returns_dependence() {
    let mut w = world(None);
    let se = kingdom(&w, "Serbia");
    let c = cleric(&mut w, se, 5);
    rich(&mut w, se);
    w.declare_autocephaly(t(), se).unwrap();
    let now = w.tick_time_ms();
    w.religion.patriarchs.insert(se, (c, now));
    run_ms(&mut w, 5000);
    assert!(w.kingdoms[se].court.get(c).is_none());
    assert_eq!(w.kingdoms[se].religion, ReligionState::OrthodoxDependent);
}

#[test]
fn jihad_defense_only_spawns_and_stops_piety() {
    let mut w = world(None);
    let (al, cas) = (kingdom(&w, "Almohads"), kingdom(&w, "Castilia"));
    rich(&mut w, al);
    assert_eq!(w.declare_jihad(t(), al), Err(RelError::NotDefending));
    // напали мусульмане — не оборона
    w.declare_war(t(), al, cas);
    assert_eq!(w.declare_jihad(t(), al), Err(RelError::NotDefending));
    w.make_peace(t(), al, cas);
    w.declare_war(t(), cas, al);
    let kp0 = w.kingdoms[al].power;
    w.declare_jihad(t(), al).unwrap();
    assert_eq!(w.kingdoms[al].power, (kp0 - 1).max(super::power::KP_MIN));
    assert_eq!(w.kingdoms[al].piety.total, 0);
    run_ms(&mut w, 130_000);
    let spawns = w.take_jihad_spawns();
    assert!(spawns.len() >= 8, "воины каждые 7–15 с: {}", spawns.len());
    assert!(spawns.iter().all(|s| s.kingdom == al));
    assert!(spawns.iter().any(|s| !s.at_mosque && s.radius_px == 700));
    w.make_peace(t(), cas, al);
    run_ms(&mut w, 5000);
    assert!(!w.religion.jihads.contains_key(&al));
}

#[test]
fn pagans_have_no_piety_and_pagan_provinces_join() {
    let mut w = world(None);
    let li = kingdom(&w, "Lithuania");
    w.run_ticks(t(), 1);
    assert_eq!(w.kingdoms[li].piety.total, 0);
    let en = kingdom(&w, "England");
    let york = pid(&w, "York");
    w.provinces[york as usize - 1].faith = Faith::Pagan;
    run_ms(&mut w, 3 * 3_600_000);
    assert_eq!(w.province(york).unwrap().faith, Faith::Catholic);
    assert!(w.kingdoms[en].piety.total >= 0);
}

#[test]
fn rome_destroyed_and_returned() {
    let mut w = world(Some("England"));
    let (en, fr, pa) = (kingdom(&w, "England"), kingdom(&w, "France"), kingdom(&w, "Papacy"));
    let rome = pid(&w, "Rome");
    let rf = w.relation(en, fr);
    w.declare_war(t(), en, pa);
    w.conquer(t(), rome, en).unwrap();
    assert!(w.religion.papacy_destroyed);
    assert!(w.papacy().is_none());
    assert_eq!(w.relation(en, fr), (rf - 800).max(-1000));
    rich(&mut w, en);
    assert_eq!(w.donate_to_pope(t(), en), Err(RelError::NoPapacy));
    let r1 = w.relation(en, fr);
    w.make_peace(t(), en, pa);
    w.return_rome(t(), en).unwrap();
    assert!(!w.religion.papacy_destroyed);
    assert!(w.papacy().is_some());
    assert_eq!(w.relation(en, fr), (r1 + 200).min(1000));
}

#[test]
fn religion_survives_save_load() {
    let mut w = world(Some("Serbia"));
    let se = kingdom(&w, "Serbia");
    cleric(&mut w, se, 5);
    rich(&mut w, se);
    w.declare_autocephaly(t(), se).unwrap();
    w.religion.cex[se].errors = -2;
    let s = SaveGame::capture(&w, "q12", false);
    let json = s.to_json();
    let back = SaveGame::from_json(&json).unwrap();
    assert_eq!(back.world.religion, w.religion);
    assert_eq!(back.world.kingdoms[se].religion, ReligionState::OrthodoxIndependent);
}

#[test]
fn deterministic_by_seed() {
    let mk = || {
        let mut w = world(None);
        crusade_target(&mut w);
        run_ms(&mut w, 3_600_000);
        (w.religion.clone(), w.kingdoms.iter().map(|k| k.religion).collect::<Vec<_>>())
    };
    assert_eq!(mk(), mk());
}
