# 1. Interface

The functions are those of @cdktf/hcl2json 0.21.0, so that changing the import is the whole change:

```ts
export function parse(filename: string, contents: string): Promise<Record<string, any>>;
export function convertFiles(workingDirectory: string): Promise<Record<string, any>>;
export function getReferencesInExpression(filename: string, expression: string): Promise<Reference[]>;
export function getExpressionAst(filename: string, expression: string): Promise<ExpressionType | null>;
export function wrapTerraformExpression(input: string): { wrap: string; wrapOffset: number };
```

`Record<string, any>` is the original's type. A stricter one would break programs that compile today.

**Error messages are part of the interface.** People print them, and some programs look for the place in them. They are the same,
word for word, also when one text has many errors.

**The tree is the original's, oddities included.** Ranges count lines from 0 and columns from 0 or 1, the type of `expandedFinalArgument` says
string where the value is a boolean, and `getReferencesInExpression` finds only what stands in `${ }` or `%{ }`. Programs are written against
these results, so they stay. [Specification 07](../spec/07-expression-functions.md) lists them.

**No extra options.** Nothing here has a setting. The limits are constants, and [COMPAT.md](../COMPAT.md) names them.

**No crate on crates.io.** The library is a crate of its own in this repository, but its only user is the npm package.
