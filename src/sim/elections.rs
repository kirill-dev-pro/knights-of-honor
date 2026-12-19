//! Выборы императора (Q19): числа `Vote*` (econst 1.05), формула голоса выборщика, состояние выборов.
//!
//! Действия на мире кампании — [`super::elections_world`]; устройство и флаги — `docs/SIM-ELECTIONS.md`.
//!
//! * **Расписание.** Рейтинг Силы считает Q11 (`power_board`): через `PowerRecalcBeg` 5 мин после старта,
//!   затем раз в `PowerRecalcInGame` 30 мин; выборы — на каждом `PowerShowElections` = 3-м пересчёте
//!   (`elections_due`). Здесь — что происходит, когда срок наступил.
//! * **Плановые выборы** (`Election.in2`): два кандидата, пять выборщиков, победа — две трети голосов
//!   (`Texts/ui/Election.ini`). Кандидат может отказаться от выдвижения, выборщик — воздержаться;
//!   проигравший признаёт императора или отказывается и воюет со всеми, кто голосовал против.
//! * **Заявка на титул** («Claim your title» окна семьи, `ElectionClaim.in2`): семь выборщиков, нужно
//!   единогласие; провал — войну объявляют все выборщики.
//! * **Голос** (`;emperor voting`, разбор §«Императором становятся голосованием»): см. [`VoteFacts::score`].

use serde::{Deserialize, Serialize};

use super::tables::SimTables;

/// Выборщиков на плановых выборах (`Election.in2`: пять мест) и при заявке (`ElectionClaim.in2`: семь).
pub const PLANNED_ELECTORS: usize = 5;
pub const CLAIM_ELECTORS: usize = 7;
/// Кандидатов на плановых выборах (`Election.in2`: два места).
pub const CANDIDATES: usize = 2;
/// Сколько игровых мс выборы ждут решения игрока о выдвижении или голосе, потом — выдвинуться /
/// воздержаться (`PLAYER_WAIT`). Ответ проигравшего (признать / война) ждёт без срока: решает только игрок.
pub const PLAYER_WAIT_MS: u64 = 120_000;
/// Провал заявки на титул: войну объявляют все семь выборщиков (`true`, бриф Q19: «война со всеми
/// выборщиками») или только голосовавшие против (`false`).
pub const CLAIM_WAR_ALL: bool = true;

/// Числа голосования (`econst` 1.05, раздел `;emperor voting`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElectTables {
    /// `VoteMarriageVal` +5 — родство домов (брак).
    pub marriage: i64,
    /// `VoteAllianceVal` +2.
    pub alliance: i64,
    /// `VoteSameReligionVal` +3.
    pub same_religion: i64,
    /// `VoteWarVal` −20 — кандидат воюет с выборщиком.
    pub war: i64,
    /// `VoteVassalVal` +10 — выборщик — вассал кандидата.
    pub vassal: i64,
    /// `VoteWarReligion` / `VoteWarAlly` / `VoteWarVassal` −1 / −3 / −5 — кандидат воюет с единоверцем,
    /// союзником, вассалом выборщика.
    pub war_religion: i64,
    pub war_ally: i64,
    pub war_vassal: i64,
    /// `VoteRelationThresholdLow/High` 0 / 500, `VoteRelationInc` 100, `VoteRelationIncVal` 1.
    pub rel_low: i64,
    pub rel_high: i64,
    pub rel_inc: i64,
    pub rel_inc_val: i64,
    /// `VoteStrengthRatio` 5, `VoteStrengthMaxVal` 5.
    pub strength_ratio: i64,
    pub strength_max: i64,
    /// `VoteTerRatio` 5, `VoteTerMaxVal` 5.
    pub ter_ratio: i64,
    pub ter_max: i64,
    /// `VoteLikeThreshold` 12 — кандидат «нравится».
    pub like: i64,
    /// `VoteDecideThershold` 5 (опечатка ключа — как в данных) — решающий перевес.
    pub decide: i64,
}

impl ElectTables {
    pub fn from_sim(t: &SimTables) -> Self {
        let g = |k: &str, d: i64| t.econst_raw.get(k).copied().unwrap_or(d);
        Self {
            marriage: g("VoteMarriageVal", 5),
            alliance: g("VoteAllianceVal", 2),
            same_religion: g("VoteSameReligionVal", 3),
            war: g("VoteWarVal", -20),
            vassal: g("VoteVassalVal", 10),
            war_religion: g("VoteWarReligion", -1),
            war_ally: g("VoteWarAlly", -3),
            war_vassal: g("VoteWarVassal", -5),
            rel_low: g("VoteRelationThresholdLow", 0),
            rel_high: g("VoteRelationThresholdHigh", 500),
            rel_inc: g("VoteRelationInc", 100).max(1),
            rel_inc_val: g("VoteRelationIncVal", 1),
            strength_ratio: g("VoteStrengthRatio", 5),
            strength_max: g("VoteStrengthMaxVal", 5),
            ter_ratio: g("VoteTerRatio", 5),
            ter_max: g("VoteTerMaxVal", 5),
            like: g("VoteLikeThreshold", 12),
            decide: g("VoteDecideThershold", 5),
        }
    }
}

