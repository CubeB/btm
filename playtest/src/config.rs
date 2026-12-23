//! The player's own settings: btm-config.toml, and the flags that override it (README.md, "Settings").
use crate::{parse_size, Size, MAX_SIZE, MIN_SIZE};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use toml::de::{DeTable, DeValue};

/// The settings one source gives: the file, or the command line.
#[derive(Default, Debug, PartialEq, Clone)]
pub struct Layer {
    pub game_dir: Option<String>,
    pub size: Option<Size>,
    pub fullscreen: Option<bool>,
    pub whole_steps: Option<bool>,
    pub keep_running: Option<bool>,
    pub fps: Option<bool>,
    pub hd_units: Option<bool>,
}

enum Kind {
    /// A directory. It has no default.
    Dir,
    Size,
    /// Off by default.
    Switch(fn(&mut Layer) -> &mut Option<bool>),
}

struct Setting {
    /// The key in the file; with - for _, the flag of a Switch. Never reused for another meaning: one file serves every version of btm.
    key: &'static str,
    label: &'static str,
    help: &'static str,
    kind: Kind,
}

const SETTINGS: [Setting; 7] = [
    Setting { key: "game_dir", label: "Game directory", help: "The Total Annihilation 3.1c directory, as a full path. $TA_DIR overrides it.", kind: Kind::Dir },
    Setting { key: "size", label: "Match size", help: "The size matches are shown at: WIDTHxHEIGHT, or native for the monitor's.", kind: Kind::Size },
    Setting { key: "fullscreen", label: "Full screen", help: "Start in full screen. Alt+Enter switches.", kind: Kind::Switch(|l| &mut l.fullscreen) },
    Setting { key: "whole_steps", label: "Whole-step scaling", help: "Show the menus and 640x480 matches only at whole steps, unfiltered.", kind: Kind::Switch(|l| &mut l.whole_steps) },
    Setting { key: "keep_running", label: "Keep running in the background", help: "Do not stop the game while the window has no focus.", kind: Kind::Switch(|l| &mut l.keep_running) },
    Setting { key: "fps", label: "Frame-rate counter", help: "Start with the frame-rate counter shown. F9 switches.", kind: Kind::Switch(|l| &mut l.fps) },
    Setting { key: "hd_units", label: "Fine 3D models", help: "Draw units and buildings with the window's detail where it shows a match at twice its size or more.", kind: Kind::Switch(|l| &mut l.hd_units) },
];

pub const DEFAULT_SIZE: Size = Size::Pixels(MIN_SIZE.0, MIN_SIZE.1);

fn size_text((w, h): (u32, u32)) -> String {
    format!("{w}x{h}")
}

impl Layer {
    /// Takes --KEY or --no-KEY of an on/off setting; false when the flag is neither.
    pub fn take_switch(&mut self, flag: &str) -> bool {
        let Some(name) = flag.strip_prefix("--") else { return false };
        let (name, on) = name.strip_prefix("no-").map_or((name, true), |n| (n, false));
        for s in &SETTINGS {
            if let Kind::Switch(slot) = s.kind {
                if s.key.replace('_', "-") == name {
                    *slot(self) = Some(on);
                    return true;
                }
            }
        }
        false
    }

    /// These settings, and those of below where this layer has none.
    pub fn over(self, below: Layer) -> Layer {
        Layer {
            game_dir: self.game_dir.or(below.game_dir),
            size: self.size.or(below.size),
            fullscreen: self.fullscreen.or(below.fullscreen),
            whole_steps: self.whole_steps.or(below.whole_steps),
            keep_running: self.keep_running.or(below.keep_running),
            fps: self.fps.or(below.fps),
            hd_units: self.hd_units.or(below.hd_units),
        }
    }
}

