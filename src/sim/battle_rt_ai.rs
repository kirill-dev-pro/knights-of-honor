//! ИИ боя — «RAKIA» оригинала (спека §10): раз в секунду строит задачи стороны, раздаёт по ним отряды и ведёт
//! остальных за своими.

use super::super::battle_nav::{Castle, PieceKind, castle};
use super::*;

/// Столько цель, выглянувшая из-за чужого строя, ещё не годна ([`RtBattle::screen`]).
const SHUT_MS: u64 = 5000;

/// Отряд врага на карте силы (`x:6a91b0`): блок, квадрат дальности в блоках, сила.
struct Foe {
    squad: usize,
    x: i64,
    y: i64,
    reach: i64,
    force: i64,
    tower: bool,
}

impl Foe {
    /// Доля силы в блоке, % (`x:6a8f00`): целиком в пределах дальности, дальше убывает с квадратом расстояния до
    /// [`FORCE_FADE`] блоков; у башни за дальностью — ничего.
    fn share(&self, x: i64, y: i64) -> i64 {
        let d = (self.x - x).pow(2) + (self.y - y).pow(2);
        let fade = FORCE_FADE * FORCE_FADE;
        match d {
            _ if d == 0 || d <= self.reach => 100,
            _ if d < fade && !self.tower => (self.reach - d) * 100 / (fade - self.reach) + 100,
            _ => 0,
        }
    }
}

/// Вид задачи (`x:867b0c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Task {
    /// Вражеский отряд.
    Squad(usize),
    /// Ворота: рубить их или встать за ними.
    Gate(P),
    /// Пустая башня рядом с врагом.
    Tower(P),
    /// Верх лестницы.
    Ladders(P),
    /// Пролом.
    Breach(P),
}

/// Строка таблицы `x:867b28`: сколько задач вида брать (0 — все), всего отрядов (0 — сколько есть), ближних,
/// стрелковых, и скольких задача забирает насовсем: первых `first` любых и первых `keep` своего вида —
/// остальных может перехватить следующая.
struct Quota {
    tasks: usize,
    total: usize,
    men: [usize; 2],
    first: usize,
    keep: [usize; 2],
}

impl Task {
    fn quota(self, side: Side, marshal: bool) -> Quota {
        let (tasks, total, men, first, keep) = match (self, side) {
            // на маршала — ударный кулак: своих никому не отдаёт
            (Task::Squad(_), _) if marshal => (0, 0, [5, 3], 10, [1, 1]),
            (Task::Squad(_), _) => (0, 3, [3, 3], 1, [1, 1]),
            (Task::Gate(_), Side::Defender) => (2, 5, [5, 1], 2, [1, 1]),
            (Task::Gate(_), Side::Attacker) => (1, 6, [4, 3], 2, [2, 1]),
            // оборона на башни отрядов не шлёт
            (Task::Tower(_), Side::Defender) => (5, 1, [0, 1], 1, [1, 1]),
            (Task::Tower(_), Side::Attacker) => (5, 1, [1, 1], 1, [1, 1]),
            (Task::Ladders(_) | Task::Breach(_), _) => (0, 4, [4, 4], 1, [1, 1]),
        };
        Quota {
            tasks,
            total,
            men,
            first,
            keep,
        }
    }

    fn kind(self) -> usize {
        match self {
            Task::Squad(_) => 0,
            Task::Gate(_) => 1,
            Task::Tower(_) => 2,
            Task::Ladders(_) => 3,
            Task::Breach(_) => 4,
        }
    }
}

/// Кандидат на задачу.
struct Cand {
    i: usize,
    /// Пойдёт стрелять, а не рубить.
    shoots: bool,
    /// Маршал — 2, приказ Regroup — 1: таких берут последними.
    last: u8,
    /// Уже взят задачей с этим номером.
    held: Option<usize>,
    /// Делал то же на прошлом круге.
    was: bool,
    /// Квадрат расстояния между серединами, px².
    d2: i64,
}

/// Кучка — отряды армии вокруг первого, px.
const BUNCH: i64 = 500 * PX;
/// Радиус клетки опасности, px: сколько врагов вокруг места.
const DANGER: i64 = 500 * PX;
/// Перевес (`x:5768e0`: во сколько раз больше, −100), с которым город идёт на вылазку и с которым осаждающие
/// загоняют его назад, % (`x:6a9bd0`).
const SALLY: i64 = 24;
/// Как близко к лестничникам собирается пехота.
const GATHER: i64 = 300 * PX;
/// Блок грубой сетки путей и сетки сил, px (`x:641fa0`, `572290`).
const BLOCK: i64 = 256;
/// За сколько блоков сила отряда сходит на нет (`x:867b08`).
const FORCE_FADE: i64 = 6;

impl RtBattle {
    pub(super) fn ai(&mut self, env: &RtEnv, now: u64) {
        self.sally_think();
        for side in [Side::Attacker, Side::Defender] {
            self.ai_side(env, side, now);
        }
    }

    /// Вылазка: перевес города больше [`SALLY`] — выходят, перевес осаждающих больше него — назад.
    fn sally_think(&mut self) {
        if self.wall.is_none() {
            self.sally = false;
            return;
        }
        let men = |side: Side| -> i64 {
            let s = self.squads.iter();
            s.filter(|s| s.side == side && s.status.active() && !s.engine && !s.tower)
                .map(|s| s.alive as i64)
                .sum()
        };
        let (a, d) = (men(Side::Attacker), men(Side::Defender));
        if d * 100 > a * (100 + SALLY) {
            self.sally = true;
        } else if a * 100 > d * (100 + SALLY) {
            self.sally = false;
        }
    }

    /// Отряд в городе или на его стене.
    pub fn in_castle(&self, i: usize) -> bool {
        let s = &self.squads[i];
        self.wall.is_some() && (s.up || self.ground().is_some_and(|n| n.inside(s.pos)))
    }

