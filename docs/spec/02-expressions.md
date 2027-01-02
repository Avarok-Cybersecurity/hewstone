# 02 Expressions: value conversion

Nothing is ever evaluated except one prefix operator on a literal. An expression is turned into JSON by
one of two functions: V (value) and S (string form). "Source text of E" is always the exact source
slice from the first to the last character of E, with inner white space, line feeds and comments, and without
anything outside E.

## V(E): the value of an attribute, tuple item or object item

| Expression | Result |
|---|---|
| number literal | JSON number (below) |
| `true`, `false`, `null` | the same JSON value |
| `-` or `!` directly on a literal | computed (below) |
| quoted string or heredoc | 03 |
| tuple `[...]` | array of V(item) |
| object `{...}` | object, keys below, values V(item) |
| everything else | the string `"${" + source text of E + "}"` |

"Everything else": traversal, index, splat, call, binary operator, conditional, `for` in both brackets,
parentheses, prefix operator on a non-literal.

- `a = x` => `"${x}"`; `a = x.y /* c */ # d` => `"${x.y}"`
- `a = 1+2` => `"${1+2}"`; `a = 1  +   2` => `"${1  +   2}"`; `a = 1 /* c */ + 2` => `"${1 /* c */ + 2}"`
- `a = (1)` => `"${(1)}"`; `a = ("s")` => `"${(\"s\")}"`; `a = ( x )` => `"${( x )}"`: parentheses are kept
- `a = (\n x\n + 1\n)` => `"${(\n x\n + 1\n)}"` with real line feeds
- `a = f(\n 1,\n # c\n x,\n)` => `"${f(\n 1,\n # c\n x,\n)}"`
- `a = x ? "a" : "b"` => `"${x ? \"a\" : \"b\"}"`; `a = true ? 1 : 2` => `"${true ? 1 : 2}"`
- `a = [1,2][0]` => `"${[1,2][0]}"`; `a = {a=1}.a` => `"${{a=1}.a}"`; `a = "abc".x` => `"${\"abc\".x}"`;
  `a = 5[0]`, `a = null.x`, `a = true[0]`, `a = 1.x` likewise
- `a = [for x in y : x]` => `"${[for x in y : x]}"`; `a = {for k, v in y : k => v...}` => `"${{for k, v in y : k => v...}}"`
- Text inside is copied, so escapes, `$${` and decomposed characters stay as written: `a = f("\t")` => `"${f(\"\\t\")}"`.
- `a = 1 / 0`, `a = 1 + "x"`, `a = f()` with an unknown name: no error, text only.

## Prefix operators

When the operand token directly after the operator (white space and comments between are allowed) is a
number, `true`, `false` or `null` and nothing binds tighter to it, V computes the result:

- `-1`, `- 1`, `-/*c*/1` => `-1`; `-1.5e3` => `-1500`; `-0` => negative zero; `!true` => `false`; `!false` => `true`.
- `-true` => conversion error `F:L,C-L,C2: Invalid operand; Unsuitable value for unary operand: number required.`, range of the operand.
- `!1` => the same with `bool required.`
- `-null`, `!null` => `F:range: Operation failed; Error during operation: argument must not be null.`, range of the whole expression.
- These errors come with the envelope
  `convert to HCL: convert file: convert body: convert expression: ` (no square brackets), with
  `convert body: convert block: ` repeated per enclosing block before the last `convert body: `. Nesting in
  tuples, objects and `"${...}"` adds nothing.
- All blocks of a body are converted before its attributes; items in source order; then the first error is reported.
  With failing expressions in two attributes of one body the original picks one at random (hash order). Use source order.

Otherwise text: `--1` => `"${--1}"`, `-(1)` => `"${-(1)}"`, `-x`, `-"5"`, `!"true"`, `-[1]`, `!!true`, `-1[0]`, `-1.x`.
`-1 + 2` is binary => `"${-1 + 2}"`.

## Number literals

- Syntax: digits, optional `.` digits, optional `e`/`E` with optional sign and digits. `1.e3` is accepted (1000).
  Leading zeros are decimal: `007` => 7. No hex, no `_`, no leading `.`, no leading `+`.
