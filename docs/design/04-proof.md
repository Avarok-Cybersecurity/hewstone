# 4. Proof

Every check compares with @cdktf/hcl2json 0.21.0 itself or with answers recorded from it.

| Check | What it shows | Where |
|---|---|---|
| files of 700 public repositories | 61,721 files, of which 48,970 are different from each other: 48,381 give deep-equal JSON with the same order of keys, and 589 the same error | `compat/compare.mjs` |
| 2,278 recorded texts | the same JSON or the same error, but for 2 with a named difference | `js/test/cases.test.mjs` |
| 58 recorded folders | the same for `convertFiles`, with the named differences | `js/test/cases.test.mjs` |
| random changes of the recorded texts | 40,000 on every change, most of them invalid: no difference without a name | `compat/mutate.mjs` |
| input made to hurt | deep nesting, long lines, thousands of errors, huge exponents: an answer at once, and the next call works | `js/test/hostile.test.mjs` |
| one fuzz target | any text gives JSON that another reader accepts, or an error with a reason | `fuzz/` |
| the tests of Unicode 15.0 | normal form and visible characters as in the files that Unicode publishes | `crates/hewstone/src/unicode/tests.rs` |
| the packed package | installs alone; loads as CommonJS, ES module and in the browser form; types are found | `scripts/check-package.sh` |
| `no_std` | the library builds for a microcontroller without an operating system | `ci.yml` |

The repositories were chosen by search on GitHub and not by result: most stars first,
with files of many authors. `compat/repos.json` has the names, commits and licences. Nothing of them is in this repository;
`compat/fetch.mjs` downloads them.

What this does not show: that texts unlike all of these give the same. A difference that has no name in
`compat/differences.mjs` makes CI fail, and its row in [COMPAT.md](../COMPAT.md) says why it is there.