/// The settings of a file's text, and what is wrong with it as "LINE: PROBLEM". A setting with a problem is left out, except
/// a game directory's path; a file that isn't TOML gives none.
fn parse(text: &str) -> (Layer, Vec<String>) {
    let mut out = Layer::default();
    let line = |at: usize| text.as_bytes()[..at.min(text.len())].iter().filter(|b| **b == b'\n').count() + 1;
    let (table, errors) = DeTable::parse_recoverable(text);
    if !errors.is_empty() {
        let mut found: Vec<_> = errors.iter().map(|e| (e.span().map_or(1, |s| line(s.start)), e.message())).collect();
        found.sort();
        return (out, found.into_iter().map(|(n, p)| format!("{n}: {p}")).collect());
    }
    let mut found: Vec<(usize, String)> = Vec::new();
    for (key, value) in table.get_ref() {
        let name: &str = key.get_ref();
        let Some(s) = SETTINGS.iter().find(|s| s.key == name) else {
            found.push((key.span().start, format!("{name:?} is not a setting of this version")));
            continue;
        };
        let problem = match (&s.kind, value.get_ref()) {
            (Kind::Switch(slot), DeValue::Boolean(b)) => {
                *slot(&mut out) = Some(*b);
                None
            }
            (Kind::Switch(_), _) => Some("needs true or false".to_string()),
            (Kind::Dir, DeValue::String(v)) => {
                // kept even with a problem, so that a start that needs it names it in its error
                out.game_dir = Some(v.to_string());
                let dir = Path::new(v.as_ref());
                if !dir.is_absolute() {
                    Some(format!("{v:?} is not a full path"))
                } else if !dir.is_dir() {
                    Some(format!("{v:?} is not a directory"))
                } else {
                    None
                }
            }
            (Kind::Dir, _) => Some("needs a full path, in quotes".to_string()),
            (Kind::Size, DeValue::String(v)) => match parse_size(v) {
                Ok(v) => {
                    out.size = Some(v);
                    None
                }
                Err(e) => Some(e),
            },
            (Kind::Size, _) => Some("needs \"WIDTHxHEIGHT\" or \"native\", in quotes".to_string()),
        };
        if let Some(p) = problem {
            found.push((value.span().start, format!("{name} {p}")));
        }
    }
    found.sort();
    (out, found.into_iter().map(|(at, p)| format!("{}: {p}", line(at))).collect())
}

fn read(path: &Path) -> Result<(Layer, Vec<String>), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (layer, problems) = parse(&text);
    Ok((layer, problems.into_iter().map(|p| format!("{}:{p}", path.display())).collect()))
}

/// The file read when --config names none.
pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("btm").join("btm-config.toml"))
}

/// The settings to start with. A problem in the file is a warning, since the file may be of another version of btm; only a
/// file that was asked for and can't be read is an error.
pub fn load(given: Option<&Path>, default: Option<&Path>) -> Result<Layer, String> {
    let (layer, problems) = match (given, default) {
        (Some(p), _) => read(p)?,
        (None, Some(p)) if p.exists() => read(p).unwrap_or_else(|e| (Layer::default(), vec![e])),
        _ => return Ok(Layer::default()),
    };
    for p in problems {
        eprintln!("btm-playtest: warning: {p}");
    }
    Ok(layer)
}

fn default_text() -> String {
    let mut t = String::from("# btm's settings. A flag on the command line overrides its setting here.\n");
    for s in &SETTINGS {
        let line = match s.kind {
            // single quotes: a Windows path's backslashes stay as they are
            Kind::Dir => format!("# {} = '/full/path'", s.key),
            Kind::Size => format!("{} = \"{}\"", s.key, size_text(MIN_SIZE)),
            Kind::Switch(_) => format!("{} = false", s.key),
        };
        let _ = write!(t, "\n# {}\n{line}\n", s.help);
    }
    t
}

fn schema_text() -> String {
    let settings: Vec<_> = SETTINGS
        .iter()
        .map(|s| {
            let mut v = serde_json::json!({ "key": s.key, "label": s.label, "help": s.help });
            let more = match s.kind {
                Kind::Dir => serde_json::json!({ "type": "dir", "default": null }),
                Kind::Size => serde_json::json!({ "type": "size", "default": size_text(MIN_SIZE), "min": size_text(MIN_SIZE), "max": size_text(MAX_SIZE), "choices": ["native"] }),
                Kind::Switch(_) => serde_json::json!({ "type": "bool", "default": false }),
            };
            if let (Some(v), serde_json::Value::Object(more)) = (v.as_object_mut(), more) {
                v.extend(more);
            }
            v
        })
        .collect();
    format!("{:#}\n", serde_json::json!({ "schema": 1, "settings": settings }))
}

/// The flags that only print, check or write settings. Each is the whole command line, with at most one value.
pub const COMMANDS: [&str; 3] = ["--default-config", "--config-schema", "--check-config"];