    /// Врагов стороны `side` в клетке вокруг `p`, бойцов.
    fn danger(&self, side: Side, p: P) -> i64 {
        let s = self.squads.iter();
        s.filter(|s| s.side != side && s.targetable() && s.pos.dist(p) <= DANGER)
            .map(|s| s.alive as i64)
            .sum()
    }

    /// Враг закрыт своими со всех четырёх сторон (`x:6aa640`).
    fn boxed(&self, j: usize) -> bool {
        let t = &self.squads[j];
        let mut sides = [false; 4];
        for (k, s) in self.squads.iter().enumerate() {
            if k != j && s.side == t.side && s.targetable() && s.pos.dist(t.pos) < 400 * PX {
                sides[quarter(s.pos - t.pos, t.face) as usize] = true;
            }
        }
        sides == [true; 4]
    }

    /// Задачи стороны по важности (`x:6abc60`, порядок `x:6aa2e0`, годность `x:6aa640`).
    fn tasks(&self, side: Side, mine: &[usize], machines: bool) -> Vec<Task> {
        // маршал, отряды, места, лестницы нападающих, проломы; дальше — где врагов больше, где ближе свои.
        // Для отрядов расстояние у оригинала выходит нулём (`x:6aacf0` берёт меньшее из двух сторон, а чужая
        // пуста): первыми идут стоящие с маршалом, потом бьющие нашего маршала, дальше — порядок армии
        let heads = self.heads(side);
        let mut out: Vec<((u8, i64, i64), Task)> = Vec::new();
        let near = |p: P| {
            let d = mine.iter().map(|&i| self.squads[i].pos.dist(p));
            d.min().unwrap_or(0)
        };
        for (j, s) in self.squads.iter().enumerate() {
            if s.side == side || !s.targetable() || s.status == Status::Fleeing || s.engine {
                continue;
            }
            if self.boxed(j) {
                continue;
            }
            let with = !heads[j].is_some_and(|h| self.squads[h].guard);
            let hunts = !s.enemy.is_some_and(|e| self.squads[e as usize].guard);
            let key = (!s.guard as u8, with as i64 * 2 + hunts as i64, 0);
            out.push((key, Task::Squad(j)));
        }
        if let (Some(w), Some(c)) = (&self.wall, castle(&self.map)) {
            self.castle_tasks(side, machines, w, c, |rank, p, t| {
                let threat = match side {
                    Side::Defender => -self.danger(side, p),
                    Side::Attacker => 0,
                };
                out.push(((rank, threat, near(p)), t));
            });
        }
        out.sort_by_key(|&(k, t)| (k, t.kind()));
        out.into_iter().map(|(_, t)| t).collect()
    }

    /// Кучки врага стороны `side` (`x:6aacf0`): отряд — за первым своей армии ближе [`BUNCH`], счёт с маршала.
    fn heads(&self, side: Side) -> Vec<Option<usize>> {
        let mut out = vec![None; self.squads.len()];
        let mut ids: Vec<usize> = (0..self.squads.len())
            .filter(|&j| self.squads[j].side != side && self.squads[j].targetable())
            .collect();
        ids.sort_by_key(|&j| !self.squads[j].guard);
        let mut heads: Vec<usize> = Vec::new();
        for j in ids {
            let s = &self.squads[j];
            let near = heads.iter().copied().find(|&h| {
                let h = &self.squads[h];
                h.army == s.army && h.pos.dist(s.pos) <= BUNCH
            });
            out[j] = near.or_else(|| {
                heads.push(j);
                Some(j)
            });
        }
        out
    }

    /// Насколько отряду `i` выгоден бой с `j`: свой удар минус ответный, по бегущему — вдвое (`x:68d310`).
    /// `None` — ударить нечем.
    fn duel(&self, bt: &BattleTables, i: usize, j: usize, shoots: bool) -> Option<i64> {
        let hit = |a: usize, b: usize, far: bool| {
            let (x, y) = (&self.squads[a], &self.squads[b]);
            let eff = if far { &bt.eff_ranged } else { &bt.eff_melee };
            let c = level_chance(eff[x.unit as usize][y.unit as usize], x.level, y.level);
            let flees = matches!(y.status, Status::Fleeing | Status::Retreating);
            if flees { c * 2 } else { c }
        };
        let own = hit(i, j, shoots);
        let back = shoots && bt.rt(self.squads[j].unit).ranged;
        (own > 0).then(|| own - hit(j, i, back))
    }

    /// Годится ли на врага `j` отряд `n` больше, чем `o` (`x:6923e0`).
    fn fitter(&self, bt: &BattleTables, j: usize, o: &Cand, n: &Cand) -> bool {
        let (so, sn) = (&self.squads[o.i], &self.squads[n.i]);
        if so.guard != sn.guard {
            return so.guard;
        }
        if o.shoots != n.shoots {
            return !n.shoots || n.d2 >= 200 * 200;
        }
        let e = Some(j as u16);
        let rush = |s: &RtSquad| s.gait == GAIT_CHARGE && s.enemy == e;
        if rush(so) != rush(sn) {
            return rush(sn);
        }
        let (a, b) = (o.d2, n.d2);
        if (a - b).abs() > 1_000_000 {
            return b < a;
        }
        let duel = |c: &Cand| self.duel(bt, c.i, j, c.shoots).unwrap_or(0);
        let rank = |c: &Cand, s: &RtSquad| (duel(c), s.enemy == e, s.morale, s.stamina / 100);
        match rank(n, sn).cmp(&rank(o, so)) {
            std::cmp::Ordering::Equal => b < a,
            x => x == std::cmp::Ordering::Greater,
        }
    }

