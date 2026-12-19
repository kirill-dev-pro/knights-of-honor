//! Эффекты 23 навыков маршала: сводка бонусов армии по навыкам и уровням (`skills.json`).
//!
//! Числа — параметры уровней 1…3 из `skills.in2` (`P1`…`P3`, у лучников/адмирала ещё `P4`…`P6`,
//! у грабителя `P4`…`P7` — добыча на уровнях 0…3). Потребители: карта (скорость, провизия,
//! грабёж — Q14), бой (боевой дух, атака, урон, выносливость, лечение — Q15), осада (машины,
//! потери — Q15). Здесь только расчёт: `SimWorld::marshal_bonuses` отдаёт готовую сводку.

use super::court::Knight;
use super::knights::{KnightTables, Skill};

/// Осадные машины, которые армия может везти (Инженерия 0…3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SiegeEngines {
    pub ladders: bool,
    pub ballista: bool,
    pub ram: bool,
    pub catapult: bool,
    pub trebuchet: bool,
}

impl SiegeEngines {
    /// 0 — только лестницы; 1 — баллисты и тараны; 2 — катапульты; 3 — требюше.
    pub fn for_level(level: u8) -> Self {
        Self {
            ladders: true,
            ballista: level >= 1,
            ram: level >= 1,
            catapult: level >= 2,
            trebuchet: level >= 3,
        }
    }
}

/// Род войск для навыков-«мастерств» (опыт отрядов быстрее).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnitClass {
    Sword,
    Archer,
    Spear,
    Cavalry,
}

/// Обстоятельства боя для расчёта боевого духа и атаки.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BattleContext {
    /// Бой на чужой земле (Завоеватель).
    pub enemy_territory: bool,
    /// Бой на море (Адмирал).
    pub at_sea: bool,
    /// Противник другой веры (Фанатик).
    pub vs_other_religion: bool,
    /// Ночная атака (Ночной охотник).
    pub night: bool,
    /// Против повстанцев (Железный кулак).
    pub vs_rebels: bool,
    /// Штурм лагеря / укреплённого лагеря, высадка, переправа (Тактика).
    pub tactical: bool,
}

/// Сводка бонусов армии маршала.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarshalBonuses {
    /// Отец солдатам: + к боевому духу своих.
    pub morale: i64,
    /// Грозный: − к боевому духу врага (отрицательное число).
    pub enemy_morale: i64,
    /// Завоеватель: + к духу на вражеской земле.
    pub morale_enemy_land: i64,
    /// Адмирал: + к духу на море (`P4`…`P6`) и преимущество в морском бою, % (`P1`…`P3`).
    pub morale_at_sea: i64,
    pub sea_battle_pct: i64,
    /// Адмирал: скорость на море, % — параметры берутся у Стратега (комментарий `skills.in2`).
    pub sea_speed_pct: i64,
    /// Адмирал: армия может строить корабли (флаг `ADMIRAL_SHIPS`, проверить в Q23c).
    pub can_build_ships: bool,
    /// Фанатик: + к духу против иноверцев.
    pub morale_vs_infidels: i64,
    /// Мастерства: + к опыту отрядов, % (мечники, лучники, копейщики, конница).
    pub unit_xp_pct: [i64; 4],
    /// Лучник: + выстрелов, %; на 3-м уровне лучники не бьют своих.
    pub arrows_pct: i64,
    pub archers_no_friendly_fire: bool,
    /// Учёность: + к опыту самого маршала, %.
    pub knight_xp_pct: i64,
    /// Баллистика: + к урону осадных орудий и стрелков, %.
    pub ranged_damage_pct: i64,
    /// Стратег: + к скорости на карте, %.
    pub map_speed_pct: i64,
    /// Лекарь: доля потерь, которая возвращается после победы, %.
    pub recover_pct: i64,
    /// Грабитель: скорость грабежа, % и добыча, золото (уровни 0…3).
    pub plunder_speed_pct: i64,
    pub plunder_gold: i64,
    /// Тактика: преимущество атаки/обороны в лагере, высадке, на переправе, %; укреплённый лагерь.
    pub tactics_pct: i64,
    pub can_fortify: bool,
    /// Снабженец: − к расходу провизии, %.
    pub food_use_cut_pct: i64,
    /// Осадное дело: − к потерям при осаде, %.
    pub siege_attrition_cut_pct: i64,
    /// Инженерия: машины.
    pub engines: SiegeEngines,
    /// Рыцарские турниры: + к атаке гвардии маршала, %.
    pub guard_attack_pct: i64,
    /// Выносливость: + к выносливости отрядов, %.
    pub stamina_pct: i64,
    /// Ночной охотник: + к атаке ночью, %.
    pub night_attack_pct: i64,
    /// Железный кулак: + к атаке против повстанцев, %.
    pub rebels_attack_pct: i64,
    /// Маневры: + к скорости отрядов в бою, пикс/с.
    pub battle_speed: i64,
}

