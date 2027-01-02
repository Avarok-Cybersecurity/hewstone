# Sources

Written 1 January 2027. Behaviour comes from running the published package on own inputs; grammar terms from public documents.

| Source | Where | Date of use |
|---|---|---|
| Black-box runs of npm `@cdktf/hcl2json` 0.21.0 (`parse`, `convertFiles`), Node 20.20.2, macOS; for 07 also its functions for expressions, Node 22.23.2 | https://www.npmjs.com/package/@cdktf/hcl2json | 1 Jan 2027 |
| Its README.md, package.json and `lib/*.d.ts` | in the npm package | 1 Jan 2027 |
| HCL native syntax specification (`hclsyntax_spec.md`) | https://github.com/hashicorp/hcl/blob/main/hclsyntax/spec.md, local copy | copy of 1 Jan 2027; available to the author but not opened for this text. Names and precedence follow general knowledge of the public language and the runs |
| HCL information model and JSON syntax specifications | https://github.com/hashicorp/hcl/blob/main/spec.md, https://github.com/hashicorp/hcl/blob/main/json/spec.md, local copies | as above, not opened |
| Recorded results of the same package for 61,721 public `.tf` and `.hcl` files | not in this repository; only the error messages were counted by shape | 1 Jan 2027 |

## How the rules were found

Inputs were written by hand in groups (structure, expressions, templates, heredocs, errors, recovery) and by a small generator that deletes, inserts or
replaces one token in 30 snippets (4,597 inputs, a spread sample of them is in `cases/errors-mutations.json`). Which messages stay visible after an earlier error was
measured by putting a failing line before and after each input. The terms "guarded", "always", "flag R" and "piece" are this specification's own.

Small additions to 02, 03, 04b and 06 and all of spec 07 were written by the implementer, before the code it describes. Its cases are `compat/functions/cases.json`, recorded by `compat/functions/record.mjs`.

## Not opened

- No `.js`, `.go`, `.wasm` or test source of cdktf, cdktn, hashicorp/hcl, go-cty, tmccombs/hcl2json, hcl2-parser, @arkwarden/hcl-parser or any other HCL parser.
- No stack traces were read. While 07 was written, a BigInt as an argument made the package print one; it named functions and files and showed no code.
- The wasm files were only executed through the package's public functions.
- Error texts are quoted because a compatible package has to produce the same messages.