    /// Встаёт ли `n` в очередь за задачей раньше `o` (`x:6a8280`): маршал и Regroup — последними, ничьи —
    /// раньше взятых, прежние — раньше новых; дальше на отряд — [`Self::fitter`], на место — кто ближе.
    fn sooner(&self, bt: &BattleTables, t: Task, o: &Cand, n: &Cand) -> bool {
        if o.last != n.last {
            return n.last < o.last;
        }
        // взятый задачей поважнее пусть при ней и остаётся
        match (o.held, n.held) {
            (None, Some(_)) => return false,
            (Some(_), None) => return true,
            (a, b) if a != b => return b > a,
            _ => {}
        }
        if o.was != n.was {
            return n.was;
        }
        match t {
            Task::Squad(j) => self.fitter(bt, j, o, n),
            _ => n.d2 < o.d2,
        }
    }

    fn castle_tasks(
        &self,
        side: Side,
        machines: bool,
        w: &Wall,
        c: &Castle,
        mut put: impl FnMut(u8, P, Task),
    ) {
        let attack = side == Side::Attacker;
        let gate = |off: i64| w.gate + w.gate_out.along(off * PX);
        if attack {
            // рубить ворота — когда машин не осталось и ничего не пробито
            if !machines && !w.broken() {
                put(2, w.gate, Task::Gate(gate(150)));
            }
            if w.broken() || w.scaled() {
                let high = |k| matches!(k, PieceKind::RoundTower | PieceKind::Tower);
                for p in c.pieces.iter().filter(|p| high(p.kind)) {
                    let standing = self.ground().is_some_and(|n| n.deck(p.pos));
                    if standing && self.danger(side, p.pos) > 0 {
                        put(2, p.pos, Task::Tower(p.pos));
                    }
                }
            }
        } else if !w.broken() && self.danger(side, w.gate) > 0 {
            put(2, w.gate, Task::Gate(gate(-200)));
        }
        for o in &w.openings {
            match o.kind {
                OpeningKind::Ladder => put(3, o.pos, Task::Ladders(o.pos)),
                _ if attack => put(4, o.pos, Task::Breach(o.pos)),
                _ if self.danger(side, o.pos) > 0 => {
                    let back = o.out.along(-200 * PX);
                    put(4, o.pos, Task::Breach(o.pos + back));
                }
                _ => {}
            }
        }
    }

    /// Возьмётся ли отряд `i` за задачу (`x:6a7e80`).
    fn takes(&self, u: &RtUnit, i: usize, t: Task, shoots: bool, assigned: usize) -> bool {
        let s = &self.squads[i];
        // свой маршал и Regroup идут, лишь пока назначено не больше двух отрядов; маршал города — только на
        // отряды
        if (s.guard || s.regroup) && assigned > 2 {
            return false;
        }
        let city = self.wall.is_some();
        if s.guard && city && s.side == Side::Defender && !matches!(t, Task::Squad(_)) {
            return false;
        }
        // натиск цели не меняет
        if s.gait == GAIT_CHARGE
            && let Some(e) = s.enemy.map(|e| e as usize)
            && t != Task::Squad(e)
            && self.squads[e].targetable()
        {
            return false;
        }
        let attack = s.side == Side::Attacker;
        // путь в город есть: пролом, пешим — и лестницы
        let open = self
            .wall
            .as_ref()
            .is_none_or(|w| w.broken() || w.scaled() && !u.mounted);
        match t {
            Task::Squad(j) => {
                let e = &self.squads[j];
                if e.up && u.mounted && !shoots {
                    return false;
                }
                if city && (!shoots || !e.up) {
                    let (me, foe) = (self.in_castle(i), self.in_castle(j));
                    let shut = if attack { !open } else { !self.sally };
                    // стена между ними: нападающий — снаружи, защитник — внутри
                    if me != foe && foe == attack && shut {
                        return false;
                    }
                }
                // город и лагерь сами далеко не ходят
                // с плота на берег идут всегда
                let afloat = self.in_water(s.pos);
                let holds = self.defends == Some(s.side) && !self.sally && !afloat;
                let far = holds && self.gap(i, j) > u.max_range.max(500) * PX && !city;
                !far && s.screens.iter().all(|x| x.0 != j as u16)
            }
            Task::Gate(_) => !attack || !u.ranged && !u.siege,
            Task::Tower(_) => !u.mounted && (!attack || open),
            Task::Ladders(_) => !u.mounted && (!attack || open && !self.in_castle(i)),
            Task::Breach(_) => true,
        }
    }

