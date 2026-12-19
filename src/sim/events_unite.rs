//! 16 «воссоединений» `Quests/unite_*.ini` (`CQEUniteRegion`, тип 13 — единственный, что 1.05
//! запускает сам: `probability = 1000`, «чтобы и ИИ объединял державы»).
//!
//! Условия (`[info]` + `[conditions]`): эпоха кампании (`periods`), держава из `calc_for_kingdoms`,
//! владение всеми `has_realms`, вера `religion_is`, и никого из `kingdoms_not_exist` на карте (сама
//! держава-кандидат в этом списке не считается: у Шотландии `calc_for = Highlands, Lothian` и
//! `kingdoms_not_exist = Highlands, Lothian`). Награда (`[answer_1]`): новое имя, тип державы и титулы,
//! золото, благочестие, книги, Сила, провинции `join_realms`, флаг и цвет политкарты, отношения и войны
//! `[relation_N]`. Игрок решает в свитке (принять / оставить прежнее имя), ИИ соглашается сразу, а игроку
//! приходит свиток «воссоединение состоялось» (`title_info` / `msg_info`).
//!
//! Флаги: `UNITE_RELIGION_INFO` (`religion_is` из `[info]` — тоже условие), `UNITE_UNKNOWN_REALM`
//! (провинции нет на карте — `Saragossa` в `unite_spain.ini` при `Saragosa` в `realms.ini` — условие не
//! выполнимо, как и в данных), `UNITE_JOIN_PLAYER` (`join_realms` не отнимает провинций у игрока),
//! `UNITE_REOFFER` (отказ — снова через 30 мин), `UNITE_ONCE` (каждое — один раз за партию).

use super::events::{
    ActiveEvent, ChoiceResult, EventEngine, EventError, EventKind, EventTables, JournalWhat,
    KingdomRename, UNITE_REOFFER_MS, UniteDef,
};
use super::events_quests::{add_power, alive, faith};
use super::events_rel::Pact;
use super::tables::SimTables;
use super::world::SimWorld;

impl EventEngine {
    /// Выполнены ли условия воссоединения `def` для державы `k` (без учёта «уже было»).
    pub fn unite_ready(&self, def: &UniteDef, w: &SimWorld, k: usize) -> bool {
        if !def.periods.contains(&w.period) || !alive(w, k) {
            return false;
        }
        if !def.religion.is_empty() && !def.religion.contains(&faith(w, k)) {
            return false;
        }
        for r in &def.has_realms {
            match w.province_by_key(r) {
                Some(p) if p.owner == Some(k) => {}
                _ => return false,
            }
        }
        let own_key = &w.kingdoms[k].key;
        for name in &def.kingdoms_not_exist {
            if name.eq_ignore_ascii_case(own_key)
                || name.eq_ignore_ascii_case(self.display_key(w, k))
            {
                continue;
            }
            if self
                .find_kingdom(w, name)
                .is_some_and(|j| j != k && alive(w, j))
            {
                return false;
            }
        }
        true
    }

    /// Все готовые сейчас пары (индекс `unite`, держава), в порядке файлов и `calc_for_kingdoms`.
    pub fn unite_candidates(
        &self,
        et: &EventTables,
        w: &SimWorld,
        now: u64,
    ) -> Vec<(usize, usize)> {
        let mut res = Vec::new();
        for (ui, def) in et.unite.iter().enumerate() {
            if self.unite_done.contains(&def.key)
                || self.unite_declined.get(&def.key).is_some_and(|&t| now < t)
                || self
                    .active
                    .iter()
                    .any(|e| e.unite == Some(ui) && e.kind == EventKind::UniteRegion)
            {
                continue;
            }
            for name in &def.calc_for {
                if let Some(k) = self.find_kingdom(w, name)
                    && self.unite_ready(def, w, k)
                {
                    res.push((ui, k));
                    break;
                }
            }
        }
        res
    }

    pub(super) fn prepare_unite(
        &mut self,
        _t: &SimTables,
        et: &EventTables,
        w: &SimWorld,
        at: u64,
    ) -> Option<ActiveEvent> {
        let &(ui, k) = self.unite_candidates(et, w, at).first()?;
        let def = &et.unite[ui];
        let mut ev = ActiveEvent::blank(EventKind::UniteRegion, k, at);
        ev.unite = Some(ui);
        ev.other = Some(k);
        // прежнее имя для свитка (`<KINGDOM>`): после воссоединения `display_key` уже новое
        ev.names = vec![self.display_key(w, k).to_owned()];
        ev.gold = def.add_gold;
        ev.piety = def.add_piety;
        ev.realms = def
            .join_realms
            .iter()
            .filter_map(|r| w.province_by_key(r).map(|p| p.id as u16))
            .collect();
        Some(ev)
    }

