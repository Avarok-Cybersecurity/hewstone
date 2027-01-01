# 1. Interface

The functions are those of @cdktf/hcl2json 0.21.0, so that changing the import is the whole change:

```ts
export function parse(filename: string, contents: string): Promise<Record<string, any>>;
export function convertFiles(workingDirectory: string): Promise<Record<string, any>>;
```

`Record<string, any>` is the original's type. A stricter one would break programs that compile today.

**Error messages are part of the interface.** People print them, and some programs look for the place in them. They are the same,
word for word, also when one text has many errors.

**Left out: the functions for single expressions.** `getExpressionAst` returns the syntax tree of HashiCorp's parser with its
names of types. To copy that, a second parser with the same inner structure would be needed. Whoever works on expressions is better
served by that parser itself, in [@cdktn/hcl2json](https://www.npmjs.com/package/@cdktn/hcl2json).

**No extra options.** Nothing here has a setting. The limits are constants, and [COMPAT.md](../COMPAT.md) names them.

**No crate on crates.io.** The library is a crate of its own in this repository, but its only user is the npm package.