    fn ai_side(&mut self, env: &RtEnv, side: Side, now: u64) {
        let bt = env.bt;
        let mine: Vec<usize> = (0..self.squads.len())
            .filter(|&i| {
                let s = &self.squads[i];
                s.side == side && !s.player && !s.tower && s.alive > 0 && s.status.active()
            })
            .filter(|&i| {
                self.squads[i].status != Status::Retreating && !bt.rt(self.squads[i].unit).siege
            })
            .collect();
        if mine.is_empty() {
            return;
        }
        for &i in &mine {
            self.screen(i, now);
        }
        let machines = self
            .squads
            .iter()
            .any(|s| s.side == side && s.engine && s.alive > 0 && s.status.active())
            || self
                .wall
                .as_ref()
                .is_some_and(|w| !w.ladders.is_empty() && !w.scaled());
        // раздача (`x:6a8470`): задача набирает отряды до квоты — сперва ничьих, потом прежних своих, потом
        // ближних. Первые ([`Quota`]) уходят из общего списка, остальные — запас: их может забрать следующая задача
        // очередь зависит от порядка просмотра: у оригинала это порядок армии (`x:6ab210`)
        let mut pool: Vec<usize> = mine.clone();
        let mut task: Vec<Option<Task>> = vec![None; self.squads.len()];
        let mut assigned = 0;
        let slung = self.calm == 0 || self.tick >= UNSLUNG_TICKS;
        let mut seen = [0usize; 5];
        let mut held: Vec<Option<usize>> = vec![None; self.squads.len()];
        let mut lists: Vec<usize> = Vec::new();
        for (k, t) in self.tasks(side, &mine, machines).into_iter().enumerate() {
            let marshal = matches!(t, Task::Squad(j) if self.squads[j].guard);
            let q = t.quota(side, marshal);
            let rank = &mut seen[t.kind()];
            *rank += 1;
            if q.tasks > 0 && *rank > q.tasks {
                lists.push(0);
                continue;
            }
            let melee = matches!(t, Task::Tower(_) | Task::Gate(_));
            let shoots = |i: usize| {
                bt.rt(self.squads[i].unit).ranged && self.squads[i].arrows > 0 && !melee && slung
            };
            let mut can: Vec<Cand> = Vec::new();
            for &i in &pool {
                let u = bt.rt(self.squads[i].unit);
                let far = shoots(i);
                if !self.takes(u, i, t, far, assigned) {
                    continue;
                }
                let s = &self.squads[i];
                let (was, to) = match t {
                    Task::Squad(j) => {
                        if self.duel(bt, i, j, far).is_none() {
                            continue;
                        }
                        (s.duty == Some(j as u16), self.squads[j].pos)
                    }
                    Task::Gate(p) | Task::Tower(p) | Task::Ladders(p) | Task::Breach(p) => {
                        (s.home.dist(p) < 100 * PX, p)
                    }
                };
                let c = Cand {
                    i,
                    shoots: far,
                    last: s.guard as u8 * 2 + s.regroup as u8,
                    held: held[i],
                    was,
                    d2: {
                        let (x, y) = ((to.x - s.pos.x) / PX, (to.y - s.pos.y) / PX);
                        x * x + y * y
                    },
                };
                let at = can.iter().position(|o| self.sooner(bt, t, o, &c));
                // последнего отряда у задачи не отнимают, и занятый встаёт не дальше, чем их там останется
                let spare = held[i].map(|h| lists[h].saturating_sub(1));
                if spare.is_some_and(|n| at.unwrap_or(can.len()) >= n) {
                    continue;
                }
                let r = far as usize;
                let kind = |can: &[Cand]| can.iter().filter(|c| c.shoots == far).count();
                if at.is_none() && kind(&can) >= q.men[r] {
                    continue;
                }
                can.insert(at.unwrap_or(can.len()), c);
                if kind(&can) > q.men[r]
                    && let Some(last) = can.iter().rposition(|c| c.shoots == far)
                {
                    can.remove(last);
                }
                if q.total > 0 && can.len() > q.total {
                    can.pop();
                }
            }
            lists.push(can.len());
            #[cfg(test)]
            if std::env::var("KOH_DBG").is_ok() {
                let l = self.squads.len() - 1;
                let Task::Squad(j) = t else { continue };
                println!("DBG t{} {} : {:?}", self.tick, l - j, can.iter().map(|c| l - c.i).collect::<Vec<_>>());
            }
            let mut n = [0; 2];
            for Cand { i, shoots, .. } in can {
                let r = shoots as usize;
                n[r] += 1;
                if task[i].is_none() {
                    assigned += 1;
                }
                if n[0] + n[1] <= q.first || n[r] <= q.keep[r] {
                    pool.retain(|&x| x != i);
                }
                task[i] = Some(t);
                held[i] = Some(k);
            }
        }
        for &i in &mine {
            self.squads[i].duty = match task[i] {
                Some(Task::Squad(j)) => Some(j as u16),
                _ => None,
            };
        }
        // фаза 0: задачи розданы, приказов ещё нет
        if self.tick < self.calm {
            return;
        }
        let front: Vec<usize> = mine
            .iter()
            .copied()
            .filter(|&i| task[i].is_some())
            .collect();
        // оборона: ждать на месте, пока враг не подойдёт
        let holds = self.defends == Some(side);
        let foes = self.foes(bt, side);
        for &i in &mine {
            if self.locked(bt, i) {
                continue;
            }
            match task[i] {
                Some(Task::Squad(j)) => self.ai_attack(env, i, j, now),
                Some(Task::Tower(p) | Task::Ladders(p)) => self.ai_post(i, p, true, now),
                // запас: встали ближе 1000 px — ближе не идут
                Some(Task::Gate(p)) if side == Side::Attacker => self.ai_post(i, p, false, now),
                Some(Task::Gate(p) | Task::Breach(p)) => {
                    let s = &self.squads[i];
                    let still = now.saturating_sub(s.moved_ms) >= 500;
                    if s.up || !still || s.pos.dist(p) > 1000 * PX {
                        self.ai_post(i, p, false, now);
                    }
                }
                None => {
                    // без задачи — за своими (`GetSupportPos`)
                    if matches!(self.squads[i].order, Order::Attack { .. }) {
                        self.order_halt(i);
                    }
                    if holds || self.squads[i].enemy.is_some() {
                        continue;
                    }
                    if let Some(p) = self.idle_pos(bt, i, &front, &foes, now) {
                        self.squads[i].home = p;
                    }
                }
            }
        }
    }

    /// Отряд в бою: `FightEnemy` держит его до конца (`x:695470`, `56c630`, `6940c0`) — пока враг жив, в дальности
    /// боя и, для ближнего, на том же слое. Новая задача ждёт: стрелки не бросают цель ради открывшихся ворот.
    fn locked(&self, bt: &BattleTables, i: usize) -> bool {
        let s = &self.squads[i];
        let Order::Attack { squad } = s.order else {
            return false;
        };
        let (e, t) = (squad as usize, &self.squads[squad as usize]);
        if s.status != Status::Fighting || !t.targetable() || t.status == Status::Fleeing {
            return false;
        }
        let u = bt.rt(s.unit);
        if u.ranged && s.arrows > 0 && !s.hold {
            return s.pos.dist(t.pos) <= u.max_range * PX;
        }
        s.up == t.up && s.pos.dist(t.pos).min(s.pos.dist(self.lane(i, e))) <= 16 * PX
    }

