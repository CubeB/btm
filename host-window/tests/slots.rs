//! The slots with no window open (section 4.3, "Before and after") and the display slots (section 4.4), through their C names.
//! The state is the process's, so everything runs in one test, in order.

use std::ffi::c_uint;

use host_window::input::*;
use host_window::slots::*;

fn next() -> Option<HostEvent> {
    let mut e = HostEvent::default();
    (unsafe { host_event_next(&mut e) } == 1).then_some(e)
}

#[test]
fn slots_without_a_window() {
    // The events and the pump.
    assert_eq!(host_pump_events(0), 1);
    assert_eq!(host_pump_events(1), 1, "with no window a pump never waits");
    host_post_quit();
    assert_eq!(host_pump_events(1), 0);
    assert_eq!(host_pump_events(0), 1, "the request is consumed");
    host_window_post(0x1234);
    let e = next().expect("the posted event");
    assert_eq!(
        (e.kind, e.a, e.b, e.x, e.y, e.buttons),
        (0x1234, 0, 0, 0, 0, 0)
    );
    assert!(next().is_none());
    let (mut x, mut y) = (0, 0);
    unsafe { host_cursor_get(&mut x, &mut y) };
    assert_eq!((x, y), (320, 240));
    host_cursor_set(10, 20);
    unsafe { host_cursor_get(&mut x, &mut y) };
    assert_eq!((x, y), (10, 20));
    assert!(next().is_none(), "host_cursor_set queues no event");
    assert_eq!(host_window_has_focus(), 0);
    unsafe { host_window_client_origin(&mut x, &mut y) };
    assert_eq!((x, y), (0, 0));
    assert_eq!(host_key_state(16), 0);
    assert_eq!(host_key_state(65), 0);
    unsafe { host_display_screen_size(&mut x, &mut y) };
    assert_eq!((x, y), (640, 480));

    // Posting from another thread.
    std::thread::spawn(|| host_window_post(0x77))
        .join()
        .unwrap();
    assert_eq!(next().map(|e| e.kind), Some(0x77));

    // The display slots with no display.
    let mut frame = HostFrame {
        pixels: std::ptr::null_mut(),
        pitch: 0,
        width: 0,
        height: 0,
    };
    assert_eq!(unsafe { host_frame_lock(0, &mut frame) }, 2);
    assert_eq!(host_frame_present(1), 2);
    assert_eq!(host_frame_present_rect(0, 0, 640, 480), 2);
    assert_eq!(host_frame_fill(0, 1), 0);
    assert_eq!(host_frame_unlock(0), 0);
    let mut pal = vec![7u8; 1024];
    assert_eq!(unsafe { host_palette_get(pal.as_mut_ptr()) }, 0);
    assert_eq!(unsafe { host_palette_create(pal.as_ptr()) }, 0);
    assert_eq!(host_palette_apply(), 0);
    assert_eq!(unsafe { host_palette_system(pal.as_mut_ptr()) }, 1);
    assert!(pal.iter().all(|&b| b == 0));
    assert_eq!(
        (host_display_is_open(), host_display_has_back_buffer()),
        (0, 0)
    );
    assert_eq!(host_frame_is_lost(), 0);
    assert_eq!(host_frame_restore(), 1);

    // A mode of another size or with PRIMARY_ONLY fails; the windowed bitmap has a stable pitch of 640.
    assert_eq!(
        unsafe { host_display_mode_set(800, 600, 0, std::ptr::null()) },
        0
    );
    assert_eq!(
        unsafe { host_display_mode_set(640, 480, 1, std::ptr::null()) },
        0
    );
    let entries: Vec<u8> = (0..1024).map(|i| (i % 251) as u8).collect();
    assert_eq!(
        unsafe { host_display_mode_set(640, 480, 2, entries.as_ptr()) },
        1
    );
    assert_eq!(
        (host_display_is_open(), host_display_has_back_buffer()),
        (0, 1)
    );
    assert_eq!(unsafe { host_frame_lock(0, &mut frame) }, 0);
    let (first, pitch) = (frame.pixels, frame.pitch);
    assert_eq!((pitch, frame.width, frame.height), (640, 640, 480));
    unsafe { *first.add(5) = 9 };
    assert_eq!(host_frame_unlock(0), 1);
    assert_eq!(unsafe { host_frame_lock(1, &mut frame) }, 2);
    assert_eq!(host_frame_fill(1, 4), 0);
    assert_eq!(host_frame_unlock(1), 0);
    assert_eq!(host_frame_present_rect(5, 5, 0, 0), 0);
    assert_eq!(host_frame_present(0), 0);
    let mut out = vec![0u8; 640 * 480];
    let mut outpal = vec![0u8; 1024];
    assert_eq!(
        unsafe { host_frame_read(out.as_mut_ptr(), 640, outpal.as_mut_ptr()) },
        1
    );
    assert_eq!(out[5], 9);
    assert_eq!(outpal, entries);
    // The storage stays at the same address.
    assert_eq!(unsafe { host_frame_lock(0, &mut frame) }, 0);
    assert_eq!(frame.pixels, first);

    // The palette slots: only entries below 256 are taken, the fourth byte is kept as given.
    let two = [1u8, 2, 3, 4, 5, 6, 7, 8];
    assert_eq!(unsafe { host_palette_set(255, 2, two.as_ptr()) }, 1);
    assert_eq!(unsafe { host_palette_get(pal.as_mut_ptr()) }, 1);
    assert_eq!(&pal[1020..], &two[..4]);
    assert_eq!(&pal[..4], &entries[..4]);

    // The plain display: a back frame and a frame on the screen.
    assert_eq!(
        unsafe { host_display_mode_set(640, 480, 0, std::ptr::null()) },
        1
    );
    assert_eq!(
        (host_display_is_open(), host_display_has_back_buffer()),
        (1, 1)
    );
    assert_eq!(
        host_frame_fill(0, 0x1_02),
        1,
        "the low 8 bits of the colour"
    );
    assert_eq!(host_frame_present(1), 0);
    assert_eq!(
        unsafe { host_frame_read(out.as_mut_ptr(), 640, outpal.as_mut_ptr()) },
        1
    );
    assert_eq!(out[1000], 2);
    host_display_close();
    assert_eq!(
        (host_display_is_open(), host_display_has_back_buffer()),
        (0, 0)
    );
    let mut modes = [HostDisplayMode {
        width: 0,
        height: 0,
        bits: 0,
        refresh: 1,
    }];
    let mut count = 0;
    assert_eq!(
        unsafe { host_display_mode_list(modes.as_mut_ptr(), 1, &mut count) },
        1
    );
    assert_eq!(
        (
            count,
            modes[0].width,
            modes[0].height,
            modes[0].bits,
            modes[0].refresh
        ),
        (1, 640, 480, 8, 0)
    );
    let mut fmt = HostPixelFormat {
        bits: 0,
        red: 1,
        green: 1,
        blue: 1,
    };
    assert_eq!(unsafe { host_frame_pixel_format(&mut fmt) }, 1);
    assert_eq!((fmt.bits, fmt.red, fmt.green, fmt.blue), (8, 0, 0, 0));

    // The sound slots are a missing driver.
    let mut err = 0;
    assert!(unsafe { host_sound_open(std::ptr::null_mut(), 11025, 16, 2, &mut err) }.is_null());
    assert_eq!(err, SOUND_NO_DRIVER);
    assert!(host_sound_buffer_create(100, 11025, 8, 1, 0).is_null());
    assert_eq!(host_sound_buffer_status(std::ptr::null_mut()), -1);
    assert_eq!(host_sound_wav_play(std::ptr::null(), 0), 0);

    // The mixer lines.
    let mut v: c_uint = 0;
    assert_eq!(unsafe { host_mixer_get(MIXER_WAVE, 0, &mut v) }, 1);
    assert_eq!(v, 0xFFFF_FFFF);
    assert_eq!(host_mixer_set(MIXER_CD, 0, (32768 << 16) | 32768), 1);
    assert_eq!(unsafe { host_mixer_get(MIXER_CD, 0, &mut v) }, 1);
    assert_eq!(v, (32768 << 16) | 32768);
    assert_eq!(unsafe { host_mixer_get(5, 0, &mut v) }, 0);
    assert_eq!(host_mixer_set(5, 0, 1), 0);
    assert_eq!((host_mixer_wave_count(), host_mixer_cd_device()), (1, 0));

    // With no game directory there is no music file.
    assert_eq!(host_music_open(), 0);
    assert_eq!(host_music_track_count(), -1);
    assert_eq!(host_music_play_range(0, 100), 0);
    assert_eq!(host_music_playing(), -1);
    assert_eq!(host_music_stop(), 0);
}
