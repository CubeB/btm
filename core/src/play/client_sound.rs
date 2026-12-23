//! The sounds that the client scripts play (`specs/client-lua.md`, section 4.3, `Client.sound`), as the host's mixer gets them. They are the
//! player's machine's own: nothing here is read by the match, hashed or recorded.
use std::sync::Arc;

/// The samples of a sound, interleaved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pcm {
    pub rate: u32,
    pub channels: usize,
    pub data: Vec<i16>,
}

/// A sound that a script starts in the frame, in `Packet::client_sounds`. `volume` is an amplitude from 0 to 1, under the player's volume of
/// the effects; `place` is from the view's middle, as the x and z of a `play` line of the sound log.
#[derive(Clone, Debug, PartialEq)]
pub struct ClientSound {
    pub sound: Arc<Pcm>,
    pub volume: f32,
    pub place: Option<(i32, i32)>,
}
