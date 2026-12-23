//! The made data read back: through the game's namespace, and by the parser of each file's format.

use files::vfs::{GameFiles, LoadOutcome};

#[test]
fn every_file_is_found_and_parses() {
    let dir = std::env::temp_dir().join(format!("btm-made-data-{}", std::process::id()));
    btm_made_data::write(&dir).unwrap();
    let mut game = GameFiles::new(&dir);
    game.mount();
    assert_eq!(game.archive_count(), 1);
    let made = btm_made_data::files();
    for (path, bytes) in &made {
        let LoadOutcome::Data(found) = game.load(path.replace('/', "\\").to_uppercase().as_bytes()) else { panic!("{path} is not found") };
        assert!(found == *bytes, "{path} reads differently");
        let read: Result<(), String> = match path.rsplit('.').next().unwrap().to_ascii_lowercase().as_str() {
            "tdf" | "fbi" => files::tdf::Document::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "ota" => files::ota::Ota::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "tnt" => files::tnt::Tnt::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "3do" => files::three_do::ThreeDo::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "cob" => files::cob::Program::load(bytes).map(drop).map_err(|e| e.to_string()),
            "gaf" => files::gaf::Gaf::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "pcx" => files::pcx::Pcx::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "fnt" => files::fnt::Fnt::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "pal" => files::pal::Palette::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "gui" => files::gui::Gui::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "txt" => Ok(()),
            other => panic!("{path}: no parser for .{other}"),
        };
        assert_eq!(read, Ok(()), "{path}");
    }
    drop(game);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The sight masks as los_radar reads them (specs/los_radar.md, "The sight masks"): the stored bytes, where any but the frame's clear
/// color is seen.
#[test]
fn the_sight_masks_are_discs() {
    let made = btm_made_data::files();
    let gaf = &made.iter().find(|(p, _)| p == "anims/vismasks.gaf").unwrap().1;
    let word = |at: usize| u32::from_le_bytes(gaf[at..at + 4].try_into().unwrap()) as usize;
    let entry = word(12);
    assert_eq!(word(entry) & 0xffff, 10);
    for i in 0..10 {
        let frame = word(entry + 40 + 8 * i);
        let (r, side) = (i as i32 + 5, 2 * i + 11);
        assert_eq!((word(frame), word(frame + 4)), (side << 16 | side, (i + 5) << 16 | (i + 5)));
        assert_eq!(gaf[frame + 9], 0, "packed");
        let pixels = &gaf[word(frame + 16)..][..side * side];
        for (at, pixel) in pixels.iter().enumerate() {
            let (x, y) = ((at % side) as i32 - r, (at / side) as i32 - r);
            assert_eq!(*pixel != gaf[frame + 8], x * x + y * y <= r * r + r, "mask {i} at {x}, {y}");
        }
    }
}
