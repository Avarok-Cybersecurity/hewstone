# 04 Errors: envelope, positions, recovery, messages outside templates

Notation: F is the filename argument. `q` in examples is a line that gives a visible follow-up error.

## Envelope

- Parse errors: `parse config: [` + all diagnostics in order, joined by ONE SPACE + `]`. All are reported, no limit
  (20,000 bad lines give a message of 3.6 million characters).
- A diagnostic is `F:RANGE: Summary; Detail`. Conversion errors have another envelope, see 01 and 02.
- RANGE is `L,C-C2` when start and end are on one line, else `L,C-L2,C2`. End is exclusive. Lines and columns start at 1.
  Empty range at the end of the input: `1,5-5`.
- Range of a token: from its first to after its last character. A line feed token runs to column 1 of the next line: `1,5-2,1`.
  A `#` or `//` comment includes its line feed, so an error "at the end of the line" starts at the comment:
  `a = # c\n` => `1,5-2,1`. Multi-character tokens count as one: `=>`, `::`, `...`, `==`, `&&`, `${`, `%{`, identifiers, numbers (`1.2.3`).
- End-of-file token: empty range after the last character, on a new line when the input ends with a line feed (`2,1-1`).

### Columns

- One column per grapheme cluster (UAX 29, extended, without the Indic conjunct rule): `\u00e9` 1, `e\u0301` 1, each CJK character 1 (not 2),
  an emoji 1, ZWJ family 1, each flag 1, skin tone emoji 1, Hangul jamo L+V 1, U+0E33 1, U+200B 1, `\u0915\u094d\u0937` 2. Clusters are counted inside each token.
- Not as in UAX 29: no new cluster begins with a pictograph after a flag or a Hangul syllable and a joiner; U+FFFD never joins with what is before or after it.
- In a string escape sequences count on their own, so a mark after a wrong one is a column (`"\e\u0301\E"`, with the mark itself => 2-4, 5-7).
- A tab is 1 column. U+0000 is 1. A leading BOM is 0.
- Only `\n` and `\r\n` start a new line, also in comments and strings. A lone CR and U+2028 are 1 column each.

## Order of diagnostics

1. First all lexical diagnostics of the WHOLE file, in source order (next section).
2. Then the parser's diagnostics in the order in which they are found: so a lexical error usually shows twice,
   `a = 1;` => `1,6-7: Invalid character; The ";" ...` then `1,6-7: Missing newline after argument; ...`.
3. Attribute redefinition is added after the diagnostics of its own expression.

## Lexical diagnostics (phase 1)

Each is the range of the offending character. Found anywhere outside quoted text, heredoc text and comments, but also inside `${ }` and `%{ }`.