    /// Занять место задачи: идёт туда, по дороге бьётся с теми, кто рядом (`idle`).
    fn ai_post(&mut self, i: usize, p: P, up: bool, now: u64) {
        if matches!(self.squads[i].order, Order::Attack { .. }) {
            self.order_halt(i);
        }
        // к одному месту — не друг на друга
        let k = hash2(i as u32, 11) as i64 % 161 - 80;
        let side = (p - self.squads[i].pos).unit().unwrap_or_default().right();
        let to = if up {
            p
        } else {
            self.clamp(p + side.along(k * PX))
        };
        let s = &mut self.squads[i];
        if s.home_up != up || s.home.dist(to) > 200 * PX {
            (s.home, s.home_up) = (to, up);
            s.next_think = s.next_think.min(now);
        }
    }

    /// Куда идти отряду без задачи (`GetSupportPos`, `x:6967f0`), по порядку: простоял полсекунды под огнём —
    /// назад ([`Self::back_off`]); за ближайшим своим отрядом с задачей, но не в клетки, куда достаёт сила врага; уже в
    /// такой клетке, а лестничники ставят лестницы — пехота к ним, в 300 px. `None` — стоять.
    fn idle_pos(
        &self,
        bt: &BattleTables,
        i: usize,
        front: &[usize],
        foes: &[Foe],
        now: u64,
    ) -> Option<P> {
        let s = &self.squads[i];
        let still = s.pos.dist(s.home) <= 24 * PX;
        let gather = self.gather_pos(bt, i);
        if still && now.saturating_sub(s.moved_ms) >= 500 {
            if let Some(p) = self.back_off(bt, i, foes) {
                return Some(p);
            }
        } else if !still && gather.is_some_and(|p| s.pos.dist(p) <= GATHER + 150 * PX) {
            // отходит от лестниц: не дальше полутора сотен px (решение порта — у exe отход прерывает поиск пути)
            return None;
        }
        self.support_pos(i, front, foes).or_else(|| {
            let p = gather?;
            let l = s.pos.dist(p) - GATHER;
            let dir = (p - s.pos).unit()?;
            Some(if l > 0 { s.pos + dir.along(l) } else { s.pos })
        })
    }

    /// Лестницы, к которым стягивается пехота (`x:6967f0`, флаг 0x10): пока их ставят и пролома нет.
    fn gather_pos(&self, bt: &BattleTables, i: usize) -> Option<P> {
        let s = &self.squads[i];
        let u = bt.rt(s.unit);
        let w = self.wall.as_ref()?;
        if s.side != Side::Attacker || s.guard || u.mounted || u.ranged || self.in_castle(i) {
            return None;
        }
        if w.broken() || w.scaled() {
            return None;
        }
        let at = w.ladders.iter().map(|l| l.0);
        at.min_by_key(|p| p.dist(s.pos))
    }

    /// Место за своими (`x:6967f0`, `6a9800`, `6a9690`): по прямой к ближайшему своему отряду с задачей клетками
    /// 256 px, до последней, куда не достаёт сила врага; пришли — 256 px. Своя клетка уже под врагом — `None`.
    fn support_pos(&self, i: usize, front: &[usize], foes: &[Foe]) -> Option<P> {
        let s = &self.squads[i];
        if s.up {
            return None;
        }
        let k = front.iter().filter(|&&k| k != i);
        let &k = k.min_by_key(|&&k| (self.squads[k].pos.dist(s.pos), k))?;
        let block = |p: P| (p.x / PX / BLOCK, p.y / PX / BLOCK);
        let ((x, y), (a, b)) = (block(s.pos), block(self.squads[k].pos));
        let n = (a - x).abs().max((b - y).abs());
        let mut best = None;
        for k in 0..=n {
            let to = |x: i64, a: i64| (x * 2 * n + n + (a - x) * k * 2).div_euclid(2 * n);
            if n == 0 {
                break;
            }
            let (x, y) = (to(x, a), to(y, b));
            if foes.iter().any(|f| f.share(x, y) > 0) {
                break;
            }
            best = Some(P::px(x * BLOCK + BLOCK / 2, y * BLOCK + BLOCK / 2));
        }
        let to = self.clamp(best?);
        Some(if s.pos.dist(to) <= 256 * PX { s.pos } else { to })
    }

    /// Отход из-под огня (`x:695db0`): прочь от вражеских башен, что достают, а если враг ближе
    /// [`BattleTables::nearby_range`] — и от его стрелков и отрядов по ту же сторону стены, чья сила лежит на этой клетке.
    fn back_off(&self, bt: &BattleTables, i: usize, foes: &[Foe]) -> Option<P> {
        let s = &self.squads[i];
        let (x, y) = (s.pos.x / PX / BLOCK, s.pos.y / PX / BLOCK);
        let mut out = P::default();
        let mut hit = false;
        for f in foes.iter().filter(|f| f.tower) {
            let o = &self.squads[f.squad];
            if o.pos.dist(s.pos) <= bt.rt(o.unit).max_range * PX {
                (out, hit) = (out + (s.pos - o.pos), true);
            }
        }
        if !hit && self.around(bt, i)[0] == [0; 4] {
            return None;
        }
        for f in foes.iter().filter(|f| !f.tower && f.share(x, y) > 0) {
            let o = &self.squads[f.squad];
            let shoots = bt.rt(o.unit).ranged && o.arrows > 0;
            if shoots || self.in_castle(f.squad) == self.in_castle(i) {
                out = out + (s.pos - o.pos);
            }
        }
        let dir = out.unit()?;
        // докуда пускает земля
        let far = (1..=bt.nearby_range / 100).map(|k| self.clamp(s.pos + dir.along(k * 100 * PX)));
        far.take_while(|&p| self.sees(i, p) && !self.in_water(p))
            .last()
    }

