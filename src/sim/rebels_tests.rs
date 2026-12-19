//! Тесты Q18 — бунтовщики и лоялисты: записи учёта → армии на карте, потолки риска, знаменитые
//! мятежники (опыт → звёзды → элита → государство), лоялисты (×8, исчезновение), грабёж зон,
//! входы Q13 (мятежи армий, вторжения), Iron Fist и «отлучённого без штрафа», сохранение.

use super::army::{BattleKind, Order, Side, Target};
use super::army_tests::{england, kt, real_map, run_secs};
use super::battle::Src;
use super::battle_world::Strike;
use super::happiness::{RebelArmy, rebel_stars};
use super::knights::Skill;
use super::rebels::star_attack_pct;
use super::save::SaveGame;
use super::tables::ReligionState;
use super::tests::kingdom;
use super::world::SimEvent;
use crate::data::politmap::ProvinceId;

use super::tests::t;

/// Первая свободная зона уровня ≥ 2 в провинции.
fn free_zone(w: &super::world::SimWorld, p: ProvinceId) -> u16 {
    w.province(p)
        .unwrap()
        .zones
        .iter()
        .position(|z| z.level >= 2)
        .expect("зона есть") as u16
}

// ---------------------------------------------------------------------------------------------
// спавн: запись учёта + армия на карте
// ---------------------------------------------------------------------------------------------

#[test]
fn debug_spawn_links_ledger_and_map() {
    let t = t();
    let (mut w, e, cap, _king) = england();
    w.set_army_map(real_map(&w));
    let msg = w.debug_rebels(t, cap);
    assert!(msg.contains("бунт"), "{msg}");
    assert_eq!(w.rebels.armies.len(), 1);
    let entry = &w.rebels.armies[0];
    assert_eq!(entry.province, cap as u16);
    assert_eq!(entry.kingdom, e);
    assert_eq!(entry.squads, 3, "риск ≤ 5 % → 3 отряда");
    let id = entry.army.expect("армия на карте");
    let a = w.armies.get(id).unwrap();
    assert!(a.owner.is_none());
    let tag = a.rebel.unwrap();
    assert_eq!((tag.against, tag.loyalist, tag.famous), (e, false, false));
    assert!(tag.patron.is_none());
    assert_eq!(a.squads.len(), 3);
    assert_eq!(a.max_men, a.men(), "стартовое здоровье");
    assert_eq!(w.rebel_health(id), 100);
    assert!(
        w.take_events()
            .iter()
            .any(|ev| matches!(ev, SimEvent::RebelsRose { province, .. } if *province == cap))
    );
    // второй раз — опыт, а не второй бунт
    let msg = w.debug_rebels(t, cap);
    assert!(msg.contains("опыт"), "{msg}");
    assert_eq!(w.rebels.armies.len(), 1);
    assert_eq!(w.rebels.experience_of(0), t.unrest.famous_exp);
}

#[test]
fn risk_roll_spawns_map_army_within_limits() {
    let t = t();
    let (mut w, e, _, _) = england();
    w.set_army_map(real_map(&w));
    for &p in &w.kingdoms[e].provinces.clone() {
        w.provinces[p as usize - 1].mood.plunder.set(-60);
    }
    w.refresh(t);
    w.run_ticks(t, 3 * 3_600_000 / w.clock.tick_ms);
    assert!(!w.rebels.armies.is_empty(), "за три часа бунт случается");
    for a in &w.rebels.armies {
        let id = a.army.expect("у записи есть армия на карте");
        assert!(w.armies.get(id).is_some_and(|m| m.rebel.is_some()));
    }
    assert!(w.rebels.in_kingdom(e) <= 5);
    for &p in &w.kingdoms[e].provinces.clone() {
        assert!(w.rebels.in_province(p as u16, false) <= 1);
    }
}

