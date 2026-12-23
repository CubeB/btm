//! The screens of a skirmish, from the main menu through a match and back: the `.GUI` files, their pictures and fonts. The gadgets are
//! those `specs/presentation-frontend.md` and `specs/presentation-interface.md` give a meaning; where they stand is made up. The names
//! that belong to no side, `ARMOPT` and `Haettenschweiler (120)` among them, are the ones the presentation module asks for.

use crate::art::{gaf, picture};
use crate::{tdf, SIDES};
use files::write::GafWriteFrame;

/// The kinds of a gadget (interface spec, 4.3.1).
#[derive(Clone, Copy)]
enum Kind {
    Button = 1,
    List = 2,
    Slider = 4,
    Label = 5,
    HotSpot = 6,
}
use Kind::*;

/// A gadget: its name, kind and place (x, y, width, height), its text, and its other keys as `tdf::Tdf::keys` takes them.
type Gadget = (&'static str, Kind, [i32; 4], &'static str, &'static str);

const CENTERED: i32 = 2;

fn gui(name: &str, place: [i32; 4], keys: &str, gadgets: &[Gadget]) -> (String, Vec<u8>) {
    let common = |t: &mut tdf::Tdf, id: i32, name: &str, [x, y, w, h]: [i32; 4], attribs: i32| {
        t.section("COMMON", |t| {
            t.key("id", id);
            t.key("name", name);
            for (k, v) in [("xpos", x), ("ypos", y), ("width", w), ("height", h), ("attribs", attribs), ("active", 1)] {
                t.key(k, v);
            }
            // a list and its slider are of one group
            t.key("assoc", i32::from(id == List as i32 || id == Slider as i32));
        });
    };
    let text = tdf::file(|t| {
        t.section("GADGET0", |t| {
            common(t, 0, name, place, 0);
            t.key("totalgadgets", gadgets.len());
            t.keys(keys);
        });
        for (i, (name, kind, place, text, keys)) in gadgets.iter().enumerate() {
            t.section(format!("GADGET{}", i + 1), |t| {
                let attribs = match kind {
                    Button => CENTERED,
                    List => 1,
                    _ => 0,
                };
                common(t, *kind as i32, name, *place, attribs);
                t.key("text", text);
                t.keys(keys);
            });
        }
    });
    (format!("guis/{name}.GUI"), text)
}

const WIDE: [i32; 2] = [120, 20];
const NARROW: [i32; 2] = [96, 20];

/// A column of buttons.
fn column(at: [i32; 2], size: [i32; 2], buttons: &[(&'static str, &'static str)]) -> Vec<Gadget> {
    let place = |i: usize| [at[0], at[1] + 30 * i as i32, size[0], size[1]];
    buttons.iter().enumerate().map(|(i, (name, text))| (*name, Button, place(i), *text, "")).collect()
}

pub fn add(out: &mut Vec<(String, Vec<u8>)>) {
    // the main menu warns of any other version
    out.push(("gamedata/version.tdf".into(), tdf::file(|t| t.section("Version", |t| t.key("GPFVersion", "v3.0")))));
    let full = [0, 0, 640, 480];
    let mut main = column([260, 200], NARROW, &[("SINGLE", "SINGLE"), ("MULTI", "MULTI"), ("INTRO", "INTRO"), ("EXIT", "EXIT")]);
    main.push(("DebugString", Label, [10, 460, 300, 12], "", ""));
    out.push(gui("MAINMENU", full, "defaultfocus=SINGLE", &main));
    let single =
        [("NewCamp", "New Campaign"), ("Skirmish", "Skirmish"), ("Options", "Options"), ("LoadGame", "Load Game"), ("PrevMenu", "Previous Menu")];
    out.push(gui("SINGLE", full, "defaultfocus=Skirmish", &column([260, 180], WIDE, &single)));
    let mut skirmish = column([480, 400], WIDE, &[("Start", "Start"), ("PrevMenu", "Previous Menu")]);
    skirmish.push(("SelectMap", Button, [300, 400, 120, 20], "Select Map", ""));
    for (i, (name, text, stages)) in [
        ("CommanderDeath", "Game ends|Continues", "stages=2"),
        ("StartLocation", "Fixed|Random", "stages=2"),
        ("Mapping", "Unmapped|Mapped", "stages=2"),
        ("LineOfSight", "Permanent|True|Circular", "stages=3"),
        ("Difficulty", "Easy|Medium|Hard", "stages=3"),
    ]
    .into_iter()
    .enumerate()
    {
        skirmish.push((name, Button, [480, 100 + 40 * i as i32, 120, 20], text, stages));
    }
    skirmish.push(("MapName", Label, [40, 404, 200, 12], "", ""));
    skirmish.push(("HELPTEXT", Label, [40, 440, 400, 12], "", ""));
    out.push(gui("SKIRMISH", full, "crdefault=Start escdefault=PrevMenu", &skirmish));
    let maps = [
        ("MAPNAMES", List, [20, 20, 220, 200], "", ""),
        ("SLIDER", Slider, [250, 20, 16, 200], "", "range=190 knobsize=20"),
        ("MAPPIC", HotSpot, [300, 20, 128, 128], "", ""),
        ("DESCRIPTION", Label, [20, 240, 240, 30], "", ""),
        ("SIZE", Label, [20, 280, 240, 12], "", ""),
        ("LOAD", Button, [300, 200, 96, 20], "Select Map", ""),
        ("PREVMENU", Button, [300, 230, 96, 20], "Cancel", ""),
    ];
    out.push(gui("SELMAP", [90, 80, 460, 310], "crdefault=MAPNAMES escdefault=PREVMENU defaultfocus=MAPNAMES", &maps));
    // the match: each side's panel and its orders page, then the menus of F2
    let panel = [0, 128, 128, 352];
    for (_, prefix) in SIDES {
        out.push(gui(&format!("{prefix}MAIN2"), panel, "", &[]));
        out.push(gui(&format!("{prefix}GEN"), panel, "", &[]));
    }
    let options = [("PREFS", "Options"), ("MISSION", "Briefing"), ("EXIT", "Exit"), ("OK", "Resume")];
    out.push(gui("ARMOPT", panel, "crdefault=OK escdefault=OK defaultfocus=OK", &column([16, 60], NARROW, &options)));
    let exit = [("MAINMENU", "Exit to Menu"), ("EXITGAME", "Exit Game"), ("RESTART", "Restart"), ("CANCEL", "Cancel")];
    out.push(gui("EXITMENU", [300, 160, 150, 150], "escdefault=CANCEL", &column([15, 20], WIDE, &exit)));
    let question = [("TITLE", Label, [10, 10, 380, 12], "", ""), ("CHOICE1", Button, [60, 60, 96, 20], "", ""), ("CHOICE2", Button, [240, 60, 96, 20], "", "")];
    out.push(gui("YESORNO", [120, 190, 400, 100], "", &question));
    let message = [("TITLE", Label, [10, 10, 300, 40], "", ""), ("OK", Button, [112, 60, 96, 20], "OK", "")];
    out.push(gui("MSGBOX", [160, 190, 320, 100], "crdefault=OK escdefault=OK", &message));
    // the end of a match, whose handler sets the button's height on the screen
    out.push(gui("ENDMSN", full, "escdefault=MainMenu", &[("MainMenu", Button, [260, 416, 120, 20], "Main Menu", "")]));
    pictures(out);
}

/// A plain box with a lighter edge, dark enough for the text.
fn plate(w: u16, h: u16, color: u8) -> GafWriteFrame {
    let edge = |i: usize| {
        let (x, y) = (i % w as usize, i / w as usize);
        x == 0 || y == 0 || x + 1 == w as usize || y + 1 == h as usize
    };
    let pixels = (0..w as usize * h as usize).map(|i| if edge(i) { color + 24 } else { color }).collect();
    GafWriteFrame { width: w, height: h, duration: 1, pixels, ..Default::default() }
}

fn pictures(out: &mut Vec<(String, Vec<u8>)>) {
    // the states of a button: released, pressed, and two grayed
    let states = |w: u16, h: u16| [32, 48, 16, 16].map(|color| plate(w, h, color));
    let buttons = [WIDE, NARROW, [64, 20]].iter().flat_map(|[w, h]| states(*w as u16, *h as u16)).collect();
    // a stage button's: a picture for every stage, then pressed and grayed
    let stages = |n: usize| (0..n).map(|_| 32).chain([48, 16]).map(|color| plate(120, 20, color)).collect::<Vec<_>>();
    let slider = [(16, 16), (16, 16), (16, 16), (10, 1), (10, 3), (10, 1), (16, 10), (16, 10), (16, 10), (16, 10)];
    let across = [(16, 16), (16, 16), (16, 16), (10, 10), (10, 10), (10, 10), (10, 16), (10, 16), (10, 16), (10, 16)];
    out.push((
        "anims/commongui.gaf".into(),
        gaf(vec![
            ("BackTile", (0..9).map(|_| plate(64, 64, 20)).collect()),
            ("Listbox", vec![plate(64, 64, 16)]),
            ("BUTTONS0", buttons),
            ("stagebuttn1", stages(2)),
            ("stagebuttn2", stages(2)),
            ("stagebuttn3", stages(3)),
            ("stagebuttn4", stages(4)),
            ("CHECKBOX", states(16, 16).to_vec()),
            ("SLIDERS", slider.iter().chain(&across).map(|(w, h)| plate(*w, *h, 48)).collect()),
        ]),
    ));
    out.push((
        "anims/skirmish.gaf".into(),
        gaf(vec![
            ("skirmname", states(110, 20).to_vec()),
            ("SIDEx", stages(2).iter().map(|_| plate(44, 20, 40)).collect()),
            ("skirmmet", states(46, 20).to_vec()),
            ("TEAMICONSx", (0..11).map(|i| plate(40, 20, 16 + 4 * i)).collect()),
        ]),
    ));
    out.push(("textures/logos.gaf".into(), gaf(vec![("32xlogos", (0..10).map(|i| plate(32, 32, 100 + 12 * i)).collect())])));
    let panels = ["PANELTOP", "PANELBOT", "PANELSIDE"].map(|n| (n, vec![if n == "PANELSIDE" { plate(128, 128, 20) } else { plate(64, 32, 20) }]));
    out.push(("anims/madeint.gaf".into(), gaf(panels.to_vec())));
    out.push(("anims/igtitles.gaf".into(), gaf(vec![("igvictory", vec![plate(128, 24, 200)]), ("igdefeat", vec![plate(128, 24, 100)])])));
    let cursors = ["normal", "hourglass", "select", "move", "attack", "defend", "patrol", "repair", "reclamate", "toofar", "findsite", "red", "grn"];
    let cursors: Vec<String> = cursors.iter().map(|n| format!("cursor{n}")).collect();
    out.push(("anims/cursors.gaf".into(), gaf(cursors.iter().map(|n| (n.as_str(), vec![plate(8, 8, 200)])).collect())));
    for (name, wide) in [("hattfont12", 2), ("hattfont11", 1)] {
        let glyphs = (0..=255).map(|c| glyph(c, wide)).collect();
        out.push((format!("anims/{name}.gaf"), gaf(vec![("Haettenschweiler (120)", glyphs)])));
    }
    for name in ["FrontendX", "singlebg", "Skirmsetup4x", "DSELECTMAP2", "loadgame2bg", "outcome0"] {
        out.push((format!("bitmaps/{name}.pcx"), picture(640, 480)));
    }
}

/// The letters and digits, 3 by 5 pixels, a row in an octal digit from the top.
const LETTERS: [(u8, u16); 40] = [
    (b'A', 0o25755), (b'B', 0o65656), (b'C', 0o34443), (b'D', 0o65556), (b'E', 0o74647), (b'F', 0o74644), (b'G', 0o34553), (b'H', 0o55755),
    (b'I', 0o72227), (b'J', 0o11152), (b'K', 0o55655), (b'L', 0o44447), (b'M', 0o57755), (b'N', 0o65555), (b'O', 0o25552), (b'P', 0o65644),
    (b'Q', 0o25563), (b'R', 0o65655), (b'S', 0o34216), (b'T', 0o72222), (b'U', 0o55557), (b'V', 0o55552), (b'W', 0o55775), (b'X', 0o55255),
    (b'Y', 0o55222), (b'Z', 0o71247), (b'0', 0o75557), (b'1', 0o26227), (b'2', 0o61247), (b'3', 0o61216), (b'4', 0o55711), (b'5', 0o74616),
    (b'6', 0o34757), (b'7', 0o71122), (b'8', 0o75757), (b'9', 0o75716), (b'.', 0o00002), (b':', 0o02020), (b'?', 0o61202), (b'-', 0o00700),
];

/// The color of the text.
const INK: u8 = 255;
/// A letter's height: two pixels to a row.
const TALL: u16 = 10;

/// The pixels of a character `wide` pixels to a column, with an empty column after it: whether each is set.
pub fn letter(c: u8, wide: usize) -> Vec<bool> {
    let rows = LETTERS.iter().find(|(l, _)| *l == c.to_ascii_uppercase()).map_or(0, |(_, rows)| *rows);
    let set = |x: usize, y: usize| x < 3 && rows >> (3 * (4 - y) + 2 - x) & 1 != 0;
    (0..TALL as usize).flat_map(|y| (0..4 * wide).map(move |x| set(x / wide, y / 2))).collect()
}

fn glyph(c: u8, wide: usize) -> GafWriteFrame {
    let set = letter(c, wide);
    // the widgets lift every glyph by the height of the `I`
    GafWriteFrame {
        width: 4 * wide as u16,
        height: TALL,
        y_offset: TALL as i16,
        duration: 1,
        pixels: set.iter().map(|s| if *s { INK } else { 0 }).collect(),
        transparent: Some(set.iter().map(|s| !s).collect()),
        ..Default::default()
    }
}
