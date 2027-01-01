# 01 Structure: bodies, blocks, attributes

Notation: `input => output`. `\n` is a line feed. Errors are described in 04.
A file is parsed completely first. If parsing yields any error, nothing is converted and the
promise rejects with the parse message. Conversion errors (this file) happen only after a clean parse.

## Body

- A file is a body; its result is a JSON object. Empty file, only blank lines, only comments => `{}`.
- Items: attribute `name = expr` or block `type labels... { body }`. Each item ends with a line feed
  or the end of the file. Blank lines and comments may appear anywhere between items.
- The last item needs no line feed: `a = 1` => `{"a":1}`.

## Attributes

- `a = 1` => `{"a":1}`. The value rules are in 02.
- Any identifier is a valid name, also keywords: `null = 1`, `true = 2`, `for = 3`, `if = 4` are attributes.
- The name must be bare: `"a" = 1` is an error, `a.b = 1` is an error, `10 = 1` is an error.
- The same name twice in one body is a parse error (04, "Attribute redefined").

## Blocks

- Labels are quoted strings or bare identifiers, mixed freely, any count.
- No label: `b {}` => `{"b":[{}]}`. Always an array, also for one block.
- With labels each label is one object level; the array sits at the innermost label:
  - `b "l" {}` => `{"b":{"l":[{}]}}`
  - `b "l" m "n" { x = 1 }` => `{"b":{"l":{"m":{"n":[{"x":1}]}}}}`
- Repetition appends to the array in source order; different labels become sibling keys:
  - `b { x = 1 }`, `b { x = 2 }` => `{"b":[{"x":1},{"x":2}]}`
  - `b "l" "m" {x=1}`, `b "l" "n" {x=2}`, `b "l" "m" {y=3}` => `{"b":{"l":{"m":[{"x":1},{"y":3}],"n":[{"x":2}]}}}`
- Blocks need not be adjacent. Nested blocks follow exactly the same rules.
- Different label counts are fine while no path ends where another continues:
  `b "x" "m" {}`, `b "l" {}` => `{"b":{"l":[{}],"x":{"m":[{}]}}}`.

### Conflicting label counts (conversion error)

Process blocks in source order. Walk from the block type through the labels; at each key:

1. A labelled block meets an array where it needs an object (an earlier block ended there):
   `Unable to convert Block to JSON: ` + type and all labels of the current block joined with `.`
   - `b {}`, `b "l" {}` => `... Unable to convert Block to JSON: b.l`
   - `b "l" "m" {}`, `b "l" "m" "n" "o" {}` => `... Unable to convert Block to JSON: b.l.m.n.o`
2. The block ends at a key that already holds an object (an earlier block continued there):
   `invalid HCL detected for "K" block, cannot have blocks with and without labels`
   where K is the last key: the last label, or the type when there is no label.
   - `b "l" {}`, `b {}` => `... invalid HCL detected for "b" block, cannot have blocks with and without labels`
   - `b "l" "m" {}`, `b "l" {}` => K is `l`

Only the first conflict in source order is reported. The message starts with
`convert to HCL: convert file: convert body: convert block: `; for a conflict inside nested blocks,
`convert body: convert block: ` is repeated once for each enclosing block:
`o { b {} \n b "l" {} }` => `convert to HCL: convert file: convert body: convert block: convert body: convert block: Unable to convert Block to JSON: b.l`.
The body of a block is converted before the block itself is inserted, so an inner conflict wins over the outer one.

### Attribute and block with one name

Allowed. The attribute wins whatever the order and the block is dropped:
`b = 1`, `b {}` => `{"b":1}`; `b "l" {}`, `b = 1` => `{"b":1}`; `b = [1]`, `b {}` => `{"b":[1]}`.
No merging, also when the attribute is an object or an array. Blocks are processed first, so a label
conflict between blocks of that name is still an error.

### Form of a block

- The opening brace is on the line of the block type. A line feed before `{` is an error.
- After `{`, one of three forms:
  1. `{}` (spaces or an inline comment inside are fine).
  2. `{ name = expr }` on one line: exactly one attribute, no nested block. The expression itself may
     span lines when it is in brackets: `b { x = [\n1,\n2] }` => `{"b":[{"x":[1,2]}]}`.
  3. `{` line feed, items, `}`. Every item, also the last, needs its own line feed before `}`.
- After `}` a line feed or the end of the file must follow: `b {} b {}` is an error.

### Label text

- A quoted label takes the string escapes of 03 (`\n`, `\"`, `\u00e9`, `\U0001F600`, `\t`, `$${` -> `${`).
  `b "a\nb" {}` => key with a real line feed. `b "$${x}" {}` => key `${x}`. `b "" {}` => key `""`.
- `${` or `%{` in a label is an error.
- After the escapes, `$${` becomes `${` and `%%{` becomes `%{` in a label. This differs from values, which keep the
  doubled form (03).
- Label text is NOT Unicode-normalised: `b "e\u0301" {}` keeps the two characters. Values are (03).

## Comments and white space

- `#` and `//` run to the end of the line; the line feed still ends the item. `/* ... */` does not nest.
- An inline comment may span lines and is not a line feed: `a /* x\ny */ = 1` => `{"a":1}`;
  `a = 1 /* x\ny */\nb = 2` is fine. `a = 1 /* x */ b = 2` is an error.
- A `/*` without `*/` is not a comment: it is read as the operators `/` and `*`.
- White space is space and tab only. U+00A0 and other Unicode spaces are invalid characters.
- CRLF is one line end: `a = 1\r\nb = 2\r\n` works. A lone CR is an invalid character.

## Identifiers

- First character: a Unicode letter (ID_Start) or `_`. Then ID_Continue or `-`.
  `x-y_z1 = 1`, `é = 1`, `_a = 1` are valid. `-a`, `1a` are not.
- Identifiers are never normalised, neither as names, labels and keys nor inside copied text. `e\u0301 = 1` and
  `\u00e9 = 2` are two different attributes.

## Encoding

- One leading U+FEFF is ignored: `\ufeffa = 1` => `{"a":1}`. It takes no column. Elsewhere outside a string it is an
  invalid character.
- A lone surrogate in the JavaScript string becomes U+FFFD before parsing: `a = "\ud800"` => `{"a":"\ufffd"}`.
- U+0000 inside a quoted string is kept; outside it is an invalid character.

## Key order of every object in the result

- The original goes through JSON text with sorted keys and `JSON.parse`. So:
  1. keys that are canonical array indices (`"0"`, `"2"`, `"10"`, not `"01"`) come first in numeric order,
  2. then all other keys sorted by their UTF-8 bytes (equals code point order, NOT UTF-16 order).
- Source order is never kept: `b = 1`, `a = 2` => `{"a":2,"b":1}`.
- `{"10"=1,"2"=1,"b"=1,"B"=1,"01"=1,""=1}` => `{"2":1,"10":1,"":1,"01":1,"B":1,"b":1}`.
- U+FFFF sorts before U+1F600.
- `__proto__` is an ordinary own property at any level, as `JSON.parse` makes it, and never changes the
  prototype: `__proto__ = {x=1}` => own key `__proto__` with `{"x":1}`; also as a label, a block type
  and an object key. `constructor` and `toString` are ordinary too.
- Result objects are plain objects with `Object.prototype`.
