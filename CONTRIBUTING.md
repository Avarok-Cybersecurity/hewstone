# Contributing to hewstone

Thanks for helping. Files that convert wrongly, benchmark results from other machines, and fixes are
all welcome.

## Ground rules

- **Clean room.** hewstone is an independent implementation. Do not copy, paraphrase or consult the
  source code of @cdktf/hcl2json, @cdktn/hcl2json, hashicorp/hcl, go-cty or any other HCL parser when
  writing code here. The published HCL specification, Terraform's documentation and black-box
  behaviour are fine. If you have read their source recently, say so in the pull request and limit
  yourself to tests and documentation.
- **No `unsafe`.** The library forbids it. The WebAssembly binding has export attributes and nothing
  else; CI checks both.
- **No dependencies.** Neither the npm package nor the crate has one; CI checks it.
- **Files stay at or under 250 lines.** Split along a real seam.
- **Tests first.** A bug fix starts with a failing test. A new check is shown to fail once (break the
  code, watch the test go red, restore), and the pull request says how.
- **Compatibility.** Results are those of @cdktf/hcl2json 0.21.0. A deliberate difference needs a row
  in `docs/COMPAT.md` and an entry in `compat/differences.mjs`.

## Before you open a pull request

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --locked
bash scripts/guards.sh

npm ci --ignore-scripts
npm run build
npm test
```

For a change in how HCL is read, also `node compat/mutate.mjs 200000`, `node compat/short.mjs` and
`node compat/functions/compare.mjs <corpus>`.

`docs/design/04-proof.md` lists the other checks. If you claim a speed-up, include the JSON lines of
`bench/run.mjs` from before and after, run on the same idle machine.

## Licence

hewstone is licensed under either of MIT or Apache-2.0 at your option. Unless you explicitly state
otherwise, any contribution intentionally submitted for inclusion in hewstone by you, as defined in
the Apache-2.0 licence, shall be dual licensed as above, without any additional terms or conditions.