#[test]
fn spawn_blocks_province_kingdom_europe_and_pause() {
    let t = t();
    let (mut w, e, cap, _) = england();
    w.set_army_map(real_map(&w));
    let r = &t.rebels;
    // одна армия на провинцию
    w.rebels.spawn(RebelArmy {
        province: cap as u16,
        kingdom: e,
        squads: 3,
        loyalist: false,
        famous: false,
        army: None,
    });
    assert_eq!(
        w.rebels.spawn_block(r, cap as u16, e, false, 0),
        Some(super::happiness::SpawnBlock::Province)
    );
    // пять армий на королевство
    let others: Vec<ProvinceId> = w.kingdoms[e]
        .provinces
        .iter()
        .copied()
        .filter(|&p| p != cap)
        .take(4)
        .collect();
    for &p in &others {
        w.rebels.spawn(RebelArmy {
            province: p as u16,
            kingdom: e,
            squads: 3,
            loyalist: false,
            famous: false,
            army: None,
        });
    }
    let sixth = w.kingdoms[e]
        .provinces
        .iter()
        .copied()
        .find(|p| *p != cap && !others.contains(p))
        .unwrap();
    assert_eq!(
        w.rebels.spawn_block(r, sixth as u16, e, false, 0),
        Some(super::happiness::SpawnBlock::Kingdom)
    );
    // пятьдесят на Европу: записи в других державах
    let mut n = 5;
    for p in w.provinces.iter() {
        if n >= r.local_max {
            break;
        }
        if p.owner == Some(e) {
            continue;
        }
        w.rebels.spawn(RebelArmy {
            province: p.id as u16,
            kingdom: p.owner.unwrap(),
            squads: 3,
            loyalist: false,
            famous: false,
            army: None,
        });
        n += 1;
    }
    assert_eq!(n, r.local_max);
    let other = w
        .provinces
        .iter()
        .filter(|p| p.owner.is_some() && p.owner != Some(e))
        .find(|p| w.rebels.in_province(p.id as u16, false) == 0)
        .unwrap()
        .id;
    assert_eq!(
        w.rebels.spawn_block(
            r,
            other as u16,
            w.province(other).unwrap().owner.unwrap(),
            false,
            0
        ),
        Some(super::happiness::SpawnBlock::Europe)
    );
    // пауза 5 минут после разгрома армии на карте
    let (mut w2, e2, cap2, _) = england();
    w2.set_army_map(real_map(&w2));
    w2.debug_rebels(t, cap2);
    let id = w2.rebels.armies[0].army.unwrap();
    w2.armies.armies.remove(&id);
    w2.rebels_kill_army(t, id);
    assert!(!w2.rebels.can_spawn(r, cap2 as u16, e2, false, 0));
    let msg = w2.debug_rebels(t, cap2);
    assert!(msg.contains("лимит"), "{msg}");
    assert!(
        w2.rebels
            .can_spawn(r, cap2 as u16, e2, false, r.next_rebels_kill_time)
    );
    w2.armies.time_ms = r.next_rebels_kill_time;
    assert!(w2.debug_rebels(t, cap2).contains("бунт"));
}

// ---------------------------------------------------------------------------------------------
// знаменитые мятежники: опыт → звёзды → элита → государство
// ---------------------------------------------------------------------------------------------

#[test]
fn star_ladder_and_stars_formula() {
    assert_eq!(rebel_stars(799, 800), 0);
    assert_eq!(rebel_stars(800, 800), 1);
    assert_eq!(rebel_stars(3200, 800), 4);
    assert_eq!(rebel_stars(8000, 800), 10);
    assert_eq!(rebel_stars(999_999, 800), 10, "не больше 10");
    assert_eq!(star_attack_pct(0), 0);
    assert_eq!(star_attack_pct(1), 10);
    assert_eq!(star_attack_pct(3), 10);
    assert_eq!(star_attack_pct(4), 30);
    assert_eq!(star_attack_pct(6), 30);
    assert_eq!(star_attack_pct(7), 50);
    assert_eq!(star_attack_pct(10), 50);
}

