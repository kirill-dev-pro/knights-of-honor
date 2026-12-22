//! Детерминированный RNG ядра: SplitMix64, без зависимостей и без плавающей точки.
//!
//! Мир живёт на одном сиде (`map.ini` Европы: `seed = 0`, по умолчанию берём его же).
//! Каждая подсистема берёт **свой поток** `SimRng::stream(seed, tag, index)`: раскладка провинции 17
//! не зависит от того, в каком порядке обходили 1…16, и добавление новой подсистемы не сдвигает
//! уже записанные раскладки.

/// Метки потоков. Новые — только в конец (значение входит в хеш потока).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
pub enum Stream {
    Features = 1,
    TownLevel = 2,
    TownTemplate = 3,
    ZoneLevels = 4,
    Rebels = 5,
    RebelCheck = 6,
    /// Двор: кандидаты на найм, предложения навыков (Q9).
    Knights = 7,
    /// Двор: внедрение, контрразведка, пытки (Q9).
    Spies = 8,
    /// Королевская семья: таланты, сроки жизни, рождения, наследование, претензии (Q10).
    Family = 9,
    /// Дипломатия: правители, ходы ИИ (Q11).
    Diplomacy = 10,
    /// Армии: бунтовщики, лагеря наёмников (Q14).
    Armies = 11,
    /// Бой: удары, натиск, судьбы маршалов, конец осады (Q15).
    Battle = 12,
    /// Шпионы: миссии, пытки, ИИ-проверки миссий и пленников (Q13).
    SpyMissions = 13,
    /// Вера: обращения, соборы, отлучение, походы, выборы папы, джихад (Q12).
    Religion = 14,
    /// ИИ королевств: экономические и военные ходы (Q21).
    Ai = 15,
    /// Боевой вид Q16: ночь и погода при начале боя.
    BattleView = 16,
    /// Осады Q17: атрит, выбор армий, ИИ-штурм и вылазки (17 — не занят, оставлен).
    Sieges = 18,
    /// Атмосфера Q26: погода стратегической карты (эпоха погоды → ясно / дождь / снег / туман).
    Atmosphere = 19,
    /// Звук Q24: выбор трека музыки состояния (меню / карта / бой) — 20 у концовок Q22.
    Sound = 21,
    /// Realtime-бой Q28: удары, залпы, решения отрядов — свой поток на каждый тик боя.
    BattleRt = 22,
    /// Карта поля боя Q28 (`pick_map`).
    BattleMap = 23,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimRng {
    state: u64,
}

impl SimRng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Независимый поток для (сид, подсистема, номер объекта).
    pub fn stream(seed: u64, tag: Stream, index: u64) -> Self {
        let mut h = Self::new(seed ^ 0x6b6f_685f_7369_6d00); // «koh_sim»
        let a = h.next_u64() ^ (tag as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut h2 = Self::new(a);
        let b = h2.next_u64() ^ index.wrapping_mul(0xd1b5_4a32_d192_ed03);
        Self::new(b)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Равномерно в `0..n` (n > 0). Метод Лемира без деления — детерминирован на всех платформах.
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "below(0)");
        ((self.next_u64() as u128 * n as u128) >> 64) as u64
    }

    /// Равномерно в `lo..=hi`.
    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.below(hi - lo + 1)
    }

    /// Истина с вероятностью `pct`% (0…100; больше 100 — всегда).
    pub fn chance_pct(&mut self, pct: i64) -> bool {
        pct > 0 && (self.below(100) as i64) < pct
    }

    /// Истина с вероятностью `per_mille`‰.
    pub fn chance_per_mille(&mut self, per_mille: i64) -> bool {
        per_mille > 0 && (self.below(1000) as i64) < per_mille
    }

    /// Индекс по весам (сумма > 0). Нулевые веса не выпадают никогда.
    pub fn weighted(&mut self, weights: &[u64]) -> usize {
        let total: u64 = weights.iter().sum();
        assert!(total > 0, "weighted: все веса нулевые");
        let mut r = self.below(total);
        for (i, &w) in weights.iter().enumerate() {
            if r < w {
                return i;
            }
            r -= w;
        }
        unreachable!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_are_stable_and_independent() {
        let mut a = SimRng::stream(0, Stream::Features, 17);
        let mut b = SimRng::stream(0, Stream::Features, 17);
        let mut c = SimRng::stream(0, Stream::Features, 18);
        let (x, y, z) = (a.next_u64(), b.next_u64(), c.next_u64());
        assert_eq!(x, y);
        assert_ne!(x, z);
        // равномерность «на глаз»: 10 000 бросков d6 — каждая грань 1500…1850
        let mut r = SimRng::new(42);
        let mut n = [0u32; 6];
        for _ in 0..10_000 {
            n[r.below(6) as usize] += 1;
        }
        assert!(n.iter().all(|&k| (1500..1850).contains(&k)), "{n:?}");
        assert_eq!(SimRng::new(1).weighted(&[0, 5, 0]), 1);
    }
}