/// Что выборщик знает о кандидате (собирает `SimWorld::vote_facts`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VoteFacts {
    pub kin: bool,
    pub allied: bool,
    pub same_faith: bool,
    /// Выборщик — вассал кандидата.
    pub vassal: bool,
    /// Кандидат воюет с выборщиком.
    pub at_war: bool,
    /// С кем ещё воюет кандидат: сколько из них единоверцы выборщика, его союзники, его вассалы.
    pub war_coreligionists: i64,
    pub war_allies: i64,
    pub war_vassals: i64,
    /// Отношение выборщика к кандидату, −1000…1000.
    pub relation: i64,
    /// Рейтинг Силы (`power_board`) и число провинций кандидата и выборщика.
    pub cand_power: i64,
    pub voter_power: i64,
    pub cand_realms: i64,
    pub voter_realms: i64,
}

/// Очки голоса по слагаемым — для подсказки окна и тестов.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoteScore {
    pub kin: i64,
    pub alliance: i64,
    pub faith: i64,
    pub vassal: i64,
    pub war: i64,
    /// Войны кандидата с единоверцами / союзниками / вассалами выборщика (сумма).
    pub war_third: i64,
    pub relation: i64,
    pub strength: i64,
    pub territory: i64,
}

impl VoteScore {
    pub fn total(&self) -> i64 {
        self.kin
            + self.alliance
            + self.faith
            + self.vassal
            + self.war
            + self.war_third
            + self.relation
            + self.strength
            + self.territory
    }

    /// Слагаемые с подписями (ненулевые), для подсказки.
    pub fn parts_ru(&self) -> Vec<(&'static str, i64)> {
        [
            ("родство", self.kin),
            ("союз", self.alliance),
            ("одна вера", self.faith),
            ("вассал", self.vassal),
            ("война с ним", self.war),
            ("войны с его друзьями", self.war_third),
            ("отношения", self.relation),
            ("сила", self.strength),
            ("земли", self.territory),
        ]
        .into_iter()
        .filter(|&(_, v)| v != 0)
        .collect()
    }
}

/// «До +max» по соотношению кандидата к выборщику: `кандидат × ratio / выборщик`, в пределах 0…max
/// (`VOTE_RATIO`: равный выборщику кандидат получает полный балл, вдвое слабее — половину).
fn ratio_points(cand: i64, voter: i64, ratio: i64, max: i64) -> i64 {
    (cand.max(0) * ratio / voter.max(1)).clamp(0, max.max(0))
}

impl VoteFacts {
    /// Очки голоса выборщика за кандидата (таблица разбора §1029–1039, ключи `;emperor voting`):
    /// родство +5, союз +2, одна вера +3, вассал +10, война −20, война с единоверцами / союзниками /
    /// вассалами выборщика −1 / −3 / −5 за каждого (`VOTE_WAR_SUM`), отношения +1 за каждые 100 в 0…500,
    /// относительная сила до +5, относительная территория до +5.
    pub fn score(&self, e: &ElectTables) -> VoteScore {
        let rel =
            (self.relation.clamp(e.rel_low, e.rel_high) - e.rel_low) / e.rel_inc * e.rel_inc_val;
        VoteScore {
            kin: if self.kin { e.marriage } else { 0 },
            alliance: if self.allied { e.alliance } else { 0 },
            faith: if self.same_faith { e.same_religion } else { 0 },
            vassal: if self.vassal { e.vassal } else { 0 },
            war: if self.at_war { e.war } else { 0 },
            war_third: self.war_coreligionists * e.war_religion
                + self.war_allies * e.war_ally
                + self.war_vassals * e.war_vassal,
            relation: rel,
            strength: ratio_points(
                self.cand_power,
                self.voter_power,
                e.strength_ratio,
                e.strength_max,
            ),
            territory: ratio_points(self.cand_realms, self.voter_realms, e.ter_ratio, e.ter_max),
        }
    }
}

/// Решение выборщика на плановых выборах по очкам двух кандидатов (`VOTE_DECISION`): голосует только за
/// того, кто «нравится» (≥ `VoteLikeThreshold`); нравятся оба — за того, кто впереди на
/// `VoteDecideThershold` и больше, иначе воздерживается; не нравится никто — воздерживается.
pub fn decide(e: &ElectTables, a: i64, b: i64) -> Vote {
    match (a >= e.like, b >= e.like) {
        (true, false) => Vote::For(0),
        (false, true) => Vote::For(1),
        (true, true) if a - b >= e.decide => Vote::For(0),
        (true, true) if b - a >= e.decide => Vote::For(1),
        _ => Vote::Abstain,
    }
}

/// Решение выборщика при заявке на титул (`CLAIM_DECISION`): «за», если заявитель нравится, иначе «против».
pub fn decide_claim(e: &ElectTables, s: i64) -> Vote {
    if s >= e.like {
        Vote::For(0)
    } else {
        Vote::Against
    }
}

