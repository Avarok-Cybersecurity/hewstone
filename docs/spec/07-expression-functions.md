# 07 Functions for single expressions

Written from runs of the published package, its README and its type declarations, before any code for these functions.
`F` is the file name, `D` a diagnostic as in 04 (`F:RANGE: Summary; Detail`).

```ts
getExpressionAst(filename: string, expression: string): Promise<ExpressionType | null>;
getReferencesInExpression(filename: string, expression: string): Promise<Reference[]>;
wrapTerraformExpression(input: string): { wrap: string; wrapOffset: number };
TFExpressionSyntaxTree // type guards `is...Expression`, `isNameTraversalPart`, `isIndexTraversalPart`, `getChildWithValue`
```

## getExpressionAst

The text is one expression in the grammar of 02 and 03, without the `${ }` around it. Line ends are white space around and in it. Nothing is evaluated.

### Errors

`getExpressionAst errors on input string 'TEXT': D ` with a space at the end. Only the first diagnostic is shown. With `n` more the text is
`D, and n other diagnostic(s) `.

- Positions: the first line is 0 and its first column is 0. Later lines are 1, 2, ... and their first column is 1: `\na b` => `F:1,3-4`.
- The diagnostics, their order and recovery are those of 04 and 04b. After a whole expression another token gives the message (G S)
  `Extra characters after expression; An expression was successfully parsed, but extra characters were found after it.`
- Text that is not a string is shown as in 06 (`<undefined>`), which is never an expression.

### Nodes

`{children, type, meta, range}`; the keys of `meta` are sorted. A range is `{start, end}` of `{line, column, byte}` with the positions above; `byte`
counts UTF-8 bytes from 0. In `meta`, `value` is always the source text of the node, and every `...Expression` the source text of a child.

| `type` | for | `range` | `children` | further `meta` |
|---|---|---|---|---|
| `literalValue` | number, `true`, `false`, `null`, text in a template | all of it | | `type`: `number`, `bool`, `dynamic` (null), `string` |
| `scopeTraversal` | name with fixed steps | all of it | | `fullAccessor`, `traversal` |
| `relativeTraversal` | fixed steps after anything else | all of it | source | the same, `sourceExpression` |
| `index` | `a[b]`, where `b` is no literal | the `[` | `a`, `b` | `collectionExpression`, `keyExpression` |
| `splat` | `a.*`, `a[*]` | marker: `.*` or `[*]` | source, each | `anonSymbolExpression`, `eachExpression`, `markerRange`, `sourceExpression` |
| `function` | call | name up to and with `(` | arguments | `argsRanges`, `closeParenRange`, `expandedFinalArgument` (a boolean), `name`, `nameRange`, `openParenRange` |
| `unaryOp` | `-`, `!` | the sign | operand | `operator`: `negate`, `logicalNot`; `returnType`, `symbolRange`, `valueExpression` |
| `binaryOp` | operators | that of the left side | left, right | `lhsExpression`, `operator`, `returnType`, `rhsExpression` |
| `conditional` | `a ? b : c`, `%{if}` | that of the condition | three | `conditionExpression`, `trueExpression`, `falseExpression` |
| `tuple` | `[...]` | the `[` | items | |
| `object` | `{...}` | the `{` | key, value, key, value... | `items`: source of key => source of value; of two equal keys the last |
| `for` | `for` in brackets, `%{for}` | the bracket, or the marker | collection, key if any, value, condition if any | below |
| `template` | text with parts, also plain text | that of the first part | parts | |
| `templateWrap` | `"${a}"` | all of it with the quotes | `a` | |
| `templateJoin` | around the `for` of a `%{for}` | that of the `for` | the `for` | |
| empty, without `meta` | parentheses; the key of an object; the item of a splat | that of the child; the marker for a splat | the inner one; none for a key that is a single name and for the item of a splat | |

- Operators: `add subtract multiply divide modulo` (`number`), `equal notEqual lessThan lessThanOrEqual greaterThan greaterThanOrEqual logicalAnd logicalOr` (`bool`); `negate` is `number`, `logicalNot` `bool`.
- `for`: `closeRange`, `closeRangeValue`, `collectionExpression`, `conditionalExpression` and `keyExpression` only when there, `groupedValue`, `keyVar` (empty
  without), `openRange`, `openRangeValue`, `valVar`, `valueExpression`. For `%{for}` the two ranges are the whole markers.
