//! ИИ-дипломатия держав между собой (Q11): минимальная, но настоящая — торговля, пакты, союзы, войны и
//! мир по отношениям, соотношению сил и характеру правителя. Полный ИИ королевств (оценка провинций,
//! армии, вторжения) — Q21.
//!
//! **Ход.** Каждый такт ходят `AI_PER_TICK` держав по кругу (≈ раз в минуту игрового времени на державу при
//! 50 державах). Держава выбирает одного собеседника (сосед, враг или союзник) и пробует одно действие —
//! по лестнице снизу вверх. Шансы действий — `ClaimAI*Chance` (`econst` = `claim.in2 ai_claims`: война 100,
//! мир 80, пакт 65, союз 50), делённые на `AI_DAMP` (`AI_CHANCES`: в данных это шансы претензий, ремейк
//! берёт их как готовность ИИ к шагу); адресат решает по [`SimWorld::dipl_verdict`]. Игроку ИИ шлёт
//! предложения в очередь ответа. Всё детерминировано зерном мира и номером хода.

use super::diplomacy::*;
use super::rng::{SimRng, Stream};
use super::tables::SimTables;
use super::world::SimWorld;

/// Держав за такт.
pub const AI_PER_TICK: usize = 4;
/// Делитель шансов `ClaimAI*Chance` (`AI_DAMP`).
pub const AI_DAMP: i64 = 2;
/// Война: желание в % делится ещё на столько (`AI_WAR`).
pub const AI_WAR_DAMP: i64 = 8;

impl SimWorld {
    pub(crate) fn diplomacy_ai(&mut self, t: &SimTables, dt: &DiplTables) {
        let n = self.kingdoms.len();
        if n == 0 {
            return;
        }
        for _ in 0..AI_PER_TICK.min(n) {
            let a = self.diplomacy.ai_cursor % n;
            self.diplomacy.ai_cursor = (a + 1) % n;
            if self.player == Some(a) || !self.alive(a) || self.is_vassal(a) {
                continue;
            }
            self.diplomacy.ai_turns += 1;
            let mut rng = SimRng::stream(
                self.seed,
                Stream::Diplomacy,
                self.diplomacy.ai_turns << 8 | 1,
            );
            self.ai_turn(t, dt, a, &mut rng);
        }
    }

    /// Ход державы `a`.
    fn ai_turn(&mut self, t: &SimTables, dt: &DiplTables, a: usize, rng: &mut SimRng) {
        let mut cands = self.neighbours(a);
        for o in self.enemies_of(a).into_iter().chain(self.allies_of(a)) {
            if !cands.contains(&o) {
                cands.push(o);
            }
        }
        cands.retain(|&o| self.alive(o) && (!self.is_vassal(o) || self.player == Some(o)));
        if cands.is_empty() {
            return;
        }
        let b = cands[rng.below(cands.len() as u64) as usize];
        let roll = rng.below(100) as i64;
        let sc = self.diplomacy.ruler(a).scales();
        let rel = self.relation(a, b) as i64;
        if self.at_war(a, b) {
            // мир: шанс `ClaimAIPeaceChance`, у миролюбивых выше
            let chance = dt.claim_ai[1] * (50 + sc.pacifism) / 100 / AI_DAMP;
            if roll < chance {
                let terms = if self.strength_ratio(dt, a, b) < 70 {
                    PeaceTerms::Give(Gift::Gold(1))
                } else {
                    PeaceTerms::White
                };
                let p = Proposal::Peace(terms);
                if self.dipl_check(t, a, b, &p).is_ok() {
                    let _ = self.propose(t, a, b, p);
                } else {
                    let _ = self.propose(t, a, b, Proposal::Peace(PeaceTerms::White));
                }
            }
            return;
        }
        // война: вражда, перевес сил, жажда земель; не с родней, не по пакту, не в долгий мир
        let ratio = self.strength_ratio(dt, a, b);
        let now = self.tick_time_ms();
        let war_ok = !self.has_nap(a, b)
            && !self.kin(a, b)
            && self.diplomacy.truce_left_ms(a, b, now).is_none()
            && ratio >= 100 + sc.pacifism;
        if war_ok {
            let desire = (-rel / 10 + (sc.expansionism - 50) + (ratio - 100) / 4).max(0);
            let chance = desire * dt.claim_ai[0] / 100 / AI_WAR_DAMP;
            if roll < chance {
                let _ = self.dipl_declare_war(t, a, b);
                return;
            }
        }
        // лестница договоров
        let step = if !self.has_trade(a, b) {
            (rel >= -100).then_some((Proposal::Trade, dt.claim_ai[1]))
        } else if !self.has_nap(a, b) {
            (rel >= 0).then_some((Proposal::NonAggression, dt.claim_ai[2]))
        } else if !self.allied(a, b) {
            (rel >= agree::ALLIANCE_BASE / 2).then_some((Proposal::Alliance, dt.claim_ai[3]))
        } else {
            None
        };
        if let Some((p, chance)) = step {
            if roll < chance / AI_DAMP && self.dipl_check(t, a, b, &p).is_ok() {
                let _ = self.propose(t, a, b, p);
            }
            return;
        }
        // союзники уже: дар слабого сильному, чтобы держать дружбу (`AI_GIFTS`)
        if ratio < 70 && sc.greed < 50 && roll < 10 {
            let p = Proposal::Gift(Gift::Gold(0));
            if self.dipl_check(t, a, b, &p).is_ok() {
                let _ = self.propose(t, a, b, p);
            }
        }
    }
}
