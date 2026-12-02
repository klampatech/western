//! Reconciling the client's prediction against the server's answer.
//!
//! The client predicts the local player so that the camera moves the
//! instant a key is pressed. That prediction is a **guess**, and a
//! guess that is never checked is a second source of truth — which is
//! exactly what the spec's "the client holds no authoritative state"
//! check is about.
//!
//! So the client keeps the record of what it sent and where it thought
//! each input would put the player. When the server answers, the client
//! compares like with like, rewinds to the server's answer, and replays
//! the inputs the server has not seen yet. The prediction is
//! **corrected**; it is never replaced, because a prediction that is
//! replaced is a prediction that is not predicting.

use std::collections::VecDeque;

use western_core::player::PlayerInput;

/// How far apart the client's prediction and the server's answer can be
/// before the client stops easing the difference away and simply jumps
/// to the server's answer.
///
/// Past this distance the difference is not lag and rounding: it is the
/// world being different on the two sides, and a player who is three
/// blocks inside a wall cannot be eased out of it.
pub const SNAP_DISTANCE: f32 = 2.0;

/// How quickly the camera eases toward the corrected position, per
/// second.
///
/// The correction itself is instant — the physics is the server's truth
/// from the moment it arrives. What is eased is the **camera**, so that
/// a small correction does not read as a jolt.
pub const EASE_RATE: f32 = 12.0;

/// One input, and where the client's own prediction put the player
/// after it.
#[derive(Clone, Copy, Debug)]
pub struct SentInput {
    /// The input itself.
    pub input: PlayerInput,
    /// The player's feet, as the client predicted them.
    pub predicted: [f32; 3],
}

/// The client's record of the inputs it has sent.
#[derive(Clone, Debug, Default)]
pub struct InputHistory {
    sent: VecDeque<SentInput>,
    /// The last input the server said it had consumed.
    acknowledged: u32,
    /// Where the client's own prediction put the player after the
    /// acknowledged input.
    ///
    /// The prediction is kept after the input is dropped, because the
    /// comparison against the server's answer is made *after* the
    /// input has been acknowledged — and a prediction that cannot be
    /// found cannot be compared.
    acknowledged_at: Option<[f32; 3]>,
    /// How many inputs the client has produced.
    produced: u32,
}

impl InputHistory {
    /// The client has produced an input and applied it.
    ///
    /// The prediction is kept with the input, because the comparison
    /// the reconciliation makes is between *the client's own answer for
    /// an input* and *the server's answer for the same input*. Anything
    /// else compares two different moments.
    pub fn record(&mut self, input: PlayerInput, predicted: [f32; 3]) {
        self.produced = self.produced.max(input.seq);
        self.sent.push_back(SentInput { input, predicted });
    }

    /// The last input the client produced.
    pub fn produced(&self) -> u32 {
        self.produced
    }

    /// The last input the server has confirmed.
    pub fn acknowledged(&self) -> u32 {
        self.acknowledged
    }

    /// How many inputs are still in flight.
    pub fn in_flight(&self) -> usize {
        self.sent.len()
    }

    /// The server says it has consumed everything up to `seq`.
    ///
    /// Returns the inputs that are still in flight: the ones the
    /// client has to replay.
    pub fn acknowledge(&mut self, seq: u32) -> Vec<SentInput> {
        while let Some(front) = self.sent.front() {
            if front.input.seq > seq {
                break;
            }
            self.acknowledged = front.input.seq;
            self.acknowledged_at = Some(front.predicted);
            self.sent.pop_front();
        }
        self.sent.iter().copied().collect()
    }

    /// Where the client's own prediction put the player after the input
    /// numbered `seq`.
    ///
    /// The acknowledged input's prediction is kept after the input
    /// itself is dropped, so the comparison against the server's answer
    /// can still be made after the acknowledgement.
    pub fn predicted_at(&self, seq: u32) -> Option<[f32; 3]> {
        if let Some(found) = self
            .sent
            .iter()
            .find(|sent| sent.input.seq == seq)
            .map(|sent| sent.predicted)
        {
            return Some(found);
        }
        if seq == self.acknowledged {
            return self.acknowledged_at;
        }
        None
    }

    /// The client's own answer for an input changed.
    ///
    /// A correction rewinds the player and replays the inputs the
    /// server has not seen. The replay produces *new* answers for those
    /// inputs, and the record has to say so: a record that kept the
    /// answers from before the correction would measure every later
    /// disagreement against a trajectory the client has already
    /// abandoned, and the error would never come back down.
    pub fn repredict(&mut self, seq: u32, position: [f32; 3]) {
        if let Some(entry) = self.sent.iter_mut().find(|sent| sent.input.seq == seq) {
            entry.predicted = position;
        }
    }
}

/// What the client did about a difference between its prediction and the
/// server's answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reconciliation {
    /// The client's prediction and the server's answer agree.
    Agreed,
    /// The difference was small, and the camera is easing it away.
    Eased { error: f32 },
    /// The difference was too big to ease: the client jumped to the
    /// server's answer.
    Snapped { error: f32 },
    /// The client heard the server and did nothing about it.
    ///
    /// This is the negative control: the switch that turns the
    /// reconciliation off, so the reconciliation can be proved. With it
    /// off the client's own guess is the only truth the player has,
    /// and the two drift apart.
    Ignored { error: f32 },
}

/// Decide what to do about a difference of `error` blocks.
pub fn decide(error: f32) -> Reconciliation {
    if error <= 0.001 {
        Reconciliation::Agreed
    } else if error <= SNAP_DISTANCE {
        Reconciliation::Eased { error }
    } else {
        Reconciliation::Snapped { error }
    }
}

