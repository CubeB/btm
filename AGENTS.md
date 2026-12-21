# Agent instructions

- Any decisions made that may be non-conformant should be flagged in the PR description.
- Run `/code-review` on each PR before pushing, and address its findings.
- Before creating a release, set the crate versions to match its tag (tag `v1.2.3`, version `1.2.3`), lockfiles included, and tag a commit that has them. `net/fuzz` stays at `0.0.0`.
- The oracle kit isn't in this repository, and public CI can't run it. A PR that needs it says so in its description, with what to check or change and why, and carries the matching label (both, if it needs both):
  - `oracle-kit-check-requested`: the PR's result must be checked against the kit.
  - `oracle-kit-change-requested`: the kit itself must change, for example a new field in `wasm/modules.json`.
- **btm builds from its own repository alone.** No build, test or CI job reads from the oracle kit or a byte-tactics-moddable checkout, and nothing is copied from them: their code isn't licensed for btm. Implementing from `specs/` may read the pinned kit, cited as `kit:<path>`.
- **btm is built from `specs/`**: all of btm must stay constructible from `specs/` alone, so a PR that changes behaviour states it in `specs/` in the same PR, in the spec that owns it or in a new one where none does. Behaviour means what a player, a peer or a record can observe; implementation details stay free, such as the host's renderer, how btm reads its config, and the native I/O around the logic. A PR that changes `specs/` passes `python3 -I tools/spec_citations.py`. A citation outside `specs/` is either a `kit:<path>` (in backticks) that is in the spec's pinned kit, or stated in `specs/` itself, or a well-established standard in `tools/spec_citations_allow.txt`. A PR that moves a spec's pin adds that kit's `MANIFEST.json`, unchanged, as `kit/manifests/<interfaces-vNN>.json`. A PR that closes a gap runs the check with `--update` to shrink the baseline.