- A step of a traversal is `{type, segment, range}`: `nameTraversal` with its name, from the dot on; `indexTraversal` with the number or the quoted text, from
  the `[` or the dot on. `x[true]` and `x[null]` have no `segment`.
- Number in a segment: at most 10 digits, trailing zeros dropped, `1e+20` from 21 digits or below 0.0001 (`x[1e3]` => `1000`, `x[1e-7]` => `1e-07`).
  From an exponent of 10 digits on `1.5e+10` unless all digits fit: the form is the shorter-exponent rule of C's `%.10g`.
- Text in a segment: the value with escapes applied and NFC, between plain quotes, nothing escaped again.
- `fullAccessor`: names with dots, indexes in brackets: `x.0["k"]` => `x[0]["k"]`, `x[true]` => `x[]`. What comes first has neither:
  `f()[0].a` => `0.a`, `f()[null].a` => `a`.
- `name` of a call is without the white space and comments in it, `f:: g()` => `f::g`; `nameRange` is all of it.
- After `.*` the item of the splat starts at the next step: `x.*.y` has `each` with the value `.y`. After `[*]` it starts at the marker: `[*].y`.
  `[*]` takes all steps that follow, `.*` only names and numbers; what follows then is around the splat.

### Parts of templates

- Neighbouring pieces of text are one part, also over several lines of a heredoc. Its value is the source; `~` has no effect on it.
- In `<<-`, the first part starts after the indentation that is taken off (03), if it is text. Nothing else shows that it was taken off.
- `""` has one empty text just after the closing quote, an empty heredoc just after its end marker.
- `%{if}`: condition, then a `template` for each branch. An empty or missing branch has one empty text at the start of the next marker. The text of a branch
  goes from its first to its last part, so `%{if x}a${y}%{endif}` has the `trueExpression` `a${y`.
- `templateWrap` only for quotes around one interpolation, as for values in 03.

## getReferencesInExpression

1. A text that does not begin with `"` gets one on both sides. The result goes through `wrapTerraformExpression` and is read as by `getExpressionAst`; so errors
   show the wrapped text and positions in it.
2. Every `scopeTraversal` in the order of the tree gives `{value, startPosition, endPosition}`: the segments joined by `.` (`x[0].y` => `x.0.y`, `x["k"]` =>
   `x."k"`), and the bytes of its range, counted in the text that was given. A `segment` that is missing ends value and range before it.
3. Of a `for`, in brackets or as `%{for}`, only the collection and the condition are looked at, not the key and the value:
   `${[for a in b.c : d.e if f.g]}` => `b.c`, `f.g`. One in parentheses is not looked at either: `${[for a in (b.c) : a]}` => none. Of two
   parts with the same text the first one counts: in `[for a in b.c : x.y if x.y]` the places are those of the value. In both, a traversal with a step that has the name of a variable of this `for` is
   left out, wherever that step stands: for `a`, `b.a.c` too, but not `b["a"]`.

As the text becomes a string, only what stands in `${ }` and `%{ }` is found: `x.y` => `[]`, `${x.y}` => one.
Escapes that the wrapping adds are not taken off the positions: `a "b" %{if x.y}a%{endif}` starts at 13, not at 11.

Arguments that are no strings reject with the `TypeError` of calling `startsWith` on them.

## wrapTerraformExpression

Synchronous. In this order:

| Input | `wrap` | `wrapOffset` |
|---|---|---|
| `true`, `false`, and everything that JavaScript's `Number` accepts, so also the empty string and white space | as it is | 0 |
| begins with `"`, has a line feed | `<<EOE\n` + text* without its first and last character + `\nEOE\n` | 5 |
| begins with `"`, otherwise | text* | 0 |
| begins with `<<` | with a line feed at the end if there is none | 0 |
| begins with `[` or `{` | as it is | 0 |
| anything else, also with line feeds | `"` + text* + `"` | 1 |

text*: in a text that is in quotes, with or without white space around it, the quotes inside get a backslash, also those that have one
(`"a" "b"` => `"a\" \"b"`). Not if it has a `${` without another `$` in front of it (at its very start that does not count), and not if
there is a line end between the two outer quotes (also a carriage return, U+2028, U+2029).

The declaration file says that an unquoted text with a line feed becomes a heredoc; it does not.
