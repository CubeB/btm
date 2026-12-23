//! Play-tests from the menus on made game data (`made-data`), which need neither the game's own data nor the kit. README.md, "Tests on
//! made game data", says how to add one.
//!
//! Only with the compiled runtime, as `core/tests/made_data.rs`.
#![cfg(feature = "jit")]
use std::path::PathBuf;
use std::process::Command;

/// The middle of the buttons a script clicks, as `made-data/src/screens.rs` places them. The exit menu and the question are centered on
/// the battle view.
const SINGLE: (i32, i32) = (308, 210);
const SKIRMISH: (i32, i32) = (320, 220);
const START: (i32, i32) = (540, 410);
const OPTIONS_EXIT: (i32, i32) = (64, 258);
const EXIT_TO_MENU: (i32, i32) = (384, 192);
const YES: (i32, i32) = (292, 260);
const MAIN_MENU: (i32, i32) = (320, 426);
const CTRL: u32 = 0x11;
const F2: u32 = 0x71;

/// A script for `--headless`: every step takes some frames, a tick each in a match.
#[derive(Default)]
struct Script {
    text: String,
    frame: u32,
}

impl Script {
    fn line(&mut self, what: &str) {
        self.frame += 2;
        self.text += &format!("{} {what}\n", self.frame);
    }

    fn wait(&mut self, frames: u32) {
        self.frame += frames;
    }

    fn click(&mut self, (x, y): (i32, i32)) {
        for what in ["move", "left down", "left up"] {
            self.line(&format!("mouse {what} {x} {y}"));
        }
        self.wait(6);
    }

    fn key(&mut self, code: u32) {
        self.line(&format!("key down {code}"));
        self.line(&format!("key up {code}"));
        self.wait(6);
    }

    /// Ctrl with a letter.
    fn ctrl(&mut self, letter: char) {
        self.line(&format!("key down {CTRL}"));
        self.key(letter as u32);
        self.line(&format!("key up {CTRL}"));
    }

    /// From the main menu into a skirmish, some way into it.
    fn skirmish(&mut self) {
        self.click(SINGLE);
        self.click(SKIRMISH);
        self.click(START);
        self.wait(60);
        self.shot();
    }

    /// Has the run say the tick of this frame.
    fn shot(&mut self) {
        self.line("shot");
    }

    /// Plays the script on fresh made data: the matches that were loaded, the tick at each shot, and all the output.
    fn play(self, name: &str) -> Played {
        self.play_with(name, |_, _| {})
    }

    /// As `play`, with what `more` adds to the run, which is given a directory for its files.
    fn play_with(mut self, name: &str, more: impl FnOnce(&mut Command, &std::path::Path)) -> Played {
        self.wait(2);
        let dir = Dir(std::env::temp_dir().join(format!("btm-playtest-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        let (game, shots, script) = (dir.0.join("game"), dir.0.join("shots"), dir.0.join("script.txt"));
        btm_made_data::write(&game).unwrap();
        std::fs::create_dir_all(&shots).unwrap();
        std::fs::write(&script, &self.text).unwrap();
        let mut run = Command::new(env!("CARGO_BIN_EXE_btm-playtest"));
        run.arg("--headless").arg("--game").arg(&game).arg("--script").arg(&script).arg("--shots").arg(&shots);
        more(&mut run, &dir.0);
        let done = run.args(["--tick-ms", "1", "--frames", &self.frame.to_string()]).output().unwrap();
        let text = String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success(), "{text}");
        let matches = text.lines().filter_map(|l| l.strip_prefix("match: ")).map(str::to_string).collect();
        let ticks = text.lines().filter(|l| l.starts_with("shot of frame ")).map(|l| l.rsplit(' ').next().unwrap().parse().unwrap()).collect();
        Played { matches, ticks, text }
    }
}

struct Played {
    matches: Vec<String>,
    ticks: Vec<i32>,
    text: String,
}

impl Played {
    /// Two matches were loaded, and the second was as far at its shot as the first at its own.
    fn two_new_matches(&self) {
        assert_eq!(self.matches.len(), 2, "{}", self.text);
        let [first, second] = self.ticks[..] else { panic!("{}", self.text) };
        assert!(first > 0 && first == second, "ticks {first} and {second}: {}", self.text);
    }
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// #319: the match left for the menus came back when another was started.
#[test]
fn a_skirmish_after_one_that_was_left_is_a_new_match() {
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    s.key(F2);
    s.click(OPTIONS_EXIT);
    s.click(EXIT_TO_MENU);
    s.click(YES);
    s.wait(10);
    s.skirmish();
    s.play("left-match").two_new_matches();
}

#[test]
fn a_lost_skirmish_ends_on_its_screen_and_another_can_be_played() {
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    // the commander selected and destroyed, whose loss ends the match; then the count of five, the fade and the end screen
    s.ctrl('C');
    s.ctrl('D');
    s.wait(500);
    s.click(MAIN_MENU);
    s.wait(10);
    s.skirmish();
    s.play("lost-match").two_new_matches();
}

/// A mod doubles the interface of a screen of 1280 by 960, so that its buttons are where they are at 640 by 480.
#[cfg(feature = "mods")]
#[test]
fn a_match_after_one_left_at_another_scale_is_played() {
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    s.key(F2);
    s.click(OPTIONS_EXIT);
    s.click(EXIT_TO_MENU);
    s.click(YES);
    s.wait(10);
    s.skirmish();
    let played = s.play_with("scaled-match", |run, dir| {
        let store = dir.join("store");
        let put = |bytes: &[u8]| {
            let digest = engine_core::mods::hex(&engine_core::mods::sha256(bytes));
            let at = store.join("blobs").join(&digest[..2]);
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join(&digest), bytes).unwrap();
            digest
        };
        let part = put(b"UI.scale(2) Client.on('drawscreen', function() local s = UI.state() if s.screenW ~= 640 and Client.tick() > 5 then error('not scaled', 0) end end)");
        let manifest = format!(r#"{{"format": 1, "name": "T", "version": "1", "requires": {{"client_lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}", "synced": false}}]}}"#);
        run.args(["--size", "1280x960", "--client-mod", &put(manifest.as_bytes())]).arg("--mod-store").arg(&store);
    });
    assert!(!played.text.contains("not scaled"), "{}", played.text);
    played.two_new_matches();
}