/// Хватает ли голосов: две трети выборщиков (`TWO_THIRDS`: от всех мест, воздержавшийся — не «за»:
/// 4 из 5), при заявке — все.
pub fn enough(kind: ElectionKind, votes_for: usize, electors: usize) -> bool {
    electors > 0
        && match kind {
            ElectionKind::Planned => votes_for * 3 >= electors * 2,
            ElectionKind::Claim => votes_for == electors,
        }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElectionKind {
    /// Плановые выборы по расписанию Силы.
    Planned,
    /// Заявка на титул из окна семьи.
    Claim,
}

/// Голос выборщика. `For(i)` — за `i`-го кандидата (при заявке — за заявителя, `For(0)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Vote {
    For(u8),
    Against,
    Abstain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ballot {
    pub voter: usize,
    /// Очки за каждого кандидата (по слагаемым).
    pub scores: Vec<VoteScore>,
    /// `None` — голос игрока ещё не подан.
    pub vote: Option<Vote>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// Игрок — кандидат: выдвинуться или отказаться.
    Nomination,
    /// Игрок — выборщик: его голос.
    Voting,
    /// Игрок проиграл: признать императора или отказаться (война с голосовавшими против).
    Answer,
    Done,
}

/// Чем кончились выборы.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    /// Голосов не хватило никому — императора нет.
    NoWinner,
    /// Коронован; проигравший признал (`Recognized`) или ушёл воевать (`Refused`, с кем — `wars`).
    Crowned {
        emperor: usize,
        loser: Option<usize>,
        refused: bool,
        wars: Vec<usize>,
    },
    /// Заявка провалилась: войну объявили `wars`.
    ClaimFailed { wars: Vec<usize> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Election {
    pub kind: ElectionKind,
    pub started_ms: u64,
    /// С какого времени ждём игрока (срок `PLAYER_WAIT_MS`).
    pub wait_since_ms: u64,
    pub candidates: Vec<usize>,
    /// Отказались от выдвижения (на их место — следующий по рейтингу).
    pub declined: Vec<usize>,
    pub ballots: Vec<Ballot>,
    pub stage: Stage,
    /// Голоса за каждого кандидата после подсчёта.
    pub tally: Vec<usize>,
    pub winner: Option<usize>,
    pub outcome: Option<Outcome>,
}

impl Election {
    pub fn electors(&self) -> impl Iterator<Item = usize> + '_ {
        self.ballots.iter().map(|b| b.voter)
    }

    pub fn needed(&self) -> usize {
        let n = self.ballots.len();
        match self.kind {
            ElectionKind::Planned => (n * 2).div_ceil(3),
            ElectionKind::Claim => n,
        }
    }

    /// Голосовали против кандидата `i`: за другого или «против» (воздержавшиеся — нет).
    pub fn voted_against(&self, i: usize) -> Vec<usize> {
        self.ballots
            .iter()
            .filter(|b| match b.vote {
                Some(Vote::For(j)) => j as usize != i,
                Some(Vote::Against) => true,
                _ => false,
            })
            .map(|b| b.voter)
            .collect()
    }
}

/// Состояние выборов партии (поле `SimWorld::elections`, сохраняется вместе с миром).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Elections {
    /// Император (`EMPEROR_TITLE`: титул — флаг мира; победу по нему засчитывает Q22).
    pub emperor: Option<usize>,
    pub crowned_ms: u64,
    /// Игрок признал чужого императора (поражение — Q22).
    pub player_recognized: Option<usize>,
    /// Номер пересчёта Силы, на котором прошли последние плановые выборы (раз на срок).
    pub held_at: u32,
    pub current: Option<Election>,
    /// Последние оконченные выборы — для окна итога.
    pub last: Option<Election>,
    /// Сколько выборов окончено (окно итога следит за счётчиком).
    pub finished: u32,
    /// Новая заявка на титул — не раньше (`CLAIM_COOLDOWN`).
    pub claim_ready_ms: u64,
}

/// Почему действие выборов недоступно.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElectError {
    /// Уже идут выборы.
    Busy,
    /// Нет выборов или не та стадия.
    NoElection,
    /// Не ваш ход (игрок — не кандидат / не выборщик / не проигравший).
    NotYou,
    /// Вы уже император.
    AlreadyEmperor,
    /// Вассал не может претендовать на титул.
    Vassal,
    /// Заявку можно повторить позже.
    Cooldown(u64),
    /// Выборщиков не набралось.
    NoElectors,
    Gone,
}

impl ElectError {
    pub fn text_ru(&self) -> String {
        match self {
            ElectError::Busy => "Выборы уже идут.".into(),
            ElectError::NoElection => "Сейчас выборов нет.".into(),
            ElectError::NotYou => "Этот шаг выборов — не за нами.".into(),
            ElectError::AlreadyEmperor => "Корона империи уже наша.".into(),
            ElectError::Vassal => "Вассал не может претендовать на корону империи.".into(),
            ElectError::Cooldown(ms) => format!(
                "Выборщики ещё помнят прошлую заявку: повторить можно через {} мин.",
                ms.div_ceil(60_000)
            ),
            ElectError::NoElectors => "Некому голосовать: выборщиков не набралось.".into(),
            ElectError::Gone => "Державы больше нет.".into(),
        }
    }
}