- `1.2.3` is one token and an error, `1e` is `1` followed by `e` (04).
- The value is the decimal value rounded to a 512-bit binary mantissa, written to JSON as decimal text and read by
  `JSON.parse`, so in practice the nearest double: `1.50` => 1.5, `9007199254740993` => 9007199254740992,
  `123456789012345678901234567890` => 1.2345678901234568e+29.
- Above the double range the result is JavaScript `Infinity` (or `-Infinity`): `1e400` => Infinity. Below it: `1e-400` => 0, `-1e-400` => -0.
- Exponent far out of range: an attribute value from about 1e646456993 (2^(2^31)) up to exponent field 2147483646 or so fails with
  `convert to HCL: marshal json: json: error calling MarshalJSON for type json.SimpleJSONValue: cannot serialize infinity as JSON`
  (also for a negated or nested number; any conversion error wins over it). Example `1e1000000000`.
  `1e2147483647` and above, and `1e-9223372036854775808`, are parse errors "Invalid number literal" (04). `1e-2147483649` => 0.
- If all digits are 0, every exponent of 64 bits is fine: `0e9223372036854775807`, `0e-9223372036854775808` => 0; one more is an invalid literal.

## Number text N (in keys and inside templates)

Plain decimal notation, never an exponent, no trailing zeros, shortest digits that identify the 512-bit value
(all digits up to about 154 significant ones are kept exactly):

- `1.50` => `1.5`, `007.10` => `7.1`, `10.0` => `10`, `1e3` => `1000`, `1e-7` => `0.0000001`, `1e21` => `1000000000000000000000`,
  `1e100` => 1 and 100 zeros, `1e400` => 1 and 400 zeros, 40 digits of `0.333...` => all 40 digits.
- 200 digits `1234567890` repeated => the first 150 digits, then `12346`, then zeros to 200 digits.
- Overflowed value => `+Inf`.

## Tuples and objects

- Tuple items are separated by commas; a trailing comma is fine; line feeds are free. `[]` => `[]`.
- Object items are `key = value` or `key : value`, mixed freely, separated by a comma or by at least one line feed, or by a
  comma and line feeds. Trailing comma fine. `{}` => `{}`.
- Inside an object, a line feed ends an item: `{b = 1\n + 2}`, `{b = \n 1}` and `{b \n = 1}` are errors, unless
  within inner brackets. A comma after a line feed (`{b = 1\n , c = 2}`) is an error.
- A tuple does not care: `[1 +\n 2]` => `["${1 +\n 2}"]`, `[1\n, 2]` => `[1,2]`.
- Inside `(...)`, call arguments and `[...]`, line feeds are white space; inside a nested `{...}` they count again.
- Duplicate keys: the last one wins: `{a=1,a=2}` => `{"a":2}`. Duplicates are compared after key conversion:
  `{x = 1, "x" = 2}` => `{"x":2}`, `{1.0=1, 01=2}` => `{"1":2}`. Order of keys: see 01.

### Keys

The key expression is a full expression (up to `=` or `:`), converted in this order:

1. A single identifier, also `true`, `null`, `in`, `if` (not `for` as the first key, which starts a `for` expression):
   the name itself. `{true = 1}` => key `true`. `{x-y = 1}` => key `x-y`.
2. An absolute traversal (identifier followed by `.name`, `.0`, `[literal]` only): its source text without `${}`:
   `{x.y = 1}` => `x.y`; `{x[0] = 1}` => `x[0]`; `{x . y = 1}` => `x . y`; `{x["k"] = 1}` => `x["k"]`; `{x.0.y = 1}` => `x.0.y`;
   `{x[null] = 1}` => `x[null]`, `{x /* c */ .y = 1}` => `x /* c */ .y`. The literal is a number, string without
   interpolation, `true`, `false` or `null`.
