# 3. Speed

The original is a Go program in a WebAssembly module. It brings Go's runtime and garbage collector, 6.5 MB that have to be
compiled before the first answer. It builds a syntax tree, converts that to Go values and those to JSON text. hewstone reads the
text once and writes the JSON text while it reads.

What was done, each step with the comparison of 61,721 files as the gate:

- **No tree.** An expression is checked up to its end and copied from the source. Only objects, arrays, texts and literals are
  written in another form.
- **One table of bytes.** Each loop over names, strings and heredocs asks one table what a byte can be.
- **Eight bytes at a time** for spaces, comments and text that needs no escape in JSON, with ordinary integers.
- **Keys compare as numbers.** The first eight bytes of a key are one integer, which decides nearly every comparison.
- **Unicode tables are packed** and only unpacked when a text has a character that needs them.

Compiling for size instead of speed makes the module 46 KB smaller and converts about a tenth slower. SIMD instructions changed nothing.

## WebAssembly or JavaScript?

Before the decision, a prototype in plain JavaScript was measured: no messages, no Unicode rules, only the common syntax, and
objects built directly without JSON text in between. On an Apple M3 Max with Node.js 20, in milliseconds:

| | prototype in JavaScript | hewstone |
|---|---:|---:|
| 268 files of three modules, first time | 20.6 | 20.6 |
| the same, warm | 7.8 | 9.0 |
| 221 files of projects, warm | 22.5 | 23.5 |
| one file of 6 KB, first time | 0.9 | 2.1 |
| the same file, warm | 0.21 | 0.08 |

So they are close. JavaScript would answer the first file about a millisecond earlier. It also refused 19 of the 506 files and got 2
wrong, and the missing rules would have cost some of its lead. WebAssembly was chosen because the limits, the numbers and the handling
of bytes are easier to get right in Rust, which can be fuzzed, and because nothing in these numbers is worth a second version.

Of the time for warm files, about a fifth is `JSON.parse`, and encoding and decoding text is under 3%.
