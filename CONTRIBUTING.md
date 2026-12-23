# Contributing

btm is a clean-room re-implementation of Total Annihilation 3.1c's engine. Its modules are written from the
behavioural specs in `specs/` and the data kit, by people and agents who have never read the original's code or
any decompilation of it. The rules for implementation contributors, and the sign-off every commit carries, are in
#2.

## The Nanolathe port

One exception to the rule above, decided by the human on 2026-11-24 and recorded on #2: the data-loading port
(`btm-files`, #29 and #34) is ported from [Nanolathe](https://github.com/nanolathe-gg/nanolathe) (MIT, Go) at
commit `9e8daaf1bc9429d55157a7f5abf2a1e35ecd5e46`, and its implementers may read the Nanolathe files that #29 lists,
and no other file of Nanolathe. #29 is the list, and a change to it needs the human's decision.

- A port of permissively licensed code is not a breach of the rule that modules are written from `specs/` and the
  kit. The rule is about the original's code and any decompilation of it, not about the issue text that btm links
  to, and not about those Nanolathe files.
- The sign-off of #2 covers this exception for the port's commits and for them only.
- Nanolathe's own files are not copied into the repository: the crate is Rust code ported from them. Each ported file
  carries Nanolathe's MIT notice at its head, with the upstream path and commit it came from, and the crate ships a copy
  of Nanolathe's licence.
- The port is judged by the `files` gate. Where the port and a vector disagree, the vector wins.

## Specs

A spec in `specs/` is written by a spec writer, follows `specs/TEMPLATE.md`, and merges only after two reviews by
someone who didn't write it:

1. **Leakage:** a reviewer with the original's source checks that the spec states behaviour only. Nothing reaches
   this repository before this review approves: not a draft, a branch or a revision.
2. **Completeness:** a reviewer with only the spec and the kit, in the sandbox, replays the kit's recordings
   against a scratch implementation and lists every question the spec leaves open.

Each verdict is posted on the spec's pull request, signed `Spec reviewer:`. A revision goes through the leakage
review again, on its diff, before it is pushed.

## Spec questions

When a spec is wrong, incomplete, or contradicts the kit, open an issue labelled `spec-question`, with the spec's
section, the kit file or recording, and what you observed. A spec writer answers it by changing the spec, which
goes through review again. A spec question is never answered in free text.

## Dependencies

A crate from outside may only have a licence that `deny.toml` lists, and a copyleft one needs an exception there, by name, that
a reviewer accepts. The `licences` workflow checks every crate; `sh tools/licences.sh` does the same locally, with cargo-deny
0.22.1. A new crate of this repository says `license = "MIT"`.

## Commits

- Source only. Built files (`*.wasm`, `target/`) are never committed: the hand-over refuses a branch with a
  built file in any commit.
- Messages are `<Type>: <Subject>`, where Type is one of Add, Fix, Update, Remove, Refactor or Docs, and the
  subject is imperative, at most 50 characters, with no full stop. A message ends with
  `Assisted-by: <agent>:<model>` when an agent wrote it.

## Game data and foreign source

Two things never enter this repository, in any commit:

- **Game data.** No file of Total Annihilation's: archives (`.hpi`, `.ccx`, `.ufo`, `.gp3`), and the formats inside
  them (`.gaf`, `.3do`, `.cob`, `.bos`, `.tnt`, `.ota`, `.fbi`, `.tdf`, `.gui`, `.pcx`, `.fnt`, `.pal`, `.wav`,
  `.zrb`, `.sct`). A file that starts with an archive's magic (`HAPI`) counts, whatever its name.
- **Third-party source.** No code we did not write. The Nanolathe port is the example: the data loader is a Rust
  port, and the Go it is ported from stays out of the tree. That means no `.go`, `go.mod` or `go.sum`, and no
  `third_party/` directory.

`tools/refuse_foreign.py` checks both on every pull request (the `foreign` workflow). It looks at each commit, so a
file you add and later remove still fails, and it names the commit and the path. Run it yourself with
`python3 tools/refuse_foreign.py origin/main HEAD`.

A reviewer may accept an exception. It goes in `tools/refuse_foreign.allow`, one path and one reason per line. A
fixture a test builds at run time is never committed and needs no entry.