impl MarshalBonuses {
    pub fn of(t: &KnightTables, k: &Knight) -> Self {
        let lv = |s: Skill| k.skill_level(s);
        let at = |s: Skill| t.skill(s).at(lv(s));
        let p = |s: Skill, n: usize| t.skill(s).p(n);
        let admiral = lv(Skill::Admiral);
        let archer = lv(Skill::Archer);
        let enforcer = lv(Skill::Enforcer);
        Self {
            morale: at(Skill::Leadership),
            enemy_morale: at(Skill::Dread),
            morale_enemy_land: at(Skill::Conqueror),
            morale_at_sea: if admiral > 0 {
                p(Skill::Admiral, 3 + admiral as usize)
            } else {
                0
            },
            sea_battle_pct: at(Skill::Admiral),
            sea_speed_pct: t.skill(Skill::Strategist).at(admiral),
            can_build_ships: admiral > 0,
            morale_vs_infidels: at(Skill::Fanatic),
            unit_xp_pct: [
                at(Skill::Swordsman),
                at(Skill::Archer),
                at(Skill::Spearman),
                at(Skill::Cavalry),
            ],
            arrows_pct: if archer > 0 {
                p(Skill::Archer, 3 + archer as usize)
            } else {
                0
            },
            archers_no_friendly_fire: archer >= 3,
            knight_xp_pct: at(Skill::Learning),
            ranged_damage_pct: at(Skill::Ballistics),
            map_speed_pct: at(Skill::Strategist),
            recover_pct: at(Skill::Healer),
            plunder_speed_pct: at(Skill::Enforcer),
            plunder_gold: p(Skill::Enforcer, 4 + enforcer as usize),
            tactics_pct: at(Skill::Tactics),
            can_fortify: lv(Skill::Tactics) > 0,
            food_use_cut_pct: at(Skill::Logistics),
            siege_attrition_cut_pct: at(Skill::Siegecraft),
            engines: SiegeEngines::for_level(lv(Skill::Engineering)),
            guard_attack_pct: at(Skill::Jousting),
            stamina_pct: at(Skill::Endurance),
            night_attack_pct: at(Skill::Stalker),
            rebels_attack_pct: at(Skill::IronFist),
            battle_speed: at(Skill::Manoeuvre),
        }
    }

    /// Прибавка к боевому духу своей армии в этих обстоятельствах.
    pub fn morale_in(&self, ctx: BattleContext) -> i64 {
        let mut m = self.morale;
        if ctx.enemy_territory {
            m += self.morale_enemy_land;
        }
        if ctx.at_sea {
            m += self.morale_at_sea;
        }
        if ctx.vs_other_religion {
            m += self.morale_vs_infidels;
        }
        m
    }

    /// Прибавка к атаке всех отрядов, % (без гвардии — у неё ещё `guard_attack_pct`).
    pub fn attack_pct_in(&self, ctx: BattleContext) -> i64 {
        let mut a = 0;
        if ctx.night {
            a += self.night_attack_pct;
        }
        if ctx.vs_rebels {
            a += self.rebels_attack_pct;
        }
        if ctx.tactical {
            a += self.tactics_pct;
        }
        if ctx.at_sea {
            a += self.sea_battle_pct;
        }
        a
    }

    pub fn unit_xp_pct(&self, class: UnitClass) -> i64 {
        self.unit_xp_pct[class as usize]
    }

    /// Опыт маршала с поправкой Учёности: `xp × (100 + learning) / 100`.
    pub fn scaled_xp(&self, xp: u32) -> u32 {
        (xp as i64 * (100 + self.knight_xp_pct) / 100) as u32
    }
}
