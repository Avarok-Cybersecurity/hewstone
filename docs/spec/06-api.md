# 06 API

Package main module, CommonJS, with type declarations:

```ts
export declare function parse(filename: string, contents: string): Promise<Record<string, any>>;
export declare function convertFiles(workingDirectory: string): Promise<Record<string, any>>;
```

`parse.length` is 2, `convertFiles.length` is 1. The original also exports `getReferencesInExpression`, `getExpressionAst`, `wrapTerraformExpression` and
`TFExpressionSyntaxTree`; they are outside this specification.

## parse

- Always returns a native promise and never throws synchronously, whatever the arguments.
- Resolves to a fresh plain object (prototype `Object.prototype`, not frozen); two calls never share objects.
- Rejects with a plain `Error`: `name` is `Error`, no extra enumerable properties, only `message` (and `stack`). The text is in 04, 02 and 01.
- No state is kept between calls. Calls may overlap freely; each gets its own answer. An error does not affect later calls.
- `then` callbacks run asynchronously, never before the calling code has finished.

### contents

- Empty string or only white space => `{}`.
- Characters are taken as UTF-8: lone surrogates become U+FFFD.
- Values that are not primitive strings are not converted with `String()`. The original parses a text like `<undefined>`, `<null>`, `<number: 12>`, `<boolean: true>`, `<object>`, so every one
  of `undefined`, `null`, numbers, booleans, objects, arrays, Buffers, `String` objects, symbols and a missing argument rejects with
  `parse config: [F:1,1-2: Argument or block definition required; An argument or block definition is required here.]`

### filename

- Used only as text in messages, before every `:line,column`, also inside "was already set at". Not resolved, not checked, not opened.
- The extension has no effect: `t.tf.json` with HCL content is parsed as HCL; with JSON content it fails like any other name.
- Copied unchanged, with spaces, slashes, colons, line feeds, `%`; the empty string gives `[:1,5-6: ...`; lone surrogates become U+FFFD.
- Non-strings become: `undefined` or missing `<undefined>`, `null` `<null>`, `5` `<number: 5>`, `true` `<boolean: true>`, objects and arrays `<object>`.
  They do not prevent success: `parse(undefined, "a = 1")` => `{"a":1}`.

## Result values

- Strings, booleans, `null`, arrays, plain objects, numbers. Numbers may be `Infinity`, `-Infinity` and `-0` (02), because the text goes through `JSON.parse`.
- Key order as in 01, `__proto__` is an own property.

## Case files

`cases/*.json` are arrays of `{name, filename, input, output}` or `{name, filename, input, error}`. Compare `output` by `JSON.stringify` of both sides (this checks the key
order; `Infinity` shows as `null` and `-0` as `0`) and `error` with `message` exactly. In the files a lone surrogate is written `\ud800`.

- `structure`, `expressions`, `templates`, `heredocs`, `mixed`: value rules and some errors.
- `errors-grammar`, `errors-positions`, `errors-recovery`, `errors-frequent`: written by hand.
- `errors-mutations`: one-token changes of 30 valid snippets, every result type.
- `convert-files`: see 05.

One kind of input depends on hash order in the original: two attributes of one body whose prefix operator fails (02). Such inputs are left out of the case files.