| Character | Summary; Detail |
|---|---|
| `;` | `Invalid character; The ";" character is not valid. Use newlines to separate arguments and blocks, and commas to separate items in collection values.` |
| `'` | `Invalid character; Single quotes are not valid. Use double quotes (") to enclose strings.` |
| backtick | ``Invalid character; The "`" character is not valid. To create a multi-line string, use the "heredoc" syntax, like "<<EOT".`` |
| `&` | `Unsupported operator; Bitwise operators are not supported. Did you mean boolean AND ("&&")?` |
| `\|` | `Unsupported operator; Bitwise operators are not supported. Did you mean boolean OR ("\|\|")?` |
| `~` | `Unsupported operator; Bitwise operators are not supported. Did you mean boolean NOT ("!")?` |
| `^` | `Unsupported operator; Bitwise operators are not supported.` |
| raw line feed(s) in a quoted string | `Invalid multi-line string; Quoted strings may not be split over multiple lines. To produce a multi-line string, either use the \n escape to represent a newline character or use the "heredoc" multi-line template syntax.` |
| any other unusable character (`@ $ \`, U+00A0, a lone CR, control characters, other Unicode, U+FEFF) | `Invalid character; This character is not used within the language.` |

(`\|` in the table stands for a single `|`; `\n` in the multi-line text is a backslash and an n.)

Limits per file (each kind has its own counter):

- `;`: only the first one. Backtick: only the first one.
- `'`: only the FIRST and the THIRD one (`'x' 'y' 'z'` => `1,5` and `1,9`; `'don't'` => `1,5` and `1,11`; `''` => `1,5`).
- `& | ^ ~` together: only the first FOUR (`& & & & &` => four; `1 | 2 & 3 ^ 4 ~ 5 | 6` => the last `|` is silent).
- Line feeds in strings and "not used" characters: all.

- Consecutive raw line feeds in a string are one token and one diagnostic (`"x\n\n\ny"` => `1,7-4,1`). Each further separate one is reported again; an
  unclosed quote therefore gives one per following line: a string runs on until the next `"`.
- A lone CR in a quoted string is such a line feed token of one column (`1,7-8`). In a heredoc it breaks the heredoc:
  `<<E\nx\ry\nE\n` => `2,2-4,1: Invalid character; This character is not used within the language.` then the same range with "Unterminated template string".
- A backslash before the end of the file or before a line feed in a string is an "Invalid character" too: `"\` => `1,6-7`.

## Recovery: the flag R

The parser keeps one flag R for the whole file, false at the start. Once true it is never reset.
Each parser message below has two marks:

- G (guarded): reported only while R is false. A (always): reported in any state.
- S: sets R. N: does not set it.

So after the first S error, only A messages can follow, for the rest of the file: `a = )\nb = )` => one error; `a b\nc d` => two.

Where parsing goes on:

1. When a construct reports an S error, it skips to its own closing bracket (nested brackets are skipped as pairs), and every enclosing construct is left at once.
   If that closing bracket never comes, everything up to the end of the file is skipped: `a = [1}\nq` => one error.
2. Exceptions: parentheses `(1 2)`, operands, `.name` and top-level expressions do not search a bracket.
   "Missing function name" and "Missing open parenthesis" search the next `(` anywhere later in the file and then its `)`:
   `a = a::b\nq` => one error; `a = a::b\nq\n(\nq\n)\nq` => also `6,1-2`.
3. Then the attribute is given up: skip to the line feed at bracket depth 0 (pairs opened on the way are skipped as a whole; surplus closing
   brackets are ignored), and go on with the next item: `a = ) {\nq\n}\nq` => second error at line 4.
4. An attribute given up this way still exists: a later one of that name is "Attribute redefined".
5. After an N error parsing goes on normally: `a = x ? 1, 2` => two errors at one place.
6. Suppressed guarded errors: when R was already true, the failing construct returns without a diagnostic, and the enclosing
   construct does not notice and continues at the next token. This can create A errors: `z = )\na = ?` => second error
   `2,6-3,1: Missing false expression in conditional`; `z = )\na = x ? )` => `2,9-10`.

## Messages for body items

Abbreviation: ABD = `Argument or block definition required; An argument or block definition is required here.`

| Mark | Condition => range | Text |
|---|---|---|
| G S | item starts with neither identifier nor `"` => that token | ABD. Then the whole rest of THIS body is skipped: at top level to the end of the file, in a block to its `}` |
| G S | item starts with `"` => the opening quote | `Invalid argument name; Argument names must not be quoted.` Then as above |
| A S | identifier, then something other than `=`, `{`, `"`, identifier => the first identifier | ABD + ` To set an argument, use the equals sign "=" to introduce the argument value.` Then next line (rule 3) |
| G S | after an attribute value a comma => the comma | `Unexpected comma after argument; Argument definitions must be separated by newlines, not commas. An argument definition must end with a newline.` |
| G S | after an attribute value any other token => it | `Missing newline after argument; An argument definition must end with a newline.` |
| A N | name already set in this body => the name | `Attribute redefined; The argument "NAME" was already set at F:RANGE. Each argument may be set only once.` RANGE is always the FIRST definition's name |
| A S | in a block header a line feed => it | `Invalid block definition; A block definition must have block content delimited by "{" and "}", starting on the same line as the block header.` |
| A S | in a block header `=` => it | `Invalid block definition; The equals sign "=" indicates an argument definition, and must not be used when defining a block.` |
| G S | in a block header any other token, also the end of the file => it | `Invalid block definition; Either a quoted string block label or an opening brace ("{") is expected here.` |
| G S | after `}` of a block another token => it | `Missing newline after block definition; A block definition must end with a newline.` |
| G N | end of the file inside a block => its `{` (innermost open block only) | `Unclosed configuration block; There is no closing brace for this block before the end of the file. This may be caused by incorrect brace nesting elsewhere in this file.` |

Block header errors skip a following `{ ... }` only when it starts on the same line: `b c 1 {\nq\n}\nq` => next error at line 4, `b c d\n{` => `{` is then a (suppressed) ABD that ends the body.
`a b\n` is a block header (range of the line feed), `a\n` and `a.b = 1`, `a: 1`, `a == 1`, `a += 1`, `b\n{` are ABD with the equals text.

### One-line blocks `b { ...`, when the token after `{` is not a line feed or `}`

| Mark | Condition => range | Text |
|---|---|---|
| A S | does not start with an identifier => the token | ABD (also for `"x" = 1`) |
| A S | identifier, then `{`, `"` or identifier => from the first identifier to the end of that token | `Argument definition required; A single-line block definition can contain only a single argument. If you meant to define argument "NAME", use an equals sign to assign it a value. To define a nested block, place it on a line of its own within its parent block.` |
| A S | identifier, then anything else => the identifier | ABD + equals text |
| A S | after the value a comma => it | `Invalid single-argument block definition; Single-line block syntax can include only one argument definition. To define multiple arguments, use the multi-line block syntax with one argument definition per line.` |
| A S | after the value a line feed => it | `Invalid single-argument block definition; An argument definition on the same line as its containing block creates a single-line block definition, which must also be closed on the same line. Place the block's closing brace immediately after the argument definition.` |
| G N | after the value the end of the file => the `{` | "Unclosed configuration block" as above |
| G S | after the value anything else => it | `Invalid single-argument block definition; A single-line block definition must end with a closing brace immediately after its single argument definition.` |

Recovery: to the `}` of this block. When the value itself fails, recovery runs past the block's line: `b { x = [1 2] }\nq` => one error only.

Messages inside expressions and templates: see 04b.
