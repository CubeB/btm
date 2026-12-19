# Agent instructions

- Any decisions made that may be non-conformant should be flagged in the PR description.
- The oracle kit isn't in this repository, and public CI can't run it. A PR that needs it says so in its description, with what to check or change and why, and carries the matching label (both, if it needs both):
  - `oracle-kit-check-requested`: the PR's result must be checked against the kit.
  - `oracle-kit-change-requested`: the kit itself must change, for example a new field in `wasm/modules.json`.
- **Specs stand alone**: a host or a module must be buildable from `specs/` alone. A PR that changes `specs/` passes `python3 -I tools/spec_citations.py`. When it flags a new citation outside the folder, state what that document says in `specs/` itself, or, for a well-established standard, add it to `tools/spec_citations_allow.txt`. A PR that closes a gap runs the check with `--update` to shrink the baseline.
