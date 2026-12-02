//! The player's messages: what the client wants, and where the player is.
//!
//! These are the messages that make the server the **owner** of the
//! player. The client sends what it *wants* to do and the server answers
//! with where the player *is*; the client reconciles toward that answer
//! instead of trusting its own guess.
//!
//! The format is as dull as the chunk format, on purpose: little
//! endian, fixed size, versioned by a magic number. A message that can
//! be read in a hex dump is a message that can be debugged when it does
//! misbehave, and these are the messages that misbehave when the
//! reconciliation is wrong.

use serde::{Deserialize, Serialize};

use crate::protocol::{Cursor, WireError};

/// The magic number at the head of an input message.
pub const INPUT_MAGIC: &[u8; 4] = b"WPI1";
/// The magic number at the head of a state message.
pub const STATE_MAGIC: &[u8; 4] = b"WPS1";
/// The magic number at the head of a roster message.
pub const ROSTER_MAGIC: &[u8; 4] = b"WPR1";

/// How many bytes one encoded input takes.
///
/// The inputs travel in a run rather than one at a time: a client
/// sends the inputs it has produced since the last time it spoke, and
/// the server works through them one tick at a time.
pub const INPUT_BYTES: usize = 17;

/// Encode a run of inputs, one after another.
pub fn encode_inputs(inputs: &[PlayerInput]) -> Vec<u8> {
    let mut out = Vec::with_capacity(inputs.len() * INPUT_BYTES);
    for input in inputs {
        out.extend_from_slice(&input.encode());
    }
    out
}

/// Decode a run of inputs, one after another.
pub fn decode_inputs(bytes: &[u8]) -> Result<Vec<PlayerInput>, WireError> {
    if !bytes.len().is_multiple_of(INPUT_BYTES) {
        return Err(WireError::Truncated);
    }
    let mut out = Vec::with_capacity(bytes.len() / INPUT_BYTES);
    for chunk in bytes.chunks_exact(INPUT_BYTES) {
        out.push(PlayerInput::decode(chunk)?);
    }
    Ok(out)
}

/// What the client tells the server the player wants to do.
///
/// This is a *wish*, not a movement: it says which way the player wants
/// to walk, and the world decides what actually happens. The client
/// never sends a position — a client that told the server where it was
/// would be the authority wearing the server's coat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerInput {
    /// The client's own number for this input.
    ///
    /// It counts up and never repeats, so the server can say which
    /// input it has consumed and the client can tell which of its own
    /// inputs the server has not seen yet. That is the whole basis of
    /// the reconciliation: the server's answer names the input it was
    /// computed from, and the client replays the ones after it.
    pub seq: u32,
    /// The direction the player wants to walk, in the horizontal plane.
    pub wish: [f32; 2],
    /// Whether the player wants to jump.
    pub jump: bool,
    /// Whether the player is sprinting.
    pub sprint: bool,
}

impl PlayerInput {
    /// Encode the input.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(17);
        out.extend_from_slice(INPUT_MAGIC);
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&self.wish[0].to_le_bytes());
        out.extend_from_slice(&self.wish[1].to_le_bytes());
        out.push(flag(self.jump, self.sprint));
        out
    }

    /// Decode an input.
    pub fn decode(bytes: &[u8]) -> Result<PlayerInput, WireError> {
        let mut cursor = Cursor::new(bytes);
        if cursor.take(4)? != INPUT_MAGIC {
            return Err(WireError::BadMagic);
        }
        let seq = u32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
        let wish_x = f32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
        let wish_z = f32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
        let flags = cursor.take(1)?[0];
        Ok(PlayerInput {
            seq,
            wish: [wish_x, wish_z],
            jump: flags & 1 != 0,
            sprint: flags & 2 != 0,
        })
    }
}

/// Where the player actually is, according to the server.
///
/// This is the answer the client reconciles toward. It carries the
/// velocity and the grounded flag as well as the position, because the
/// client rewinds its prediction to this state and replays the inputs
/// the server has not seen — and a replay that starts from the right
/// place but the wrong speed is not a replay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerState {
    /// The server's tick this state was computed on.
    pub tick: u64,
    /// The last input the server consumed to produce this state.
    ///
    /// The client uses this to know which of its own inputs are still
    /// in flight, and replays exactly those.
    pub last_input: u32,
    /// Where the player's **feet** are.
    pub position: [f32; 3],
    /// The player's velocity.
    pub velocity: [f32; 3],
    /// Whether the player was on the ground.
    pub grounded: bool,
}