    /// Кнопка свитка воссоединения у игрока: 0 — принять, 1 — оставить прежнее имя.
    pub(super) fn choose_unite(
        &mut self,
        t: &SimTables,
        et: &EventTables,
        w: &mut SimWorld,
        pos: usize,
        button: u8,
        now: u64,
    ) -> Result<ChoiceResult, EventError> {
        if button > 1 {
            return Err(EventError::BadButton);
        }
        // условия — до того, как свиток уйдёт: отказ ядра оставляет событие на месте
        if button == 0 && !self.unite_still_ready(et, w, &self.active[pos]) {
            return Err(EventError::Disabled(
                "условия воссоединения больше не выполнены",
            ));
        }
        let ev = self.active.remove(pos);
        if button == 0 {
            self.apply_unite(t, et, w, &ev, now);
        } else if let Some(u) = ev.unite {
            self.unite_declined
                .insert(et.unite[u].key.clone(), now + UNITE_REOFFER_MS);
        }
        Ok(ChoiceResult::Done)
    }

    /// Держава, которая воссоединяется: у свитка игрока — он сам, у отладочного — кандидат `other`.
    pub fn unifier(ev: &ActiveEvent) -> usize {
        ev.other.unwrap_or(ev.kingdom)
    }

    /// Можно ли ещё принять воссоединение `ev` (отладочное — всегда).
    pub fn unite_still_ready(&self, et: &EventTables, w: &SimWorld, ev: &ActiveEvent) -> bool {
        ev.debug
            || ev
                .unite
                .is_some_and(|u| self.unite_ready(&et.unite[u], w, Self::unifier(ev)))
    }

    /// Награда `[answer_1]`.
    pub(super) fn apply_unite(
        &mut self,
        t: &SimTables,
        et: &EventTables,
        w: &mut SimWorld,
        ev: &ActiveEvent,
        now: u64,
    ) {
        let Some(ui) = ev.unite else { return };
        let def = &et.unite[ui];
        let k = Self::unifier(ev);
        if let Some(name) = &def.rename {
            let prev = self.renames.get(&k).cloned();
            self.renames.insert(
                k,
                KingdomRename {
                    name: name.clone(),
                    kingdom_type: def
                        .rename_type
                        .clone()
                        .or_else(|| prev.as_ref().and_then(|r| r.kingdom_type.clone())),
                    king_title: def.rename_king_title.clone(),
                    queen_title: def.rename_queen_title.clone(),
                    king_name: def.rename_king.clone(),
                    flag: def.flag.or_else(|| prev.as_ref().and_then(|r| r.flag)),
                    politcolor: def
                        .politcolor
                        .or_else(|| prev.as_ref().and_then(|r| r.politcolor)),
                    unite: def.key.clone(),
                },
            );
        }
        {
            let tr = &mut w.kingdoms[k].treasury;
            tr.gold += def.add_gold;
            tr.add_piety(def.add_piety);
            tr.add_books(def.add_books);
        }
        if def.add_power != 0 {
            add_power(t, w, k, def.add_power);
        }
        let player = w.player;
        for r in &def.join_realms {
            let Some(p) = w.province_by_key(r) else {
                continue;
            };
            let (id, owner) = (p.id, p.owner);
            if owner == Some(k) || (owner.is_some() && owner == player) {
                continue;
            }
            let _ = w.conquer(t, id, k);
        }
        for rel in &def.relations {
            let Some(o) = self.find_kingdom(w, &rel.with) else {
                continue;
            };
            if o == k {
                continue;
            }
            w.diplomacy.relations.add(k, o, rel.delta);
            match rel.stance {
                0 => self.peace(t, w, k, o),
                1 => self.war(t, w, k, o),
                2 => w.diplomacy.relations.set_pact(k, o, Some(Pact::NonAggression)),
                4 => w.diplomacy.relations.set_pact(k, o, Some(Pact::Alliance)),
                _ => {}
            }
        }
        self.unite_done.insert(def.key.clone());
        self.log(now, ev, JournalWhat::United);
        w.refresh(t);
    }
}
