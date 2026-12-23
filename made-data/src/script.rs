//! COB scripts put together from a few instructions (`specs/scripts.md`, "RunScripts"): what the modules ask a unit for by name.

const PUSH: u32 = 0x1002_1001;
const STORE: u32 = 0x1002_3002;
const RETURN: u32 = 0x1006_5000;
const SET_VALUE: u32 = 0x1008_2000;

/// The unit values a factory sets.
const IN_BUILD_STANCE: u32 = 5;
const YARD_OPEN: u32 = 18;
const BUGGER_OFF: u32 = 19;

/// The pieces of every model (`art::model`), in the order the scripts number them.
pub const PIECES: [&str; 5] = ["base", "turret", "barrel", "flare", "pad"];
const TURRET: u32 = 1;
const FLARE: u32 = 3;
const PAD: u32 = 4;

/// Leaves `v` in local `slot`, where a query's caller reads it, and returns.
fn answer(slot: u32, v: u32) -> Vec<u32> {
    vec![PUSH, v, STORE, slot, RETURN]
}

fn set(values: &[(u32, u32)]) -> Vec<u32> {
    let mut code: Vec<u32> = values.iter().flat_map(|(which, v)| [PUSH, *which, PUSH, *v, SET_VALUE]).collect();
    code.push(RETURN);
    code
}

/// The script file of a unit.
pub fn cob(builder: bool, factory: bool, armed: bool) -> Vec<u8> {
    let nothing = || vec![RETURN];
    let mut f: Vec<(&str, Vec<u32>)> = vec![
        ("Create", nothing()),
        ("StartMoving", nothing()),
        ("StopMoving", nothing()),
        ("SetMaxReloadTime", nothing()),
        ("SweetSpot", answer(0, 0)),
        ("QueryNanoPiece", answer(0, FLARE)),
        // the second argument is the corpse the unit leaves
        ("Killed", answer(1, 1)),
    ];
    if factory {
        f.push(("Activate", set(&[(YARD_OPEN, 1), (BUGGER_OFF, 1), (IN_BUILD_STANCE, 1)])));
        f.push(("Deactivate", set(&[(IN_BUILD_STANCE, 0), (YARD_OPEN, 0)])));
        f.push(("QueryBuildInfo", answer(0, PAD)));
    } else {
        f.push(("Activate", nothing()));
        f.push(("Deactivate", nothing()));
    }
    if builder || factory {
        f.push(("StartBuilding", set(&[(IN_BUILD_STANCE, 1)])));
        f.push(("StopBuilding", set(&[(IN_BUILD_STANCE, 0)])));
    }
    if armed {
        f.push(("QueryPrimary", answer(0, FLARE)));
        f.push(("AimFromPrimary", answer(0, TURRET)));
        f.push(("AimPrimary", vec![PUSH, 1, RETURN]));
        f.push(("FirePrimary", nothing()));
    }
    encode(&f)
}

/// The file: a header of 11 words, the code, the scripts' starts, the offsets of the scripts' and the pieces' names, the names.
fn encode(functions: &[(&str, Vec<u32>)]) -> Vec<u8> {
    const HEADER: usize = 44;
    let code: Vec<u32> = functions.iter().flat_map(|(_, c)| c.iter().copied()).collect();
    let starts = functions.iter().scan(0, |at, (_, c)| {
        let start = *at;
        *at += c.len() as u32;
        Some(start)
    });
    let starts_at = HEADER + 4 * code.len();
    let names_at = starts_at + 4 * functions.len();
    let pieces_at = names_at + 4 * functions.len();
    let text_at = pieces_at + 4 * PIECES.len();
    let mut text = Vec::new();
    let offsets: Vec<u32> = functions
        .iter()
        .map(|(name, _)| *name)
        .chain(PIECES)
        .map(|name| {
            let at = text_at + text.len();
            text.extend_from_slice(name.as_bytes());
            text.push(0);
            at as u32
        })
        .collect();
    let header = [4, functions.len(), PIECES.len(), code.len(), 0, 0, starts_at, names_at, pieces_at, HEADER, text_at];
    let words = header.into_iter().map(|w| w as u32).chain(code.iter().copied()).chain(starts).chain(offsets);
    let mut out: Vec<u8> = words.flat_map(u32::to_le_bytes).collect();
    out.extend_from_slice(&text);
    out
}