/// Runs one of COMMANDS: what to print, or what went wrong. None when the command line is not one.
pub fn command(argv: &[String]) -> Option<Result<String, String>> {
    let (flag, rest) = argv.split_first()?;
    let run = match (flag.as_str(), rest) {
        ("--config-schema", []) => Ok(schema_text()),
        ("--default-config", [path]) if path == "-" => Ok(default_text()),
        ("--default-config", [path]) => write_default(Path::new(path)),
        ("--check-config", []) => default_path().ok_or("no config directory".to_string()).and_then(|p| check(&p)),
        ("--check-config", [path]) => check(Path::new(path)),
        ("--config-schema", _) => Err("--config-schema takes nothing else".to_string()),
        ("--default-config", _) => Err("--default-config takes a file to write, or - to print it, and nothing else".to_string()),
        ("--check-config", _) => Err("--check-config takes at most a file, and nothing else".to_string()),
        _ => return None,
    };
    Some(run)
}

fn write_default(path: &Path) -> Result<String, String> {
    let write = || {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
        std::io::Write::write_all(&mut f, default_text().as_bytes())
    };
    write().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(String::new())
}

fn check(path: &Path) -> Result<String, String> {
    let (_, problems) = read(path)?;
    if problems.is_empty() {
        Ok(format!("{}: ok\n", path.display()))
    } else {
        Err(problems.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_is_valid_and_gives_every_default() {
        let (l, problems) = parse(&default_text());
        assert_eq!(problems, Vec::<String>::new());
        let off = Some(false);
        assert_eq!(l, Layer { game_dir: None, size: Some(DEFAULT_SIZE), fullscreen: off, whole_steps: off, keep_running: off, fps: off, hd_units: off });
    }

    #[test]
    fn a_problem_names_its_line_and_the_other_settings_still_count() {
        let (l, problems) = parse("fps = true\nfullscreen = 1\nlater = 3\nsize = \"9x9\"\n\nwhole_steps = true\n");
        assert_eq!(l, Layer { fps: Some(true), whole_steps: Some(true), ..Layer::default() });
        assert_eq!(problems.len(), 3, "{problems:?}");
        for (p, want) in problems.iter().zip(["2: fullscreen needs", "3: \"later\" is not", "4: size "]) {
            assert!(p.starts_with(want), "{p}");
        }
    }

    #[test]
    fn a_game_directory_is_a_full_path_to_a_directory() {
        let dir = std::env::temp_dir().display().to_string();
        assert_eq!(parse(&format!("game_dir = '{dir}'")), (Layer { game_dir: Some(dir.clone()), ..Layer::default() }, vec![]));
        let missing = std::env::temp_dir().join("btm-no-such-directory").display().to_string();
        for bad in [".", "~/.ta", &missing] {
            let (l, problems) = parse(&format!("game_dir = '{bad}'"));
            assert_eq!((l.game_dir.as_deref(), problems.len()), (Some(bad), 1), "{bad}");
        }
        let (l, problems) = parse("game_dir = 1");
        assert_eq!((l, problems.len()), (Layer::default(), 1));
    }

    #[test]
    fn a_file_that_is_not_toml_gives_every_error_and_no_setting() {
        let (l, problems) = parse("fps = true\nsize = \nfullscreen = = true\n");
        assert_eq!(l, Layer::default());
        assert!(problems.iter().any(|p| p.starts_with("2: ")) && problems.iter().any(|p| p.starts_with("3: ")), "{problems:?}");
    }

    #[test]
    fn the_default_file_is_written_in_a_new_directory_and_never_over_a_file() {
        let dir = std::env::temp_dir().join(format!("btm-playtest-default-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("btm").join("c.toml");
        write_default(&path).unwrap();
        assert!(check(&path).is_ok());
        std::fs::write(&path, "fps = true\n").unwrap();
        assert!(write_default(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "fps = true\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_schema_has_every_key_with_its_default() {
        let v: serde_json::Value = serde_json::from_str(&schema_text()).unwrap();
        assert_eq!(v["schema"], 1);
        let file: toml::Table = default_text().parse().unwrap();
        let settings = v["settings"].as_array().unwrap();
        assert_eq!(settings.len(), SETTINGS.len());
        for s in settings {
            let of_file = serde_json::to_value(file.get(s["key"].as_str().unwrap())).unwrap();
            assert_eq!(s["default"], of_file);
        }
    }
}