#[test]
fn famous_rebel_xp_stars_elite_and_health() {
    let t = t();
    let (mut w, e, cap, _) = england();
    w.set_army_map(real_map(&w));
    w.debug_rebels(t, cap);
    let id = w.rebels.armies[0].army.unwrap();
    // 800 опыта — знаменитый, 1★: +1 элитный отряд
    assert!(w.rebels_gain_xp_for_army(t, id, 800));
    assert!(w.rebels.armies[0].famous);
    assert!(
        w.armies.get(id).unwrap().rebel.unwrap().famous,
        "флаг и на карте"
    );
    assert_eq!(w.rebel_stars_of(t, id), 1);
    let a = w.armies.get(id).unwrap();
    assert_eq!(a.squads.len(), 4, "3 + 1 элитный");
    assert_eq!(a.attack_pct, 10);
    assert_eq!(a.max_men, a.men());
    // звёзды 2…4: ещё три отряда, бонус 30
    assert!(!w.rebels_gain_xp_for_army(t, id, 2400));
    assert_eq!(w.rebel_stars_of(t, id), 4);
    let a = w.armies.get(id).unwrap();
    assert_eq!(a.squads.len(), 7);
    assert_eq!(a.attack_pct, 30);
    // элитный отряд — лучший юнит державы (её список + список края; рекорд CTK+защита)
    let at = &t.army;
    let mut pool = at.kingdom_list(&w.kingdoms[e].key);
    pool.extend(at.local_list(&w.province(cap).unwrap().key));
    let best = pool
        .into_iter()
        .filter(|&u| at.def(u).recruitable && !at.def(u).siege)
        .map(|u| {
            (
                at.def(u).ctk_melee.max(at.def(u).ctk_ranged) + at.def(u).defence,
                u,
            )
        })
        .max()
        .map(|(_, u)| u);
    assert!(a.squads.iter().any(|s| s.unit == best.expect("юнит есть")));
    // здоровье: потери снижают, лагерь при < 30
    for s in &mut w.armies.armies.get_mut(&id).unwrap().squads {
        s.men = 1;
    }
    let h = w.rebel_health(id);
    assert!((0..100).contains(&h), "{h}");
    assert!(h < t.rebels.camp_min_health, "лагерь при здоровье < 30");
}

#[test]
fn famous_rebel_founds_kingdom_of_the_province() {
    let t = t();
    let (mut w, e, cap, _king) = england();
    w.set_army_map(real_map(&w));
    w.debug_rebels(t, cap);
    let id = w.rebels.armies[0].army.unwrap();
    w.rebels_gain_xp_for_army(t, id, 4800); // 6★
    assert_eq!(w.rebel_stars_of(t, id), 6);
    // штурм города один — знаменитый берёт и основывает государство
    let bid = w
        .request_battle(t, BattleKind::TownAssault, cap, vec![id], vec![])
        .unwrap();
    let _ = w.finish_battle(t, bid, Side::Attacker, &[]);
    let ev = w.take_events();
    let rk = ev.iter().find_map(|x| match x {
        SimEvent::RebelKingdom {
            province, kingdom, ..
        } if *province == cap => Some(*kingdom),
        _ => None,
    });
    let rk = rk.expect("государство основано");
    let kd = &w.kingdoms[rk];
    assert_eq!(kd.key, w.province(cap).unwrap().key, "имя провинции");
    assert_eq!(kd.capital, Some(cap));
    assert_eq!(kd.provinces, vec![cap]);
    assert!(kd.religion.faith() == w.province(cap).unwrap().faith);
    // армия — армия державы: вождь маршалом, мятежника нет
    let a = w.armies.get(id).unwrap();
    assert_eq!(a.owner, Some(rk));
    assert!(a.rebel.is_none());
    let m = a.marshal.expect("вождь — маршал");
    let kn = w.kingdoms[rk].court.get(m).unwrap();
    assert!(kn.profession == super::tables::Profession::Marshal);
    assert_eq!(kn.xp, 4800);
    // запись учёта ушла, прежний владелец потерял провинцию
    assert!(w.rebels.index_of_army(id).is_none());
    assert!(!w.kingdoms[e].provinces.contains(&cap));
    // и держava жива
    assert!(w.alive(rk));
}

#[test]
fn famous_rebel_kingdom_pushes_new_slot_when_free_is_gone() {
    let t = t();
    let (mut w, e, cap, _) = england();
    w.set_army_map(real_map(&w));
    // свободные слоты заняты землёй — останется путь «новый конец массива»
    let free: Vec<usize> = (0..w.kingdoms.len())
        .filter(|&k| w.kingdoms[k].provinces.is_empty())
        .collect();
    assert!(!free.is_empty());
    let mut taken = Vec::new();
    for (i, &k) in free.iter().enumerate() {
        let p = w.kingdoms[e].provinces[i];
        taken.push(p);
        w.kingdoms[k].provinces.push(p);
        w.provinces[p as usize - 1].owner = Some(k);
    }
    let n0 = w.kingdoms.len();
    w.debug_rebels(t, cap);
    let id = w.rebels.armies[0].army.unwrap();
    w.rebels_gain_xp_for_army(t, id, 800);
    let bid = w
        .request_battle(t, BattleKind::TownAssault, cap, vec![id], vec![])
        .unwrap();
    let _ = w.finish_battle(t, bid, Side::Attacker, &[]);
    assert_eq!(w.kingdoms.len(), n0 + 1, "слот добавлен");
    assert_eq!(w.diplomacy.rulers.len(), n0 + 1);
    assert_eq!(w.ai.kingdoms.len(), n0 + 1);
    let rk = n0;
    assert_eq!(w.kingdoms[rk].key, w.province(cap).unwrap().key);
    assert_eq!(w.kingdoms[rk].provinces, vec![cap]);
    let _ = taken;
}

