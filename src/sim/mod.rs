//! Экономическое ядро (Q5, веха M2): headless, детерминированное, целочисленное.
//!
//! Все константы — из таблиц 1.05 (`docs/data/json-full/`, копии в `web/assets/data/`);
//! карта «константа → структура → формула» и флаги калибровки — `docs/SIM.md`.
//!
//! * [`tables`] — загрузка таблиц 1.05 в типизированный [`tables::SimTables`];
//! * [`clock`] — такт (5000 мс игрового времени, Q23d), скорость игры;
//! * [`treasury`] — казна, потолок по доходу и инфляция;
//! * [`court`] — двор: жалованье по кумулятивной лестнице, найм;
//! * [`knights`], [`knights_world`], [`knights_skills`], [`knights_spies`] — двор Q9: рыцари, опыт,
//!   23 навыка, наместники, шпионы, пленники (`docs/SIM-KNIGHTS.md`);
//! * [`family`], [`family_world`] — королевская семья Q10: таланты, возраст, рождения, браки, наследование,
//!   претензии (`docs/SIM-FAMILY.md`);
//! * [`town`] — город: 12 уровней, 4 уровня замка, 18 мест, 68 построек, требования;
//! * [`zones`] — сельские зоны 7 типов × 3 уровня, рост;
//! * [`features`] — 8 особенностей провинций (раскладка от зерна мира + якоря Q23a);
//! * [`goods`] — 19 товаров, 7 заморских, торговые пути, преимущества;
//! * [`happiness`] — налоги, настроение, риск мятежа, бунтовщики;
//! * [`unrest`] — беспорядки в городе и три средства, знаменитые бунтари (Q5b);
//! * [`power`] — Сила державы −5…+5;
//! * [`economy`] — выход провинции и книга баланса;
//! * [`world`] — [`world::SimWorld`]: состояние кампании, такт, действия;
//! * [`diplomacy`], [`diplomacy_world`], [`diplomacy_ai`] — дипломатия Q11: отношения −1000…1000, лестница
//!   договоров, подарки, мир и дань, вассалы, Сила (`KPD*`, `Power*`), правители ИИ (`docs/SIM-DIPLOMACY.md`);
//! * [`army`], [`army_map`], [`army_world`] — армии Q14: состав, найм, гарнизоны, обоз, приказы, наёмники,
//!   точки входа боя (`docs/ARMY.md`);
//! * [`battle`], [`battle_world`] — авторасчёт боя Q15: формула убийства, `bonuses.ini`, мораль 0–10, бегство и
//!   сдача, судьбы маршалов, опыт отрядов, подкрепления и отступление (`docs/BATTLE.md`);
//! * [`battle_rt`], [`battle_rt_world`] — realtime-бой Q28, который игрок ведёт сам: порт боевого движка
//!   оригинала — бойцы, строй, столкновения, залпы, выносливость, отход и сдача, ИИ (`docs/BATTLE-RT.md`);
//! * [`battle_sea`] — морской бой Q30: удары кораблей в авторасчёте (`docs/BATTLE-SEA.md`);
//! * [`battle_nav`] — проходимость поля боя Q28: дома, кольцо стен города с проходами, поиск пути.
//! * [`ai_battle`] — ИИ уводит проигрывающую армию из боя, на суше и на море (Q32, `docs/SIM-AI.md`);
//! * [`ai`], [`ai_eval`], [`ai_econ`], [`ai_military`] — ИИ королевств Q21: оценка провинций, экономический и
//!   военный ходы по `difficulty.in2`, найм, стройка по `ai_build.in2`, армии и вторжения, война и мир
//!   (`docs/SIM-AI.md`);
//! * [`events`], [`events_quests`], [`events_unite`], [`events_rel`], [`events_text`] — события Q20: планировщик,
//!   13 квестов, 16 unite, минимальные отношения (`docs/EVENTS.md`);
//! * [`elections`], [`elections_world`] — выборы императора Q19: плановые (2 кандидата, 5 выборщиков, две
//!   трети), заявка на титул (7 выборщиков, единогласие), формула голоса `Vote*` (`docs/SIM-ELECTIONS.md`);
//! * [`rebels`] — бунтовщики и лоялисты Q18: армии из записей учёта, риск с потолками `rconst RR*`,
//!   знаменитые мятежники (опыт → звёзды → элита → государство), лоялисты, грабёж зон, входы Q13
//!   (`docs/REBELS.md`);
//! * [`religion`], [`religion_world`] — вера Q12: обращение, ассимиляция, смена веры, папство и отлучение,
//!   походы, автокефалия, джихад (`docs/SIM-RELIGION.md`);
//! * [`spies`], [`spies_world`], [`spies_ai`] — миссии шпионов Q13: 20 миссий, поимка, пытка и выкуп по
//!   замерам Q23e, ИИ-сторона (`docs/SIM-SPIES.md`);
//! * [`siege`], [`siege_world`] — осады и штурм Q17: гонка запасов, атрит exe §17, стены, ворота и пролом,
//!   машины, вылазки, ИИ осады, взятие города (`docs/SIEGES.md`);
//! * [`endgame`] — концовки и счёт Q22: военная / императорская / малая победа, поражение, отставка,
//!   статистика и очки `CScoreWnd`, срок автосохранения (`docs/ENDGAMES.md`).