impl PlayerState {
    /// Encode the state.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(41);
        out.extend_from_slice(STATE_MAGIC);
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.last_input.to_le_bytes());
        for value in self.position {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for value in self.velocity {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.push(if self.grounded { 1 } else { 0 });
        out
    }

    /// Decode a state.
    pub fn decode(bytes: &[u8]) -> Result<PlayerState, WireError> {
        let mut cursor = Cursor::new(bytes);
        if cursor.take(4)? != STATE_MAGIC {
            return Err(WireError::BadMagic);
        }
        let tick = u64::from_le_bytes(cursor.take(8)?.try_into().unwrap());
        let last_input = u32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
        let mut position = [0.0f32; 3];
        for value in position.iter_mut() {
            *value = f32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
        }
        let mut velocity = [0.0f32; 3];
        for value in velocity.iter_mut() {
            *value = f32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
        }
        let grounded = cursor.take(1)?[0] != 0;
        Ok(PlayerState {
            tick,
            last_input,
            position,
            velocity,
            grounded,
        })
    }
}

/// One other player, as the server sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemotePlayer {
    /// The server's number for that player.
    pub id: u32,
    /// Where that player's **feet** are.
    pub position: [f32; 3],
}

/// Every other player in the session.
///
/// The roster is the other half of the authority model: the server owns
/// every player, so a client learns where the others are from the server
/// and not from another client. A client that heard another client's
/// position would be trusting a thing it cannot check.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerRoster {
    pub players: Vec<RemotePlayer>,
}

impl PlayerRoster {
    /// Encode the roster.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(6 + self.players.len() * 16);
        out.extend_from_slice(ROSTER_MAGIC);
        out.extend_from_slice(&(self.players.len() as u16).to_le_bytes());
        for player in &self.players {
            out.extend_from_slice(&player.id.to_le_bytes());
            for value in player.position {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out
    }

    /// Decode a roster.
    pub fn decode(bytes: &[u8]) -> Result<PlayerRoster, WireError> {
        let mut cursor = Cursor::new(bytes);
        if cursor.take(4)? != ROSTER_MAGIC {
            return Err(WireError::BadMagic);
        }
        let count = u16::from_le_bytes(cursor.take(2)?.try_into().unwrap()) as usize;
        let mut players = Vec::with_capacity(count);
        for _ in 0..count {
            let id = u32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
            let mut position = [0.0f32; 3];
            for value in position.iter_mut() {
                *value = f32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
            }
            players.push(RemotePlayer { id, position });
        }
        Ok(PlayerRoster { players })
    }
}

/// What a client asks for when it joins.
///
/// The client asks for a *place*, not for a position: it says which
/// column of the world it would like to stand in, and the server decides
/// where in that column the player actually starts. The difference is
/// the whole authority model in one field — the client may ask, and the
/// server may answer.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct JoinRequest {
    /// The column the client would like to start in.
    pub x: f32,
    pub z: f32,
    /// How far the server should *lie* about this player's position.
    ///
    /// This is the negative control: a switch that turns the authority
    /// off, so the authority can be proved. It shifts the **published**
    /// position and not the simulation, so the server still simulates
    /// the truth and simply reports something else — which is exactly
    /// what a client that does not reconcile looks like.
    #[serde(default)]
    pub desync: f32,
}

/// The server's answer to a join.
///
/// The position is authoritative: the client starts its prediction
/// **here**, not where it thought it was going to start.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct JoinReply {
    /// The server's number for this client.
    pub id: u32,
    /// Where the player's feet are.
    pub position: [f32; 3],
}

/// What a client wants to happen to a block.
///
/// This is a **request**, not a fact. The server owns the world, so the
/// client saying "break that" does not break it: the server applies the
/// edit to the chunk it owns and sends the chunk back, and the client
/// draws what the server decided. A client that edits its own copy
/// would be a client with a world nobody else can see.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct BlockEdit {
    /// The block's x.
    pub x: i32,
    /// The block's y.
    pub y: i32,
    /// The block's z.
    pub z: i32,
    /// The block to put there. Zero is air, which is how a block is
    /// broken.
    pub block: u16,
}

/// The world's revision, and the chunks that changed since the client
/// last looked.
///
/// The revision is the whole trick: a client remembers the revision it
/// has seen and asks for what is newer. The usual answer is an empty
/// list, so the client is not fetching the world again on a timer.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct WorldRevisions {
    /// The world's revision now.
    pub revision: u64,
    /// The chunks that changed, and the revision they changed at.
    pub changed: Vec<ChangedChunk>,
}

/// One chunk that changed.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct ChangedChunk {
    /// The chunk's x.
    pub x: i32,
    /// The chunk's z.
    pub z: i32,
    /// The revision it changed at.
    pub revision: u64,
}

