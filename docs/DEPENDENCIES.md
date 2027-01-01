# Dependencies

Counted on 1 January 2027, on all levels.

| | packages besides itself |
|---|---:|
| `@avarok/hewstone`: npm packages | 0 |
| `@avarok/hewstone`: Rust crates compiled into the WebAssembly module | 0 |
| @cdktf/hcl2json 0.21.0: npm packages | 4 |
| @cdktf/hcl2json 0.21.0: Go modules compiled into the WebAssembly module | 7 |

Your lock file gets one entry, `@avarok/hewstone`, and no other package.

Count them: `npm install @cdktf/hcl2json@0.21.0` in an empty folder and `npm ls --all`, and
`cargo tree -p hewstone-wasm` here. The Go modules are named in the original's `main.wasm` itself, in what the Go compiler notes about a build.

The 4 are fs-extra, graceful-fs, jsonfile and universalify. The 7 are go-cty, hcl, golang.org/x/text, hcl2json, go-textseg,
levenshtein and go-wordwrap. The libraries that come with Node.js and Go are not counted.

Every package in an installation is a place where somebody else's mistake or stolen account can reach you.

What was written here instead: the reader, the messages, the numbers, the merging of files, and the tables of Unicode 15.0 for
names, normal forms and visible characters, which `scripts/gen-unicode.mjs` makes from the files of the
[Unicode Consortium](https://www.unicode.org/Public/15.0.0/ucd/).

To build and test the package, and never to use it, this repository needs three npm packages: `typescript` and `@types/node`, and the
original, to compare with. None of them is in what you install.

Releases are published from [`release.yml`](../.github/workflows/release.yml) by trusted publishing, with npm's provenance: npm shows from
which commit a version was built. An exact pin means that no later version reaches you before you choose it. Tools such as Renovate
still offer you new versions, as a pull request that you can read first.
