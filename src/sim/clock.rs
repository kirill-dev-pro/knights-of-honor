//! Игровое время и экономический такт.
//!
//! * Такт казны в данных не записан. PLAN и GRY: 5 с; Q23a: ≈ 5,5 с (артефакт опроса раз в 0,5 с);
//!   Q23b: 5,87 с реального времени при ×1 в VM. **Q23d: в коде — таймер мира 0x1b59, 5000 мс
//!   игрового времени**; 5,87 с — артефакт VM, где игровые часы идут 0,852 от реальных. По умолчанию —
//!   5000 мс (Q5b, `TICK_LENGTH`), масштабируется как 1/скорость, от сложности не зависит.
//!   `difficulty.in2:economy_tick` (60/45/30 с) — такт решений ИИ, не казны.
//! * Скорость игры (Q23b, вопрос 14): Numpad −/+ — ступени **0,5 / 1 / 2 / 4 / 8**. Numpad * (Q23c):
//!   при 1,0 включает **10,0**, при 10,0 — обратно 1,0, с прочих ступеней — сброс на 1,0. Регулятора в
//!   меню нет. (Микроправка Q6: переключатель ×10 по `docs/calibration.md`, вопрос 14.)
//! * Всё целочисленное: время в мс, скорость в процентах — детерминизм между платформами.

/// Q23d: такт казны — 5000 мс игрового времени (таймер мира 0x1b59 в `KoH.exe`).
pub const TICK_MS_DEFAULT: u64 = 5_000;
/// Замер Q23b в VM: 5,87 с реального времени при ×1 (игровые часы VM — 0,852 от реальных).
pub const TICK_MS_VM_Q23B: u64 = 5_870;
/// Такт по PLAN/GRY (до калибровки) — совпал с кодом.
pub const TICK_MS_PLAN: u64 = 5_000;
/// Грубый замер Q23a (опрос раз в 0,5 с).
pub const TICK_MS_CALIBRATED_Q23A: u64 = 5_500;

/// Ступени скорости, % от нормальной (Q23b: 0,5 / 1 / 2 / 4 / 8).
pub const SPEED_STEPS_PCT: [u32; 5] = [50, 100, 200, 400, 800];
const NORMAL_STEP: usize = 1;
/// Q23c: Numpad * при 1,0 — скорость 10,0.
pub const TURBO_PCT: u32 = 1000;

/// Клавиши скорости на стратегической карте (−, +, *).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedKey {
    Slower,
    Faster,
    /// `*` — 1,0 ↔ 10,0; с других ступеней — сброс на 1,0 (Q23b кадр `95`, Q23c).
    Normal,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SimClock {
    /// Игровое время от старта кампании, мс.
    pub game_ms: u64,
    /// Длина экономического такта, игровые мс.
    pub tick_ms: u64,
    /// Номер следующего такта (сколько уже прошло).
    pub ticks: u64,
    speed_step: usize,
    /// Включена скорость 10,0 (Numpad * при 1,0).
    turbo: bool,
    pub paused: bool,
    /// Игровое время, накопленное к следующему такту.
    carry_ms: u64,
}

impl Default for SimClock {
    fn default() -> Self {
        Self::new(TICK_MS_DEFAULT)
    }
}

impl SimClock {
    pub fn new(tick_ms: u64) -> Self {
        assert!(tick_ms > 0, "такт 0 мс");
        Self {
            game_ms: 0,
            tick_ms,
            ticks: 0,
            speed_step: NORMAL_STEP,
            turbo: false,
            paused: false,
            carry_ms: 0,
        }
    }

    pub fn speed_pct(&self) -> u32 {
        if self.turbo {
            TURBO_PCT
        } else {
            SPEED_STEPS_PCT[self.speed_step]
        }
    }

    /// С 10,0 «−» ведёт на верхнюю ступень 8,0, «+» ничего не меняет (интерпретация: в Q23c не мерили).
    pub fn press(&mut self, key: SpeedKey) {
        let top = SPEED_STEPS_PCT.len() - 1;
        if self.turbo {
            self.turbo = false;
            self.speed_step = match key {
                SpeedKey::Slower => top,
                SpeedKey::Faster => {
                    self.turbo = true;
                    top
                }
                SpeedKey::Normal => NORMAL_STEP,
            };
            return;
        }
        match key {
            SpeedKey::Slower => self.speed_step = self.speed_step.saturating_sub(1),
            SpeedKey::Faster => self.speed_step = (self.speed_step + 1).min(top),
            SpeedKey::Normal if self.speed_step == NORMAL_STEP => self.turbo = true,
            SpeedKey::Normal => self.speed_step = NORMAL_STEP,
        }
    }

    /// Прошло `real_ms` реального времени: двигает игровое время с учётом скорости и паузы и
    /// возвращает, сколько экономических тактов наступило.
    pub fn advance_real(&mut self, real_ms: u64) -> u64 {
        self.advance_game(self.scaled(real_ms))
    }

    /// Сколько игрового времени проходит за `real_ms` при нынешних скорости и паузе.
    pub fn scaled(&self, real_ms: u64) -> u64 {
        if self.paused {
            0
        } else {
            real_ms * self.speed_pct() as u64 / 100
        }
    }

    /// Двигает игровое время (уже с учётом скорости). Возвращает число наступивших тактов.
    pub fn advance_game(&mut self, game_ms: u64) -> u64 {
        self.game_ms += game_ms;
        self.carry_ms += game_ms;
        let n = self.carry_ms / self.tick_ms;
        self.carry_ms %= self.tick_ms;
        self.ticks += n;
        n
    }

    /// Сколько игровых мс до следующего такта.
    pub fn until_next_tick(&self) -> u64 {
        self.tick_ms - self.carry_ms
    }

    /// Тактов в игровой минуте (для пересчёта «за такт» → «в минуту»: +50/такт при 5 с = 600/мин).
    pub fn per_minute(&self, per_tick: i64) -> i64 {
        per_tick * 60_000 / self.tick_ms as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Q23c: Numpad * — переключатель 1,0 ↔ 10,0, с прочих ступеней — сброс.
    #[test]
    fn star_toggles_ten() {
        let mut c = SimClock::default();
        c.press(SpeedKey::Normal);
        assert_eq!(c.speed_pct(), TURBO_PCT);
        c.press(SpeedKey::Normal);
        assert_eq!(c.speed_pct(), 100);
        c.press(SpeedKey::Faster);
        c.press(SpeedKey::Normal);
        assert_eq!(c.speed_pct(), 100);
        c.press(SpeedKey::Normal);
        c.press(SpeedKey::Slower);
        assert_eq!(c.speed_pct(), 800);
        assert_eq!(c.advance_real(5_000), 8);
    }
}