/// The two flag bits an input carries.
fn flag(jump: bool, sprint: bool) -> u8 {
    let mut out = 0u8;
    if jump {
        out |= 1;
    }
    if sprint {
        out |= 2;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(seq: u32) -> PlayerInput {
        PlayerInput {
            seq,
            wish: [0.5, -0.25],
            jump: true,
            sprint: false,
        }
    }

    #[test]
    fn an_input_round_trips() {
        let original = input(42);
        let back = PlayerInput::decode(&original.encode()).unwrap();
        assert_eq!(back, original);
    }

    #[test]
    fn the_flags_survive_the_round_trip() {
        for (jump, sprint) in [(false, false), (true, false), (false, true), (true, true)] {
            let original = PlayerInput {
                seq: 1,
                wish: [0.0, 0.0],
                jump,
                sprint,
            };
            let back = PlayerInput::decode(&original.encode()).unwrap();
            assert_eq!(back.jump, jump);
            assert_eq!(back.sprint, sprint);
        }
    }

    #[test]
    fn a_truncated_input_is_refused_not_misread() {
        let bytes = input(7).encode();
        for cut in 1..bytes.len() {
            assert!(
                PlayerInput::decode(&bytes[..cut]).is_err(),
                "an input cut to {cut} bytes was read as valid"
            );
        }
    }

    #[test]
    fn a_message_that_is_not_an_input_is_refused() {
        let bytes = b"NOPE and then some";
        assert_eq!(PlayerInput::decode(bytes), Err(WireError::BadMagic));
    }

    #[test]
    fn a_state_round_trips() {
        let original = PlayerState {
            tick: 1234,
            last_input: 99,
            position: [1.5, 22.0, -3.25],
            velocity: [0.0, -9.81, 4.0],
            grounded: true,
        };
        let back = PlayerState::decode(&original.encode()).unwrap();
        assert_eq!(back, original);
    }

    #[test]
    fn a_truncated_state_is_refused() {
        let bytes = PlayerState {
            tick: 1,
            last_input: 1,
            position: [0.0; 3],
            velocity: [0.0; 3],
            grounded: false,
        }
        .encode();
        for cut in 1..bytes.len() {
            assert!(
                PlayerState::decode(&bytes[..cut]).is_err(),
                "a state cut to {cut} bytes was read as valid"
            );
        }
    }

    #[test]
    fn a_roster_round_trips() {
        let original = PlayerRoster {
            players: vec![
                RemotePlayer {
                    id: 3,
                    position: [1.0, 2.0, 3.0],
                },
                RemotePlayer {
                    id: 4,
                    position: [-1.0, 20.0, 8.0],
                },
            ],
        };
        let back = PlayerRoster::decode(&original.encode()).unwrap();
        assert_eq!(back, original);
    }

    #[test]
    fn an_empty_roster_round_trips() {
        let original = PlayerRoster::default();
        let back = PlayerRoster::decode(&original.encode()).unwrap();
        assert!(back.players.is_empty());
    }

    #[test]
    fn a_roster_with_a_bad_count_is_refused() {
        let mut bytes = PlayerRoster::default().encode();
        // Claim two players, but carry none.
        bytes[4..6].copy_from_slice(&2u16.to_le_bytes());
        assert_eq!(PlayerRoster::decode(&bytes), Err(WireError::Truncated));
    }

    #[test]
    fn a_run_of_inputs_round_trips() {
        let inputs: Vec<PlayerInput> = (0..5)
            .map(|i| PlayerInput {
                seq: i,
                wish: [i as f32, -(i as f32)],
                jump: i % 2 == 0,
                sprint: i % 3 == 0,
            })
            .collect();
        let bytes = encode_inputs(&inputs);
        assert_eq!(bytes.len(), inputs.len() * INPUT_BYTES);
        assert_eq!(decode_inputs(&bytes).unwrap(), inputs);
    }

    #[test]
    fn a_run_of_inputs_with_a_missing_byte_is_refused() {
        let bytes = encode_inputs(&[input(1), input(2)]);
        assert_eq!(
            decode_inputs(&bytes[..bytes.len() - 1]),
            Err(WireError::Truncated)
        );
    }

    #[test]
    fn a_join_request_defaults_to_no_desync() {
        // The desync is a diagnostic switch, so a client that does not
        // know about it must still be able to join.
        let request: JoinRequest = serde_json::from_str(r#"{"x": 8.0, "z": 8.0}"#).unwrap();
        assert_eq!(request.desync, 0.0);
    }
}
