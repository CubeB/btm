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
        let read: Result<(), String> = match path.rsplit('.').next().unwrap() {
            "tdf" | "fbi" => files::tdf::Document::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "ota" => files::ota::Ota::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "tnt" => files::tnt::Tnt::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "3do" => files::three_do::ThreeDo::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "cob" => files::cob::Program::load(bytes).map(drop).map_err(|e| e.to_string()),
            "gaf" => files::gaf::Gaf::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "pcx" => files::pcx::Pcx::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "fnt" => files::fnt::Fnt::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "pal" => files::pal::Palette::parse(bytes).map(drop).map_err(|e| e.to_string()),
            "txt" => Ok(()),
            other => panic!("{path}: no parser for .{other}"),
        };
        assert_eq!(read, Ok(()), "{path}");
    }
    drop(game);
    std::fs::remove_dir_all(&dir).unwrap();
}
