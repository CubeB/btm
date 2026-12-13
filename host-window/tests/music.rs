//! The music device with no audio device: tracks that are files of the game directory, the clock that runs as if the sound
//! were heard, and the notice when a play ends by itself. The files are silent MPEG audio layer III frames made here.

use std::time::{Duration, Instant};

use host_window::input::*;
use host_window::slots::*;

/// `frames` frames of MPEG 1 layer III at 44100 Hz, 128 kbit/s, stereo: 417 bytes each, side information and data all 0.
fn silent_mp3(frames: usize) -> Vec<u8> {
    let mut f = vec![0xFF, 0xFB, 0x90, 0x00];
    f.resize(417, 0);
    f.iter().cycle().take(417 * frames).copied().collect()
}

fn wait_for(kind: u32, ms: u64) -> Option<HostEvent> {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        let mut e = HostEvent::default();
        while unsafe { host_event_next(&mut e) } == 1 {
            if e.kind == kind {
                return Some(e);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

#[test]
fn tracks_play_and_end() {
    let dir = std::env::temp_dir().join(format!("btm-music-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("music")).unwrap();
    std::fs::write(dir.join("music/0.mp3"), silent_mp3(20)).unwrap();
    std::fs::write(dir.join("music/1.mp3"), silent_mp3(10)).unwrap();
    host_window::requests::set_game_dir(&dir);

    assert_eq!(host_music_track_count(), -1, "the device is not open");
    assert_eq!(host_music_open(), 1);
    assert_eq!(host_music_open(), 1);
    assert_eq!(host_music_track_count(), 2);
    let (l1, l2) = (host_music_track_length(1), host_music_track_length(2));
    assert_eq!(
        (l1, l2),
        (522, 261),
        "20 and 10 frames of 1152 samples at 44100 Hz"
    );
    assert_eq!(
        (
            host_music_track_start(1),
            host_music_track_start(2),
            host_music_track_start(3)
        ),
        (0, 522, 783)
    );
    assert_eq!(
        (
            host_music_track_start(4),
            host_music_track_length(3),
            host_music_track_length(0)
        ),
        (-1, -1, -1)
    );
    assert_eq!(
        (
            host_music_track_is_audio(1),
            host_music_track_is_audio(2),
            host_music_track_is_audio(3),
            host_music_track_is_audio(0)
        ),
        (1, 1, -1, -1)
    );
    assert_eq!(
        (
            host_music_current_track(),
            host_music_position(),
            host_music_playing()
        ),
        (-1, -1, 0)
    );

    // The refusals start nothing.
    assert_eq!(host_music_play_tracks(0, 0), 0);
    assert_eq!(host_music_play_tracks(3, 0), 0);
    assert_eq!(host_music_play_tracks(2, 2), 0);
    assert_eq!(host_music_play_range(783, -1), 0);
    assert_eq!(host_music_play_range(100, 100), 0);
    assert_eq!(host_music_playing(), 0);
    assert_eq!(host_music_pause(), 1);

    // A play of both tracks ends by itself: playing is 0 before MEDIA_NOTIFY is taken.
    assert_eq!(host_music_play_tracks(1, 0), 1);
    assert_eq!(host_music_playing(), 1);
    let e = wait_for(EVENT_MEDIA_NOTIFY, 5000).expect("the end of the play");
    assert_eq!((e.a, e.b), (1, 0));
    assert_eq!(host_music_playing(), 0);
    assert_eq!(host_music_current_track(), 2);
    assert!(
        (host_music_position() - 783).abs() <= 1,
        "the position of the end: {}",
        host_music_position()
    );

    // A range in the middle of the first track: pause keeps the position, a stop clears it and queues nothing.
    assert_eq!(host_music_play_range(100, 400), 1);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(host_music_pause(), 1);
    let p = host_music_position();
    assert!((100..400).contains(&p), "paused at {p}");
    assert_eq!(host_music_playing(), 0);
    assert_eq!(host_music_current_track(), 1);
    assert_eq!(
        host_music_play_range(-1, -1),
        1,
        "from the current position to the end"
    );
    assert_eq!(host_music_stop(), 1);
    assert_eq!(
        (host_music_current_track(), host_music_position()),
        (-1, -1)
    );
    assert!(
        wait_for(EVENT_MEDIA_NOTIFY, 400).is_none(),
        "a stop queues no notice"
    );

    host_music_close();
    assert_eq!(host_music_playing(), -1);
    std::fs::remove_dir_all(&dir).ok();
}