// ---------------------------------------------------------------------------------------------
// лоялисты
// ---------------------------------------------------------------------------------------------

#[test]
fn loyalists_nostalgia_x8_and_dismiss_on_return() {
    let t = t();
    let (mut w, e, cap, king) = england();
    w.set_army_map(real_map(&w));
    let f = kingdom(&w, "France");
    // Франция берёт все земли Англии: покровитель остаётся без земель → ×8
    let provs = w.kingdoms[e].provinces.clone();
    for &p in &provs {
        w.conquer(t, p, f).unwrap();
    }
    assert!(w.kingdoms[e].provinces.is_empty());
    // ностальгия −12, риск 16 (счастье −10, культура −1, лоялисты −5):
    // сила 12 × 16 / 20 = 9, ×8 = 72 → 9 отрядов
    for &p in &provs {
        w.provinces[p as usize - 1].mood.nostalgia.set(-12);
    }
    w.refresh(t);
    assert!(
        w.province(cap).unwrap().risk >= 10,
        "окно лоялистов в риске"
    );
    w.run_ticks(t, 1);
    let loyal: Vec<RebelArmy> = w
        .rebels
        .armies
        .iter()
        .filter(|a| a.loyalist && a.province == cap as u16)
        .cloned()
        .collect();
    assert_eq!(loyal.len(), 1, "лоялисты поднялись");
    let a = w.armies.get(loyal[0].army.unwrap()).cloned().unwrap();
    let tag = a.rebel.unwrap();
    assert_eq!(tag.against, f, "воюют против завоевателя");
    assert_eq!(tag.patron, Some(e), "за прежнего хозяина");
    assert_eq!(loyal[0].squads, 9, "сила 72 → 9 отрядов");
    assert_eq!(a.squads.len(), 9);
    // не враждебны покровителю (армия короля — прежнего хозяина)
    assert!(!w.hostile(&a, w.armies.get(king).unwrap()), "за хозяина");
    let p3 = w.kingdoms[f]
        .provinces
        .iter()
        .copied()
        .find(|&p| p != cap)
        .unwrap();
    let fk = w.kingdoms[f].court.king().unwrap();
    let fa = w.create_army(t, kt(), f, fk, p3).unwrap();
    assert!(
        w.hostile(&a, w.armies.get(fa).unwrap()),
        "против завоевателя"
    );
    // провинцию вернули — лоялисты исчезли
    w.conquer(t, cap, e).unwrap();
    assert!(
        w.rebels
            .armies
            .iter()
            .all(|x| !(x.loyalist && x.province == cap as u16))
    );
    assert!(
        w.armies
            .armies
            .values()
            .all(|x| !(x.province == cap && x.rebel.is_some_and(|r| r.loyalist)))
    );
}

#[test]
fn debug_loyalists_spawns_three() {
    let t = t();
    let (mut w, e, cap, _) = england();
    w.set_army_map(real_map(&w));
    let msg = w.debug_loyalists(t, cap);
    assert!(msg.contains("лоялисты"), "{msg}");
    assert_eq!(w.rebels.armies.len(), 1);
    let a = w.rebels.armies[0].clone();
    assert!(a.loyalist);
    assert_eq!(a.squads, 3);
    let m = w.armies.get(a.army.unwrap()).unwrap();
    let tag = m.rebel.unwrap();
    assert!(tag.loyalist);
    assert_eq!(tag.against, e);
    assert_eq!(tag.patron, Some(e));
    assert!(w.province(cap).unwrap().mood.loyalists_ms > 0);
    assert!(
        w.take_events()
            .iter()
            .any(|ev| matches!(ev, SimEvent::LoyalistsRose { .. }))
    );
}

// ---------------------------------------------------------------------------------------------
// грабёж зон и опыт за бой
// ---------------------------------------------------------------------------------------------