    /// Цели за чужим строем (`x:6a7e80`, `6aab40`): в 200…1500 px на прямой к ней (шаг 100) другой вражеский
    /// отряд ближе 300 px и ближе самой цели. Однажды закрытая (набор `+0x1dc`) закрыта и до 3000 px, пока прямая
    /// не свободна: иначе отряд у самой границы бросает её и берёт снова без конца. По той же причине
    /// открывшаяся цель годна не сразу, а через [`SHUT_MS`] (решение порта).
    fn screen(&mut self, i: usize, now: u64) {
        let s = &self.squads[i];
        let mut shut = Vec::new();
        for (j, o) in self.squads.iter().enumerate() {
            if o.side == s.side || !o.targetable() {
                continue;
            }
            let was = s.screens.iter().find(|x| x.0 == j as u16).map(|x| x.1);
            let closed = match s.pos.dist(o.pos) / PX {
                200..=1500 => self.screened(i, j),
                1501..=3000 => was.is_some() && self.screened(i, j),
                _ => continue,
            };
            let until = if closed { Some(now + SHUT_MS) } else { was };
            shut.extend(until.filter(|&t| t > now).map(|t| (j as u16, t)));
        }
        self.squads[i].screens = shut;
    }

    fn screened(&self, i: usize, j: usize) -> bool {
        let (a, b) = (self.squads[i].pos, self.squads[j].pos);
        let l = a.dist(b);
        let Some(dir) = (b - a).unit() else {
            return false;
        };
        (0..=l / (100 * PX)).any(|k| {
            let p = a + dir.along(k * 100 * PX);
            let own = p.dist(b);
            self.squads.iter().enumerate().any(|(k, s)| {
                k != j && s.side == self.squads[j].side && s.targetable() && {
                    let d = s.pos.dist(p);
                    d <= 300 * PX && d < own
                }
            })
        })
    }

    /// Через сколько отряд дойдёт до врага нынешним ходом, мс (`x:629070`); дошёл — 0.
    fn arrival(&self, bt: &BattleTables, i: usize) -> i64 {
        let s = &self.squads[i];
        let Order::Attack { squad } = s.order else {
            return 0;
        };
        if s.status == Status::Fighting {
            return 0;
        }
        self.march_ms(bt, i, squad as usize)
    }

    fn march_ms(&self, bt: &BattleTables, i: usize, j: usize) -> i64 {
        let u = bt.rt(self.squads[i].unit);
        let v = match self.squads[i].gait {
            GAIT_WALK => u.walk,
            _ => u.run,
        };
        self.road(i, j) / v.max(1)
    }

    /// Путь до врага с обходом.
    fn road(&self, i: usize, j: usize) -> i64 {
        let s = &self.squads[i];
        let (mut at, mut l) = (s.pos, 0);
        let way = if s.detour.is_empty() {
            &s.legs
        } else {
            &s.detour
        };
        for &p in way {
            l += at.dist(p);
            at = p;
        }
        l + at.dist(self.squads[j].pos)
    }

    /// «Hold ...» (`x:694bb0`, `694960`): быстрый отряд (бег ≥ 100) ждёт медленных, идущих на врага не дальше
    /// 1000 px от его цели, если пришёл бы раньше них: путь × 4/3 < их путь − 5 с (стрелки 10 с).
    fn waits_for_slow(&self, bt: &BattleTables, i: usize, j: usize) -> bool {
        let u = bt.rt(self.squads[i].unit);
        let mine = self.march_ms(bt, i, j);
        if u.run < 100 || mine <= 15_000 {
            return false;
        }
        let first = (0..self.squads.len())
            .filter(|&k| {
                let s = &self.squads[k];
                k != i
                    && s.side == self.squads[i].side
                    && s.status.active()
                    && !s.engine
                    && bt.rt(s.unit).run < 100
            })
            .filter(|&k| match self.squads[k].order {
                Order::Attack { squad } => {
                    let e = self.squads[squad as usize].pos;
                    e.dist(self.squads[j].pos) <= 1000 * PX
                }
                _ => false,
            })
            .map(|k| self.arrival(bt, k))
            .min();
        let spare = if u.ranged { 10_000 } else { 5000 };
        first.is_some_and(|t| t >= spare && mine * 4 / 3 < t - spare)
    }

    fn ai_attack(&mut self, env: &RtEnv, i: usize, j: usize, now: u64) {
        let bt = env.bt;
        let u = bt.rt(self.squads[i].unit);
        let s = &self.squads[i];
        // ждёт, пока пехота не подойдёт: в VM конница стоит до 42-й секунды боя (`field-idle-2`) и трогается вся разом
        if self.waits_for_slow(bt, i, j) {
            if self.squads[i].order != Order::None {
                self.order_halt(i);
            }
            return;
        }
        let same = self.squads[i].order == Order::Attack { squad: j as u16 };
        let fresh = !same || self.squads[i].status == Status::Idle;
        // натиск: до контакта меньше 15 с нынешним ходом (`x:629070`), выносливость > 749, не стрелок; в VM
        // (`field-start-1`, `-2`) пехота срывается с 440…540 px, конница — с 480…950
        let charge = !u.ranged
            && self.squads[i].stamina > 749
            && self.march_ms(bt, i, j) <= 15_000
            && self.squads[i].gait != GAIT_CHARGE
            && now.saturating_sub(self.squads[i].contact_ms) > 5000;
        if fresh || charge {
            self.order_attack(bt, i, j, charge);
        }
        if !charge && self.squads[i].gait != GAIT_CHARGE && self.squads[i].detour.is_empty() {
            self.squads[i].detour = self.flank(bt, i, j, now);
        }
    }