pub mod ai;
pub mod ai_battle;
pub mod ai_court;
pub mod ai_econ;
pub mod ai_eval;
pub mod ai_military;
pub mod ai_missions;
pub mod ai_plan;
pub mod ai_sea;
pub mod army;
pub mod army_map;
pub mod army_nav;
pub mod army_world;
pub mod battle;
pub mod battle_hold;
pub mod battle_land;
pub mod battle_nav;
pub mod battle_rt;
pub mod battle_rt_world;
pub mod battle_sea;
pub mod battle_world;
pub mod clock;
pub mod court;
pub mod diplomacy;
pub mod diplomacy_ai;
pub mod diplomacy_eval;
pub mod diplomacy_world;
pub mod economy;
pub mod elections;
pub mod elections_world;
pub mod endgame;
pub mod events;
pub mod events_quests;
pub mod events_rel;
pub mod events_text;
pub mod events_unite;
pub mod family;
pub mod family_world;
pub mod features;
pub mod goods;
pub mod happiness;
pub mod knights;
pub mod knights_skills;
pub mod knights_spies;
pub mod knights_world;
pub mod power;
pub mod rebels;
pub mod religion;
pub mod religion_world;
pub mod rng;
pub mod save;
pub mod siege;
pub mod siege_world;
pub mod spies;
pub mod spies_ai;
pub mod spies_world;
pub mod tables;
pub mod town;
pub mod treasury;
pub mod unrest;
pub mod world;
pub mod zones;

pub use economy::{Balance, PietyBook, SimConfig};
pub use knights::{KnightSources, KnightTables};
pub use tables::{SimSources, SimTables};
pub use world::{ActionError, SimEvent, SimWorld};

#[cfg(test)]
mod ai_battle_tests;
#[cfg(test)]
mod ai_court_tests;
#[cfg(test)]
mod ai_sea_tests;
#[cfg(test)]
mod ai_tests;
#[cfg(test)]
mod army_tests;
#[cfg(test)]
mod battle_hold_tests;
#[cfg(test)]
mod battle_land_tests;
#[cfg(test)]
mod battle_rt_tests;
#[cfg(test)]
mod battle_sea_tests;
#[cfg(test)]
mod battle_tests;
#[cfg(test)]
mod diplomacy_tests;
#[cfg(test)]
mod elections_tests;
#[cfg(test)]
mod endgame_tests;
#[cfg(test)]
mod events_tests;
#[cfg(test)]
mod family_tests;
#[cfg(test)]
mod knights_tests;
#[cfg(test)]
mod rebels_tests;
#[cfg(test)]
mod religion_tests;
#[cfg(test)]
mod save_tests;
#[cfg(test)]
mod siege_tests;
#[cfg(test)]
mod spies_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unrest_tests;