#[test]
fn rebel_plunders_zone_and_gains_xp() {
    let t = t();
    let (mut w, e, cap, king) = england();
    w.set_army_map(real_map(&w));
    // армия короля убрана: грабёж зоны без защитников (иначе она заступится)
    w.armies.armies.remove(&king);
    // своя провинция, достижимая по суше (бунтовщики проходимы везде, но мостов в Англии нет)
    let map = w.army_map();
    let p2 = w.kingdoms[e]
        .provinces
        .iter()
        .copied()
        .filter(|&p| p != cap)
        .find(|&p| map.land_path(cap, p, &|_| true).is_some())
        .expect("свой край по суше есть");
    for z in &mut w.provinces[p2 as usize - 1].zones {
        z.level = 3;
    }
    w.debug_rebels(t, cap);
    let id = w.rebels.armies[0].army.unwrap();
    let z = free_zone(&w, p2);
    w.order_army(t, id, Order::March, Some(Target::Zone(p2, z)))
        .unwrap();
    run_secs(&mut w, 900);
    // зона сожжена (уровень 1); за 15 минут бунтовщик успевает сжечь и ещё пару зон —
    // опыт: грабёж 50 + сожжение 50 за каждую (точные значения — в `rebel_battle_xp_by_kind`)
    let zp = &w.provinces[p2 as usize - 1].zones[z as usize];
    assert_eq!(zp.level, 1);
    assert_eq!(zp.growth, 0);
    let xp = w.rebels.experience_of(0);
    assert!(xp >= 100 && xp % 100 == 0, "{xp}");
    assert!(
        w.take_events()
            .iter()
            .any(|ev| matches!(ev, SimEvent::Army(super::army::ArmyEvent::ZonePlundered { province, .. }) if *province == p2))
    );
    let _ = e;
}

#[test]
fn rebel_battle_xp_by_kind() {
    let t = t();
    let (mut w, e, cap, _) = england();
    w.set_army_map(real_map(&w));
    w.debug_rebels(t, cap);
    let id = w.rebels.armies[0].army.unwrap();
    let xp = |w: &mut super::world::SimWorld, kind| {
        let bid = w.request_battle(t, kind, cap, vec![id], vec![]).unwrap();
        let _ = w.finish_battle(t, bid, Side::Attacker, &[]);
        w.rebels.experience_of(0)
    };
    // поле 100
    assert_eq!(xp(&mut w, BattleKind::OpenField), 100);
    // переправа 50
    assert_eq!(xp(&mut w, BattleKind::RiverCross), 150);
    // лагерь 100, крепость 100
    assert_eq!(xp(&mut w, BattleKind::CampAssault), 250);
    assert_eq!(xp(&mut w, BattleKind::FortifiedCampAssault), 350);
    // штурм 100 — но это уже TownAssault без гарнизона: город не взят (нет державы-атакующего)
    let before = xp(&mut w, BattleKind::TownAssault);
    assert_eq!(before, 450);
    // осада 100
    assert_eq!(xp(&mut w, BattleKind::Siege), 550);
    let _ = e;
}

// ---------------------------------------------------------------------------------------------
// Iron Fist (Q9) и звёздный бонус (Q18) в strike_chance
// ---------------------------------------------------------------------------------------------

