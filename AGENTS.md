# Agent instructions

- Any decisions made that may be non-conformant should be flagged in the PR description.
- Run `/code-review` on each PR before pushing, and address its findings.
- Before creating a release, set the crate versions to match its tag (tag `v1.2.3`, version `1.2.3`), lockfiles included, and tag a commit that has them. `net/fuzz` stays at `0.0.0`.
- The oracle kit isn't in this repository, and public CI can't run it. A PR that needs it says so in its description, with what to check or change and why, and carries the matching label (both, if it needs both):
  - `oracle-kit-check-requested`: the PR's result must be checked against the kit.
  - `oracle-kit-change-requested`: the kit itself must change, for example a new field in `wasm/modules.json`.