/// How far apart two points are.
pub fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// The camera's offset from the player, while a correction eases away.
///
/// The offset is not an error: it is the *shift* a correction caused,
/// held so that the camera does not jump when the physics does.
#[derive(Clone, Copy, Debug, Default)]
pub struct CameraOffset {
    offset: [f32; 3],
}

impl CameraOffset {
    /// A correction moved the player by `shift`; the camera eases
    /// toward it rather than jumping.
    pub fn shifted(&mut self, shift: [f32; 3]) {
        for (value, add) in self.offset.iter_mut().zip(shift) {
            *value += add;
        }
    }

    /// The camera's offset right now.
    pub fn get(&self) -> [f32; 3] {
        self.offset
    }

    /// The offset eases away over time.
    pub fn decay(&mut self, delta_seconds: f32) {
        let factor = (-EASE_RATE * delta_seconds.min(0.25)).exp();
        for value in self.offset.iter_mut() {
            *value *= factor;
        }
    }

    /// Put the camera back where the player is.
    pub fn clear(&mut self) {
        self.offset = [0.0; 3];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(seq: u32) -> PlayerInput {
        PlayerInput {
            seq,
            wish: [1.0, 0.0],
            jump: false,
            sprint: false,
        }
    }

    #[test]
    fn the_history_keeps_the_prediction_with_the_input() {
        let mut history = InputHistory::default();
        history.record(input(1), [1.0, 2.0, 3.0]);
        history.record(input(2), [4.0, 5.0, 6.0]);

        assert_eq!(history.predicted_at(1), Some([1.0, 2.0, 3.0]));
        assert_eq!(history.predicted_at(2), Some([4.0, 5.0, 6.0]));
        assert_eq!(history.predicted_at(3), None);
        assert_eq!(history.produced(), 2);
    }

    #[test]
    fn acknowledging_drops_the_inputs_the_server_has_consumed() {
        let mut history = InputHistory::default();
        for seq in 1..=5 {
            history.record(input(seq), [seq as f32, 0.0, 0.0]);
        }

        let pending = history.acknowledge(3);
        assert_eq!(pending.len(), 2, "two inputs are still in flight");
        assert_eq!(pending[0].input.seq, 4);
        assert_eq!(pending[1].input.seq, 5);
        assert_eq!(history.acknowledged(), 3);
        assert_eq!(history.in_flight(), 2);
    }

    #[test]
    fn acknowledging_nothing_keeps_everything_in_flight() {
        let mut history = InputHistory::default();
        history.record(input(1), [0.0; 3]);
        let pending = history.acknowledge(0);
        assert_eq!(pending.len(), 1);
        assert_eq!(history.acknowledged(), 0);
    }

    #[test]
    fn acknowledging_an_input_the_client_never_sent_is_harmless() {
        let mut history = InputHistory::default();
        history.record(input(1), [0.0; 3]);
        // The server cannot be ahead of the client, but a client that
        // reloaded must not fall over when it is.
        let pending = history.acknowledge(99);
        assert!(pending.is_empty());
        assert_eq!(history.in_flight(), 0);
    }

    #[test]
    fn a_small_difference_is_eased_and_a_big_one_snaps() {
        assert_eq!(decide(0.0), Reconciliation::Agreed);
        assert_eq!(decide(0.5), Reconciliation::Eased { error: 0.5 });
        assert_eq!(
            decide(SNAP_DISTANCE),
            Reconciliation::Eased {
                error: SNAP_DISTANCE
            }
        );
        assert_eq!(
            decide(SNAP_DISTANCE + 0.1),
            Reconciliation::Snapped {
                error: SNAP_DISTANCE + 0.1
            }
        );
    }

    #[test]
    fn the_offset_eases_away_and_never_grows() {
        let mut offset = CameraOffset::default();
        offset.shifted([1.0, 0.0, 0.0]);
        assert_eq!(offset.get(), [1.0, 0.0, 0.0]);

        offset.decay(0.1);
        let after = offset.get()[0];
        assert!(after < 1.0 && after > 0.0, "the offset is {after}");

        for _ in 0..100 {
            offset.decay(0.05);
        }
        assert!(offset.get()[0].abs() < 0.001, "the offset went away");
    }

    #[test]
    fn a_cleared_offset_is_zero() {
        let mut offset = CameraOffset::default();
        offset.shifted([3.0, 1.0, -2.0]);
        offset.clear();
        assert_eq!(offset.get(), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn the_distance_between_two_places_is_the_distance() {
        assert_eq!(distance([0.0, 0.0, 0.0], [3.0, 4.0, 0.0]), 5.0);
        assert_eq!(distance([1.0, 2.0, 3.0], [1.0, 2.0, 3.0]), 0.0);
    }

    #[test]
    fn a_corrected_answer_replaces_the_answer_it_corrected() {
        // A correction rewinds the player and replays the inputs the
        // server has not seen. The replay produces new answers, and the
        // record has to hold them: a record that kept the old answers
        // would measure every later disagreement against a trajectory
        // the client has already abandoned.
        let mut history = InputHistory::default();
        for seq in 1..=3 {
            history.record(input(seq), [seq as f32, 0.0, 0.0]);
        }

        history.repredict(2, [20.0, 0.0, 0.0]);
        assert_eq!(
            history.predicted_at(2),
            Some([20.0, 0.0, 0.0]),
            "the record still holds the answer from before the correction"
        );
        assert_eq!(
            history.predicted_at(3),
            Some([3.0, 0.0, 0.0]),
            "an answer that was not corrected is left alone"
        );
    }
}
