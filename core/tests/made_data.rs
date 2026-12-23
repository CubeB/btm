//! Matches on made game data (`made-data`), which need neither the game's own data nor the kit. They show that btm plays, not that it
//! plays as 3.1c does. Only with the compiled runtime: in a debug build the interpreter takes some native stack for every instruction.
#![cfg(feature = "jit")]
use std::path::{Path, PathBuf};
use std::process::Command;

struct Dir(PathBuf);

impl Dir {
    /// A folder of its own with the made game in `game`.
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("btm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        btm_made_data::write(&dir.join("game")).unwrap();
        Dir(dir)
    }

    /// Plays a match of the two sides on the made map: what the core says, and its output files by name. Every run's scenario has the
    /// same path, which the trace names.
    fn play(&self, run: &str, scenario: &str, env: &[(&str, &str)]) -> (String, Vec<(String, Vec<u8>)>) {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let head = format!("game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nplayer0.side {red}\nplayer1.side {blue}\n", btm_made_data::MAP);
        let (file, out) = (self.0.join("scenario.txt"), self.0.join(run));
        std::fs::write(&file, head + scenario).unwrap();
        let core = Path::new(env!("CARGO_BIN_EXE_core"));
        let done = Command::new(core).args(["play", "--game"]).arg(self.0.join("game")).arg(&file).arg("--out").arg(&out).envs(env.iter().copied()).output().unwrap();
        let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&out)
            .unwrap_or_else(|e| panic!("no output: {e}: {}", String::from_utf8_lossy(&done.stderr)))
            .map(|f| f.unwrap().path())
            .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap()))
            .collect();
        files.sort();
        (String::from_utf8_lossy(&done.stderr).into_owned(), files)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_match_is_decided_and_plays_the_same_again() {
    let dir = Dir::new("made-duel");
    // six of RED's tanks beside BLUE's commander, whose loss ends the match
    let mut duel = String::from("ticks 3000\ncommander_death 1\nplayer0.controller human\nplayer1.controller human\n");
    for i in 0..6 {
        duel += &format!("spawn 5 0 REDCART {} {}\n", 1360 + 40 * (i % 2), 960 + 40 * (i / 2));
        duel += &format!("order 30 0:REDCART:{} attack 1:BLUBOSS:1\n", i + 1);
    }
    let (said, files) = dir.play("first", &duel, &[]);
    assert!(said.contains("testmode: game over at tick"), "{said}");
    assert!(files.iter().any(|(name, bytes)| name == "trace.txt" && !bytes.is_empty()));
    let again = dir.play("again", &duel, &[]);
    assert!(again == (said, files), "the same match played differently");
}

#[test]
fn computer_players_build_a_factory_and_units() {
    let dir = Dir::new("made-ai");
    let scenario = "ticks 9000\nplayer0.controller ai\nplayer1.controller ai\n";
    let (said, _) = dir.play("ai", scenario, &[("CORE_DUMP", "9000"), ("CORE_NOPRES", "1")]);
    assert!(said.contains("testmode: reached tick 9000"), "{said}");
    let units = said.lines().find(|l| l.starts_with("DUMP tick 9000:")).expect("the units");
    for (_, prefix) in btm_made_data::SIDES {
        for unit in ["PIT", "SHOP", "HAND", "CART"] {
            assert!(units.contains(&format!("{prefix}{unit}\"")), "no {prefix}{unit}: {units}");
        }
    }
}
