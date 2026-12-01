/// The simulation runs at a fixed rate so that the server and every
/// client agree on what happened when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickRate {
    pub ticks_per_second: u32,
}

impl TickRate {
    pub const DEFAULT: TickRate = TickRate {
        ticks_per_second: 60,
    };

    /// The length of one tick in seconds.
    pub fn tick_seconds(&self) -> f32 {
        1.0 / self.ticks_per_second as f32
    }
}

/// A monotonically increasing simulation tick counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct SimTick(u64);

impl SimTick {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(&self) -> u64 {
        self.0
    }

    /// The tick one step after this one.
    pub const fn next(&self) -> Self {
        Self(self.0 + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_advance_by_one() {
        let tick = SimTick::new(41);
        assert_eq!(tick.next(), SimTick::new(42));
        assert_eq!(tick.value(), 41);
    }

    #[test]
    fn tick_rate_converts_to_seconds() {
        assert!((TickRate::DEFAULT.tick_seconds() - 1.0 / 60.0).abs() < f32::EPSILON);
    }
}
