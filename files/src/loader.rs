//! The loader of the files gate (`docs/files-gate.md`, "Running a loader").
//!
//! [`run`] answers a list of calls on a game directory: the calls of the files service
//! on [`GameFiles`](crate::vfs::GameFiles), and the readings of the TDF, COB, GAF and
//! 3DO parsers of this crate on the files that service loads. It writes one line for
//! each call: the call's name, a tab and its value as JSON. Where the game stops with
//! an error, it writes the line `fatal<TAB>null`, answers no further call and returns.
//!
//! This file is not ported from Nanolathe; it is written for this crate from the files
//! gate's page.

use std::path::Path;

use crate::digest::{hex, sha256};
use crate::vfs::{
    match_wildcard, FindEntry, GameFiles, LoadOutcome, ReadAtOutcome, ReadOutcome,
};

mod json;
mod readings;

use json::Json;

/// What one call came to.
enum Answer {
    Value(Json),
    /// The game stops with an error.
    Fatal,
}

/// Runs the calls (one a line, the name and the arguments separated by tabs) on the
/// game directory and returns the file the loader writes.
pub fn run(game_dir: &Path, calls: &[u8]) -> Vec<u8> {
    let mut files = GameFiles::new(game_dir);
    let mut out = Vec::new();
    for line in calls.split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split(|&b| b == b'\t');
        let name = parts.next().unwrap_or(&[]);
        let args: Vec<&[u8]> = parts.collect();
        match answer(&mut files, name, &args) {
            Answer::Value(value) => {
                out.extend_from_slice(name);
                out.push(b'\t');
                value.write(&mut out);
                out.push(b'\n');
            }
            Answer::Fatal => {
                out.extend_from_slice(b"fatal\tnull\n");
                break;
            }
        }
    }
    out
}

/// An integer argument: the text of a C integer, 0 when it holds none.
fn int_arg(args: &[&[u8]], at: usize) -> i64 {
    let text = args.get(at).copied().unwrap_or(&[]);
    std::str::from_utf8(text)
        .ok()
        .and_then(|t| t.trim().parse::<i64>().ok())
        .unwrap_or(0)
}

fn bytes_arg<'a>(args: &[&'a [u8]], at: usize) -> &'a [u8] {
    args.get(at).copied().unwrap_or(&[])
}

fn hex_sha(data: &[u8]) -> Json {
    Json::str(&hex(&sha256(data)))
}

fn find_json(entries: Vec<FindEntry>) -> Json {
    Json::List(
        entries
            .into_iter()
            .map(|e| {
                Json::List(vec![
                    Json::Str(e.name),
                    Json::Int(i64::from(e.attributes)),
                    Json::Int(i64::try_from(e.size).unwrap_or(i64::MAX)),
                ])
            })
            .collect(),
    )
}

fn names_json(names: Vec<Vec<u8>>) -> Json {
    Json::List(names.into_iter().map(Json::Str).collect())
}

fn answer(files: &mut GameFiles, call: &[u8], args: &[&[u8]]) -> Answer {
    let value = match call {
        b"mount" => names_json(
            files
                .mount()
                .mounted
                .into_iter()
                .map(String::into_bytes)
                .collect(),
        ),
        b"open" => files
            .open(bytes_arg(args, 0))
            .map_or(Json::Null, Json::Int),
        b"close" => Json::Int(files.close(int_arg(args, 0))),
        b"inarchive" => Json::Int(files.in_archive(int_arg(args, 0))),
        b"seek" => Json::Int(files.seek(int_arg(args, 0), int_arg(args, 1))),
        b"tell" => Json::Int(files.tell(int_arg(args, 0))),
        b"length" => Json::Int(files.length(int_arg(args, 0))),
        b"read" => match files.read(int_arg(args, 0), int_arg(args, 1)) {
            ReadOutcome::Bytes(data) => Json::List(vec![
                Json::Int(i64::try_from(data.len()).unwrap_or(i64::MAX)),
                hex_sha(&data),
            ]),
            ReadOutcome::Failed => Json::List(vec![Json::Int(-1), hex_sha(&[])]),
            ReadOutcome::Fatal => return Answer::Fatal,
        },
        b"lengthbyname" => Json::Int(files.length_by_name(bytes_arg(args, 0))),
        b"readat" => match files.read_at(bytes_arg(args, 0), int_arg(args, 1), int_arg(args, 2)) {
            ReadAtOutcome::Buffer(buffer) => hex_sha(&buffer),
            ReadAtOutcome::Nothing => Json::Null,
            ReadAtOutcome::Fatal => return Answer::Fatal,
        },
        b"load" => match files.load(bytes_arg(args, 0)) {
            LoadOutcome::Data(data) => Json::List(vec![
                Json::Int(i64::try_from(data.len()).unwrap_or(i64::MAX)),
                hex_sha(&data),
            ]),
            LoadOutcome::Nothing => Json::List(vec![Json::Int(-1), Json::Null]),
            LoadOutcome::Fatal => return Answer::Fatal,
        },
        b"find" => find_json(files.find(
            bytes_arg(args, 0),
            int_arg(args, 1),
            int_arg(args, 2),
        )),
        b"count" => Json::Int(files.count(bytes_arg(args, 0), int_arg(args, 1) != 0)),
        b"list" => names_json(files.list(bytes_arg(args, 0), int_arg(args, 1) != 0)),
        b"tree" => names_json(files.tree(
            bytes_arg(args, 0),
            bytes_arg(args, 1),
            int_arg(args, 2),
            int_arg(args, 3),
        )),
        b"match" => Json::Int(i64::from(match_wildcard(
            bytes_arg(args, 0),
            bytes_arg(args, 1),
        ))),
        b"tdf" | b"cob" | b"gaf" | b"3do" => {
            let data = match files.load(bytes_arg(args, 0)) {
                LoadOutcome::Data(data) => data,
                LoadOutcome::Nothing => return Answer::Value(Json::Null),
                LoadOutcome::Fatal => return Answer::Fatal,
            };
            let reading = match call {
                b"tdf" => readings::tdf(&data),
                b"cob" => readings::cob(&data),
                b"gaf" => readings::gaf(&data),
                _ => readings::three_do(&data),
            };
            match reading {
                Some(value) => value,
                None => return Answer::Fatal,
            }
        }
        _ => Json::Null,
    };
    Answer::Value(value)
}