    /// Очередная точка пути отряда `i` к врагу `e`; пути нет — ищет новый. `None` — идти прямо.
    pub(super) fn leg(&mut self, bt: &BattleTables, i: usize, e: usize, now: u64) -> Option<P> {
        let (s, to) = (&self.squads[i], self.squads[e].pos);
        // враг ушёл с места — путь к старому не годится: тем дальше, чем дальше до него самого (`x:622b00`, `622500`)
        let slack = match s.pos.dist(to) / PX {
            0..8 => 0,
            8..32 => 8,
            32..128 => 16,
            128..512 => 64,
            512..1024 => 128,
            1024..1536 => 256,
            1536..2048 => 512,
            _ => 1024,
        };
        let u = bt.rt(s.unit);
        let reach = if u.ranged && s.arrows > 0 { u.max_range } else { 0 };
        let gone = s.legs_to - to;
        let stale = s.legs.is_empty()
            || gone.x.abs().max(gone.y.abs()) >= slack * PX && gone.norm() > reach * PX;
        if stale && now >= s.legs_ms {
            let legs = self.wary_path(bt, i, e);
            let s = &mut self.squads[i];
            (s.legs, s.legs_ms, s.legs_to) = (legs, now + 1000, to);
        }
        let s = &mut self.squads[i];
        // вошёл в блок — идёт уже к середине следующего: в VM (`field-idle-2`) курс меняется ровно на границах блоков
        let block = |p: P| (p.x / PX / BLOCK, p.y / PX / BLOCK);
        let here = s.legs.iter().rposition(|&p| block(p) == block(s.pos));
        if let Some(k) = here {
            s.legs.drain(..=k);
        }
        // шаг в сторону мимо своих мог провести мимо точки
        while let [p, q, ..] = s.legs[..]
            && s.pos.dist(q) < p.dist(q)
        {
            s.legs.remove(0);
        }
        s.legs.first().copied()
    }

    /// Враги стороны `side` для карты силы ([`Foe`]).
    fn foes(&self, bt: &BattleTables, side: Side) -> Vec<Foe> {
        let one = |(k, o): (usize, &RtSquad)| Foe {
            squad: k,
            x: o.pos.x / PX / BLOCK,
            y: o.pos.y / PX / BLOCK,
            reach: match bt.rt(o.unit).max_range {
                0 => 0,
                r => (r / BLOCK + 1).pow(2),
            },
            force: self.force(bt, k),
            tower: o.tower,
        };
        let all = self.squads.iter().enumerate();
        all.filter(|(_, o)| o.side != side && o.targetable())
            .map(one)
            .collect()
    }

    /// Сила врагов в блоке, не больше 1000.
    fn threat(foes: &[Foe], x: i64, y: i64) -> i64 {
        let part = |f: &Foe| f.share(x, y) * f.force / 100;
        foes.iter().map(part).sum::<i64>().min(1000)
    }

