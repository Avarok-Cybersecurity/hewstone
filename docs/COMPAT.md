# Compatibility with @cdktf/hcl2json 0.21.0

| Function | hewstone |
|---|---|
| `parse(filename, contents)` | same arguments, results, types and error messages |
| `convertFiles(workingDirectory)` | same |
| `getReferencesInExpression(filename, expression)` | not there |
| `getExpressionAst(filename, expression)` | not there |
| `wrapTerraformExpression(input)` | not there |
| `TFExpressionSyntaxTree` and the other types for expressions | not there |

"Same" means that the JSON is deep-equal, key order included, and that the message of an error is the same text. How it
was checked: [design/04-proof.md](design/04-proof.md).

Both functions return promises and never throw at the call. `convertFiles` reads the `.tf` and `.tf.json` files of one
folder, not of the folders in it. It prints a line with `console.error` and gives `{}` when there are none, as the original does.

## Differences

Each one is deliberate. `compat/differences.mjs` names the first three, and CI fails on any other.

| Input | @cdktf/hcl2json 0.21.0 | hewstone | Why |
|---|---|---|---|
| a number with more than 154 digits inside a text or a key | rounded to 512 bits, then written out | all digits | what the file says |
| a number with a huge exponent inside a text or a key, such as `{1e1000000 = 1}` | writes every zero: 7 seconds for a million. `a = 1e646456992`, also outside of a text, gives no answer within a minute | an error from 4,096 digits; outside of texts the number as it is, at once | a short input must not stop a program |
| more than 300 levels of nesting | works up to between 1,500 and 2,000, then `Maximum call stack size exceeded`; far beyond, the module ends with `fatal error: malloc deadlock` in the output and gives no further answers | the error `Nested more than 300 levels deep.` with the place | the same answer whatever the engine and its stack |
| `__proto__` as a key in a `.tf.json` file | `convertFiles` writes into `Object.prototype`, for the whole program | an ordinary key | files must not change a program |
| an object in one `.tf.json` file where another has `null` | `Cannot set properties of null` | the object is taken | the error was not meant |
| two wrong operands in one file | names one of them, not always the same | always the first | the same input gives the same answer |
| a wrong escape such as `\x` before rare invisible characters | shown as Go shows them | a few are shown by another escape | no table of them is included |

Messages that come from Node.js itself, for folders that cannot be read or JSON that is not valid, are those of
your version of Node.js.

## Surroundings

- Node.js 20 or newer. CommonJS, ES modules and TypeScript types, as before.
- In browsers and workers the package gives `parse`.
- Nothing is written to disk, and nothing but the folder given to `convertFiles` is read.
