//! The sound requests: the table, the files layer, the counts that a request makes and `stop_all`.

use host_window::requests::*;
use host_window::state::{audio, lock};

fn wave(samples: &[u8]) -> Vec<u8> {
    let mut v = b"RIFF".to_vec();
    v.extend_from_slice(&(36 + samples.len() as u32).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    for x in [1u16, 1] {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v.extend_from_slice(&11025u32.to_le_bytes());
    v.extend_from_slice(&11025u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&8u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    v.extend_from_slice(samples);
    v
}

#[test]
fn requests_reach_the_mixer() {
    let dir = std::env::temp_dir().join(format!("btm-sound-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("sounds")).unwrap();
    std::fs::create_dir_all(dir.join("maps")).unwrap();
    // Long enough that no voice has ended when the counts are read.
    std::fs::write(dir.join("sounds/beep.WAV"), wave(&vec![0xFF; 110_250])).unwrap();
    std::fs::write(dir.join("sounds/other.WAV"), wave(&vec![0x80; 110_250])).unwrap();
    let mut map = vec![0u8; 12];
    map[4..8].copy_from_slice(&224i32.to_le_bytes());
    map[8..12].copy_from_slice(&102i32.to_le_bytes());
    std::fs::write(dir.join("maps/The Pass.tnt"), map).unwrap();
    set_game_dir(&dir);
    set_sound_table(
        &[
            (Some("BEEP".into()), "beep.wav".into()),
            (None, "other.wav".into()),
            (Some("Missing".into()), "nothing.wav".into()),
        ],
        "",
    );
    assert!(set_map("The Pass"));

    let counted = || lock(&audio().mixer).counted_starts();
    sound_request("play", "beep", -585, None, "");
    sound_request("play", "BEEP", -585, Some((100, 0, 200)), "");
    assert_eq!(counted(), 2);
    sound_request("play", "other.wav", -585, None, "");
    assert_eq!(
        counted(),
        3,
        "an entry with no logical name is found by its file name"
    );
    sound_request("play", "nothing", -585, None, "");
    sound_request("play", "Missing", -585, None, "");
    assert_eq!(
        counted(),
        3,
        "a name the table lacks is no request; an entry with no readable file plays nothing"
    );
    sound_request("loop", "beep", -585, None, "");
    sound_request("loop", "beep", -585, None, "");
    assert_eq!(counted(), 4, "a second looping sound is not heard");
    set_mixing_voices(4);
    sound_request("play", "beep", -585, None, "");
    assert_eq!(
        counted(),
        4,
        "the oldest start that does not loop is cut for room"
    );
    sound_request("play_file", "beep.WAV", -585, None, "");
    assert_eq!(counted(), 4);
    sound_request("stop_all", "-", 0, None, "");
    assert_eq!(counted(), 0);
    assert_eq!(lock(&audio().mixer).voices_playing(), 0);

    stream_request("sounds/other.WAV");
    assert!(lock(&audio().mixer).stream_playing());
    sound_request("stop_stream", "-", 0, None, "");
    assert!(!lock(&audio().mixer).stream_playing());
    // The table holds 255 entries at most (host-display Q6.9).
    let many: Vec<(Option<String>, String)> = (0..300)
        .map(|i| (Some(format!("n{i}")), "beep.wav".to_string()))
        .collect();
    set_sound_table(&many, "");
    assert!(lock(&audio().mixer).lookup("n254").is_some());
    assert!(lock(&audio().mixer).lookup("n255").is_none());
    std::fs::remove_dir_all(&dir).ok();
}