    /// Путь отряда ИИ к врагу (`x:693b40` → `6250c0`): дальше 512 px — по серединам блоков в 256 px, где шаг в
    /// блок с чужой силой не меньше нынешней стоит в сила / 250 раз дороже (`x:622f50`): отряды обходят строй
    /// врага и заходят с открытой стороны. Дальше 1500 px путь ищут лишь на 1000 px вперёд, потом заново.
    /// Дальше 3000 px силы не смотрят, но путь тот же, по блокам: в VM (`field-start-1`) строй идёт рядами сетки.
    /// Оригинал ищет так же и в городе, и через реку; у нас там — прямо.
    pub(super) fn wary_path(&self, bt: &BattleTables, i: usize, e: usize) -> Vec<P> {
        let (s, t) = (&self.squads[i], &self.squads[e]);
        let d = s.pos.dist(t.pos) / PX;
        let dry = !self.in_water(s.pos) && !self.in_water(t.pos);
        if s.player || s.up || t.up || self.wall.is_some() || !dry || d <= 512 {
            return vec![];
        }
        let reach = if d > 1499 { d - 1000 } else { 0 };
        let block = |p: P| (p.x / PX / BLOCK, p.y / PX / BLOCK);
        // дальше 3000 px силы не смотрят
        let foes = if d <= 3000 {
            self.foes(bt, s.side)
        } else {
            vec![]
        };
        let (w, h) = (self.size.x / PX / BLOCK + 1, self.size.y / PX / BLOCK + 1);
        let mid = |x: i64, y: i64| P::px(x * BLOCK + 124, y * BLOCK + 124);
        // середина блока или ближайшее к ней свободное место в нём
        let who = self.pass_of(bt, i);
        // без сил сперва пробуют прямую до самой цели (`x:645620`, `63f080`)
        if d > 3000 && self.ground().is_none_or(|n| n.straight(s.pos, t.pos, who)) {
            return vec![t.pos];
        }
        let zone = self.ground().map_or(0, |n| n.zone((s.pos, false), who));
        let spot = |x: i64, y: i64| -> Option<P> {
            let p = mid(x, y);
            if self.clamp(p) != p {
                return None;
            }
            match self.ground() {
                None => Some(p),
                Some(n) => n
                    .near((p, false), who, zone, None)
                    .filter(|&q| block(q) == (x, y) && !self.in_water(q)),
            }
        };
        let id = |x: i64, y: i64| (y * w + x) as usize;
        let (from, goal) = (block(s.pos), block(t.pos));
        let left = |x: i64, y: i64| mid(x, y).dist(t.pos) / PX;
        let mut cost = vec![i64::MAX; (w * h) as usize];
        let mut back = vec![(0, 0); (w * h) as usize];
        let mut heap = std::collections::BinaryHeap::new();
        cost[id(from.0, from.1)] = 0;
        // при равной оценке первым раскрывают найденный последним (`x:571800`): от этого, где путь сворачивает наискось
        let mut born = 0i64;
        heap.push(std::cmp::Reverse((left(from.0, from.1) / 8, born, 0, from)));
        let mut end = None;
        while let Some(std::cmp::Reverse((_, _, g, (x, y)))) = heap.pop() {
            if (x, y) == goal || reach > 0 && (x, y) != from && left(x, y) <= reach {
                end = Some((x, y));
                break;
            }
            if g > cost[id(x, y)] {
                continue;
            }
            let here = Self::threat(&foes, x, y);
            for (dx, dy) in [
                (1, -1),
                (0, -1),
                (-1, -1),
                (-1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
                (1, 0),
            ] {
                let (a, b) = (x + dx, y + dy);
                if a < 0 || b < 0 || a >= w || b >= h {
                    continue;
                }
                if (a, b) != goal && spot(a, b).is_none() {
                    continue;
                }
                let mut c = if dx * dy != 0 { 45 } else { 32 };
                let there = Self::threat(&foes, a, b);
                if there > 0 && there >= here {
                    c = c * there / 250;
                }
                if g + c < cost[id(a, b)] {
                    cost[id(a, b)] = g + c;
                    back[id(a, b)] = (x, y);
                    born -= 1;
                    let f = g + c + left(a, b) / 8;
                    heap.push(std::cmp::Reverse((f, born, g + c, (a, b))));
                }
            }
        }
        let Some(mut at) = end else {
            return vec![];
        };
        let mut way = Vec::new();
        while at != from {
            if at != goal {
                way.extend(spot(at.0, at.1));
            }
            at = back[id(at.0, at.1)];
        }
        way.reverse();
        way
    }

    /// Силы вокруг отряда в [`BattleTables::nearby_range`] px по сторонам [`quarter`]: врага и своих
    /// (`x:69ec10`, поля 0x158…0x178); сила отряда — [`Self::force`].
    fn around(&self, bt: &BattleTables, i: usize) -> [[i64; 4]; 2] {
        let s = &self.squads[i];
        let mut out = [[0; 4]; 2];
        for (k, o) in self.squads.iter().enumerate() {
            let near = k != i && o.targetable() && !bt.rt(o.unit).siege;
            if near && o.pos.dist(s.pos) <= bt.nearby_range * PX {
                let own = (o.side == s.side) as usize;
                out[own][quarter(o.pos - s.pos, s.face) as usize] += self.force(bt, k);
            }
        }
        out
    }

    /// Бойцы × больший CTK × опыт (`x:6913e0`).
    fn force(&self, bt: &BattleTables, i: usize) -> i64 {
        let s = &self.squads[i];
        s.alive as i64 * (s.level as i64 + 5) * bt.rt(s.unit).force * 20 / 100
    }

    /// Обход «FLANK» (`x:694bb0`): стоящего врага спереди, не ближе 400 и не дальше 1500 px, берут сбоку — шаг в
    /// сторону на 200 px, потом точка в 400 px от его фланга. Фланг годится, если там у него нет своих, а у
    /// отряда с той же руки нет врагов; в лоб идут, когда впереди никого и отряд сильнее тех, кто перед ним.
    fn flank(&self, bt: &BattleTables, i: usize, j: usize, now: u64) -> Vec<P> {
        let (s, t) = (&self.squads[i], &self.squads[j]);
        let u = bt.rt(s.unit);
        let still = t.moved_ms == 0 || now.saturating_sub(t.moved_ms) > 300;
        if s.up || t.up || self.in_castle(i) || self.in_castle(j) || !still {
            return vec![];
        }
        let (to, d) = (t.pos - s.pos, s.pos.dist(t.pos));
        let least = if u.ranged { u.max_range.max(400) } else { 400 };
        if d <= least * PX || d > 1500 * PX || quarter(s.pos - t.pos, t.face) != 0 {
            return vec![];
        }
        let Some(dir) = to.unit() else {
            return vec![];
        };
        // смотрит на врага: 22,5°
        if dir.dot(s.face) * 1000 < 924 * DIR * DIR {
            return vec![];
        }
        let ([foe, own], [_, back]) = (self.around(bt, i), self.around(bt, j));
        if own[0] == 0 && self.force(bt, i) >= foe[0] {
            return vec![];
        }
        // 2 — слева, 3 — справа; его левый фланг — от нас справа
        let mut ways: Vec<_> = [(2, 3), (3, 2)]
            .into_iter()
            .filter(|&(his, mine)| back[his] == 0 && foe[mine] == 0)
            .map(|(his, mine)| {
                let side = |f: P, q: usize, l: i64| {
                    let r = f.right().along(l * PX);
                    if q == 3 { r } else { P::default() - r }
                };
                let p = t.pos + side(t.face, his, 400);
                (p.dist(s.pos), vec![s.pos + side(dir, mine, 200), p])
            })
            .collect();
        ways.sort_by_key(|w| w.0);
        let way = ways.into_iter().next().map(|w| w.1).unwrap_or_default();
        let way: Vec<P> = way.into_iter().map(|p| self.clamp(p)).collect();
        // к флангу не пройти — идут прямо
        let dry = way.iter().all(|&p| !self.in_water(p) && self.sees(i, p));
        if dry { way } else { vec![] }
    }
}

#[cfg(test)]
impl RtBattle {
    pub fn tmp_duel(&self, bt: &BattleTables, i: usize, j: usize, far: bool) -> Option<i64> {
        self.duel(bt, i, j, far && bt.rt(self.squads[i].unit).ranged)
    }
}
