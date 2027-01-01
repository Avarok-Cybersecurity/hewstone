# 2. Architecture

```
js/src/index.ts     files and Node.js          js/src/browser.ts   no files
js/src/expressions.ts, wrap.ts, syntax-tree.ts   the functions for expressions and their types
js/src/folder.ts    merging the files of a folder; gets what it reads through an interface
js/src/module.ts    text into the module, text out, one instance for all calls
crates/hewstone-wasm     six exported functions around two buffers
crates/hewstone
  convert/    valid text -> JSON text, in one pass
  diagnose/   invalid text -> messages; an expression -> its nodes
  tree/       the nodes of an expression -> JSON of the tree or of the references
  unicode/    names, normal form NFC, and counting visible characters
```

**Two readers.** A converter that also explains every mistake has to keep positions and alternatives for cases that almost
never happen. Here the first reader only knows "not valid" and stops. The second one then starts again from the beginning. It splits
the text into tokens and follows the original's rules for going on after an error. Fuzzing checks that the two agree: when the first
refuses a text, the second always finds a reason.

**The second reader also gives the syntax trees.** It has the positions that a tree needs, and a wrong expression gets the same
messages as in a file. It notes the nodes in one list, and only the functions for expressions use it.

**No recursion.** Both readers keep what is open, such as a bracket or a block, in a list on the heap. The stack of WebAssembly differs between
engines and cannot be set by the module, so a reader that calls itself would end at another depth in each. With the list, the
limit of 5,000 levels holds everywhere, and the next call works as if nothing had happened.

**JSON text, not objects, leaves the module.** Building JavaScript objects from WebAssembly takes a call for each value.
`JSON.parse` builds them all from one text, and engines are very good at it.

**Sorted keys.** The original writes the keys of an object in the order of their bytes. Each object notes where its items
were written. When they are in order already, which is checked first, nothing is moved.

**Base64.** The module is part of a script as text. That takes a third more space than a `.wasm` file, and it works with every bundler
without configuration.

**If the module ever stops in the middle of its work**, for example because there is no memory left, all later calls get a new one.