#[test]
fn iron_fist_and_star_bonus_raise_strike_chance() {
    let t = t();
    let kt = kt();
    let (mut w, e, cap, king) = england();
    w.set_army_map(real_map(&w));
    w.debug_rebels(t, cap);
    let rid = w.rebels.armies[0].army.unwrap();
    // Железный кулак 3★ у короля
    let m = w.armies.get(king).unwrap().marshal.unwrap();
    w.kingdoms[e]
        .court
        .get_mut(m)
        .unwrap()
        .skills
        .push((Skill::IronFist, 3));
    w.refresh_battle_edges(kt);
    let bid = w
        .request_battle(t, BattleKind::OpenField, cap, vec![king], vec![rid])
        .unwrap();
    w.combat_step(t, bid);
    let b = w.armies.battles.get(&bid).cloned().unwrap();
    let f = w.combat.fights.get(&bid).cloned().unwrap();
    let gi = f
        .fighters
        .iter()
        .position(|x| x.src == Src::Guard(king) && x.state == super::battle::FState::Fighting)
        .unwrap();
    let ri = f
        .fighters
        .iter()
        .position(|x| x.src == Src::Squad(rid, 0) && x.state == super::battle::FState::Fighting)
        .unwrap();
    // Iron Fist: король бьёт мятежника (+50 %)
    let s = Strike {
        by: gi,
        at: ri,
        ranged: false,
        rank_pct: 100,
    };
    let with = w.strike_chance(t, &b, &f, &s, None);
    w.kingdoms[e].court.get_mut(m).unwrap().skills.clear();
    w.refresh_battle_edges(kt);
    let f2 = w.combat.fights.get(&bid).cloned().unwrap();
    let without = w.strike_chance(t, &b, &f2, &s, None);
    assert!(with > without, "{with} vs {without}");
    // ±2: два усечения подряд (шанс ×1.5, затем ночь ×0.9) могут дать 843 против 842
    assert!((with * 2 - without * 3).abs() <= 2, "{with} vs {without}");
    // звёздный бонус: мятежник 5★ бьёт короля (+50 %)
    w.armies.armies.get_mut(&rid).unwrap().attack_pct = 50;
    w.refresh_battle_edges(kt);
    let f3 = w.combat.fights.get(&bid).cloned().unwrap();
    let s2 = Strike {
        by: ri,
        at: gi,
        ranged: false,
        rank_pct: 100,
    };
    let with2 = w.strike_chance(t, &b, &f3, &s2, None);
    w.armies.armies.get_mut(&rid).unwrap().attack_pct = 0;
    w.refresh_battle_edges(kt);
    let f4 = w.combat.fights.get(&bid).cloned().unwrap();
    let without2 = w.strike_chance(t, &b, &f4, &s2, None);
    assert!(with2 > without2, "{with2} vs {without2}");
    // ±1: 42 ×1.5 = 63, ×0.9 → 56 (усечение), а 37 ×1.5 = 55 — расхождение в усечениях
    assert!((with2 * 2 - without2 * 3).abs() <= 1, "{with2} vs {without2}");
}

// ---------------------------------------------------------------------------------------------
// входы Q13: мятежи армий и вторжения
// ---------------------------------------------------------------------------------------------

#[test]
fn army_revolt_then_invasion_via_spies() {
    let t = t();
    let (mut w, e, cap, king) = england();
    w.set_army_map(real_map(&w));
    let f = kingdom(&w, "France");
    // Q13 «Бунт армий»: все армии Англии — мятежные, маршал-личина остаётся
    w.spies.army_revolts.push((e, f));
    w.rebel_spies_consumers(t);
    let a = w.armies.get(king).unwrap();
    assert!(a.owner.is_none());
    let tag = a.rebel.unwrap();
    assert_eq!((tag.against, tag.loyalist), (e, false));
    assert!(a.marshal.is_some(), "мятежный маршал");
    // Q13 «Вторжение»: мятежные армии идут в «самую ненавистную цель» державы-нанимателя
    let g = kingdom(&w, "Germany");
    w.spies.invasions.push((f, e, g));
    w.rebel_spies_consumers(t);
    let a = w.armies.get(king).unwrap();
    assert_eq!(a.rebel.unwrap().against, g, "цель заменила державу мятежа");
    assert!(a.is_marching());
    assert!(matches!(a.target, Some(Target::Siege(_))));
    // цель — провинция державы Germany
    let tp = match a.target.unwrap() {
        Target::Siege(p) => p,
        _ => unreachable!(),
    };
    assert_eq!(w.province(tp).unwrap().owner, Some(g));
    let _ = cap;
}

// ---------------------------------------------------------------------------------------------
// исчезновение, bsnorebels, legacy-пороги
// ---------------------------------------------------------------------------------------------

#[test]
fn local_rebels_disappear_on_checks() {
    let t = t();
    let (mut w, _e, cap, _) = england();
    w.set_army_map(real_map(&w));
    w.debug_rebels(t, cap);
    let id = w.rebels.armies[0].army.unwrap();
    // проверки навскидку: бросок исчезновения 50 % на каждую
    for _ in 0..30 {
        if w.rebels.armies.is_empty() {
            break;
        }
        w.rebels.next_check_ms[cap as usize - 1] = 0;
        w.run_ticks(t, 1);
    }
    assert!(w.rebels.armies.is_empty(), "исчезли за 30 проверок");
    assert!(w.armies.get(id).is_none(), "и армия на карте");
}