3. Anything else: S(key), below.
   - `{"x" = 1}` => `x`; `{"a${ x }" = 1}` => `a${x}`; `{"${x}" = 1}` => `${x}`; `{"$${x}" = 1}` => `$${x}`; `{"" = 1}` => empty key
   - `{1 = 2}` => `1`; `{1.50 = 1}` => `1.5`; `{-1 = 1}` => `${-1}`; `{-true = 1}` => `${-true}` (not computed, no error)
   - `{(x) = 1}` => `${(x)}`; `{( x ) = 1}` => `${( x )}`; `{("x") = 1}` => `${("x")}`; `{f(x) = 1}` => `${f(x)}`
   - `{x[y] = 1}` => `${x[y]}`; `{x[1+1] = 1}` => `${x[1+1]}`; `{x[-1] = 1}` => `${x[-1]}`; `{x[*] = 1}` => `${x[*]}`;
     `{"a".b = 1}` => `${"a".b}`; `{true.x = 1}` => `${true.x}`; `{[1] = 1}` => `${[1]}`; `{1+1 = 2}` => `${1+1}`
   - `{x ? y : z = 1}` => `%{if x}${y}%{else}${z}%{endif}`

## S(E): string form (keys and template parts)

| Expression | Result |
|---|---|
| string literal without interpolation | its text as in 03 |
| number | N |
| `true`, `false`, `null` | `true`, `false`, `null` |
| quoted string or heredoc with parts | S of each part joined, also for `"${E}"` alone: S(E) |
| conditional `c ? a : b` | `%{if ` + source text of c + `}` + S(a) + (`%{else}` + S(b), left out when S(b) is empty) + `%{endif}` |
| everything else | `"${" + source text of E + "}"` |

- Tuples, objects, `for`, parentheses and prefix operators are "everything else" here: `"x${-1}"` => `x${-1}`, `"x${[1]}"` => `x${[1]}`, `"x${(1)}"` => `x${(1)}`.
- `"x${a  ==  1 ? b : c}"` => `x%{if a  ==  1}${b}%{else}${c}%{endif}`
- `"x${a ? "b" : ""}"` => `x%{if a}b%{endif}`; `"x${a ? "" : "b"}"` => `x%{if a}%{else}b%{endif}`
- `"x${a ? b ? 1 : 2 : c}"` => `x%{if a}%{if b}1%{else}2%{endif}%{else}${c}%{endif}`
- `"x${(a ? b : c)}"` => `x${(a ? b : c)}`: parentheses stop it. `"x${a ? b : null}"` => `x%{if a}${b}%{else}null%{endif}`

## Accepted grammar

Precedence from loose to tight: conditional (right associative, condition is a binary expression); `||`; `&&`; `== !=`;
`< > <= >=`; `+ -`; `* / %`; prefix `- !`; postfix `.name`, `.0`, `[expr]`, `.*`, `[*]`. All binary levels are
left associative and chaining is allowed (`1 < 2 < 3`, `a == b == c`).

- Names and calls: `f()`, `f( )`, `f (1)`, `f(1, x)`, `f(1,)`, `f(x...)`, `f(x ...)`. Namespaces: `a::b(1)`, `a :: b(1)`, `a::b::c(1)`;
  without `(` an error. A name followed by a line feed and `(` is not a call outside brackets.
- Traversal: `x.y`, `x . y`, `x.0`, `x.0.y`. `x.0.1` is an error (04). After `.` a line feed is an error outside brackets; `(x\n.y)` is fine.
- Index: `x[0]`, `x[ 0 ]`, `x["k"]`, `x[y.z]`, `x[1.5]`, `x[-1]`, `x[null]`, `x[\n0\n]`.
- Splats: `x.*`, `x.*.y`, `x.*.0`, `x.*[0].y`, `x[*]`, `x[ * ]`, `x[*].y[0]`, `x[*][*]`, `x.y[*].z[1].w`. `x.*.*` is an error.
  Around the star of `[*]` line ends count as they do outside the brackets: `(x[\n*\n])` is valid, `a = x[\n*]` is not.
- For: `[for v in c : e]`, `[for k, v in c : e if cond]`, `{for v in c : k => e}`, `{for k, v in c : k => e... if cond}`; line feeds are free in both brackets.
  `[for]`, `{for = 1}` and `{for : 1}` are errors: `for` as the first word always starts a `for`.