#[test]
fn bsnorebels_and_legacy_triggers() {
    let t = t();
    // bsnorebels: бунтов нет даже при риске 60
    let (mut w, e, _, _) = england();
    w.config.rebels.disabled = true;
    for &p in &w.kingdoms[e].provinces.clone() {
        w.provinces[p as usize - 1].mood.plunder.set(-60);
    }
    w.refresh(t);
    w.run_ticks(t, 3 * 3_600_000 / w.clock.tick_ms);
    assert!(w.rebels.armies.is_empty(), "bsnorebels");
    // legacy: настроение ≤ RIRebelOwnHap (−7) — бунт и при неудаче броска (5 из 8, лимит державы)
    let (mut w, e, _, _) = england();
    for &p in &w.kingdoms[e].provinces.clone() {
        w.provinces[p as usize - 1].mood.plunder.set(-50);
    }
    w.refresh(t);
    for &p in &w.kingdoms[e].provinces.clone() {
        w.rebels.next_check_ms[p as usize - 1] = 0;
    }
    w.run_ticks(t, 1);
    assert_eq!(w.rebels.in_kingdom(e), 5, "пять армий на королевство");
    assert!(w.rebels.in_kingdom(e) <= t.rebels.max_rebels_per_kingdom);
}

// ---------------------------------------------------------------------------------------------
// «отлучённого бить без штрафа» (Q12/Q18)
// ---------------------------------------------------------------------------------------------

#[test]
fn war_against_excommunicated_costs_no_excom() {
    let t = t();
    let (mut w, e, _, _) = england();
    let g = kingdom(&w, "Germany");
    let f = kingdom(&w, "France");
    w.kingdoms[g].religion = ReligionState::CatholicExcommunicated;
    let s0 = w.excom_score_of(t, e);
    // война с отлучённым — без штрафа
    w.declare_war(t, e, g);
    assert_eq!(w.excom_score_of(t, e), s0);
    // война с католиком — штраф `cexStartedWarsMul`
    w.declare_war(t, e, f);
    let s2 = w.excom_score_of(t, e);
    let rt = super::religion::RelTables::from_sim(t);
    assert_eq!(s2, s0 + rt.cex_wars_mul);
    assert!(s2 < s0);
}

// ---------------------------------------------------------------------------------------------
// сохранение
// ---------------------------------------------------------------------------------------------

#[test]
fn save_load_keeps_rebels_and_links() {
    let t = t();
    let (mut w, e, cap, _) = england();
    w.set_army_map(real_map(&w));
    w.debug_rebels(t, cap);
    let id = w.rebels.armies[0].army.unwrap();
    w.rebels_gain_xp_for_army(t, id, 800);
    w.run_ticks(t, 1); // мысли бунтовщиков
    let json = SaveGame::capture(&w, "мятеж", false).to_json();
    let back = SaveGame::from_json(&json).expect("загрузка");
    let back = &back.world;
    assert_eq!(back.rebels.armies.len(), 1);
    assert_eq!(back.rebels.experience_of(0), 800);
    assert!(back.rebels.armies[0].famous);
    assert_eq!(back.rebels.elite_stars[0], 1);
    assert_eq!(back.rebels.armies[0].army, Some(id));
    assert!(back.armies.get(id).is_some_and(|a| a.rebel.unwrap().famous));
    assert!(!back.rebels.think_ms.is_empty());
    assert_eq!(back.rebels.loyal_next_ms.len(), back.provinces.len());
    let _ = e;
}

#[test]
fn rebels_are_deterministic() {
    let t = t();
    let run = || {
        let (mut w, e, _, _) = england();
        w.set_army_map(real_map(&w));
        for &p in &w.kingdoms[e].provinces.clone() {
            w.provinces[p as usize - 1].mood.plunder.set(-60);
        }
        w.refresh(t);
        w.run_ticks(t, 3_600_000 / w.clock.tick_ms);
        let rows: Vec<(u16, usize, u32, bool, bool)> = w
            .rebels
            .armies
            .iter()
            .map(|a| (a.province, a.kingdom, a.squads, a.loyalist, a.famous))
            .collect();
        (rows, w.rebels.experience.clone(), w.armies.armies.len())
    };
    let a = run();
    let b = run();
    assert_eq!(a, b, "одно зерно — одни бунтовщики");
}
