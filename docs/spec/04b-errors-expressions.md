# 04b Error messages inside expressions and templates

Marks G/A and S/N and the recovery rules are defined in 04. "The token" is the one that was found instead of the expected one.

## Most frequent in real files (670 of 61,721 inputs fail)

1. Lexical "Invalid character" followed by ABD (shell, YAML and template files that are not HCL).
2. ABD alone for a file that starts with `{{`, `{`, `<`, `%`, `-`, `[`.
3. `Invalid block definition; Either a quoted ...` and `... A block definition must have block content ...`.
4. `Invalid expression`, alone or with `Missing false expression in conditional` (a `?` or `:` branch on the next line without parentheses).
5. `Invalid argument name`, `Attribute redefined`, `Missing newline after argument`, `Unexpected comma after argument`, `Invalid string literal`, `Unclosed configuration block`.

## Operands

| Mark | Condition => range | Text |
|---|---|---|
| G S | an operand is expected, another token is there (also a line feed outside brackets, `...`, `*`, `}`) => the token | `Invalid expression; Expected the start of an expression, but found an invalid expression token.` |
| G S | an operand is expected, end of the file => empty range there | `Missing expression; Expected the start of an expression, but found the end of the file.` |
| A N | malformed number (`1.2.3`, `1..2`, exponent too large, see 02) => the whole number token | `Invalid number literal; Failed to recognize the value of this number literal.` |
| A S | `(expr` then not `)`, also end of the file => the token | `Unbalanced parentheses; Expected a closing parenthesis to terminate the expression.` |
| A N | after `c ? a` no `:` => the token (`::` is another token) | `Missing false expression in conditional; The conditional operator (...?...:...) requires a false expression, delimited by a colon.` |

- `a = 1 +\n 2` => `1,8-2,1: Invalid expression`. `a = ` at the end of the file => `1,5-5: Missing expression`.
- `a = [x ? 1, y ? 2]` => two "Missing false expression", `1,11-12` and `1,18-19`; the values themselves stay usable, so parsing goes on.
- `a = x ? "a"\n  : "b"` => `1,12-2,1: Missing false expression` and then `2,3-4: ABD` for the `:`.
- `a = x ? y z : 2` => `1,11-12` twice: missing false expression, then missing newline.
- `<<` not followed by a valid heredoc start is two `<` tokens: `1,5-6: Invalid expression`.

## Calls and names

| Mark | Condition => range | Text |
|---|---|---|
| A S | `a::` then no identifier => the token | `Missing function name; Function scope resolution symbol :: must be followed by a function name in this scope.` |
| A S | `a::b` then no `(` => the token | `Missing open parenthesis; Function selector must be followed by an open parenthesis to begin the function call.` |
| A S | after an argument neither `,` nor `)` nor `...` => the token | `Missing argument separator; A comma is required to separate each function argument from the next.` |
| A S | the same at the end of the file => from the function name to the `(` (with namespaces: `a::b(`) | `Unterminated function call; There is no closing parenthesis for this function call before the end of the file. This may be caused by incorrect parenthesis nesting elsewhere in this file.` |
| G S | after `...` no `)` => the `...` | `Missing closing parenthesis; An expanded function argument (with ...) must be immediately followed by closing parentheses.` |

`f(` and `f(1,` at the end of the file: "Missing expression" (when R is already set, "Unterminated function call" appears instead).

## Traversal, index, splat

| Mark | Condition => range | Text |
|---|---|---|
| A S | after `.` no name, number or `*` => the token | `Invalid attribute name; An attribute name is required after a dot.` |
| G S | the same after a splat: `x.*.)` => the token | same text |
| A N | `.N.M` (one number token `N.M`) => the number token | `Invalid legacy index syntax; When using the legacy index syntax, chaining two indexes together is not permitted. Use the proper index syntax instead, like [N][M].` Only the first dot splits: `x.1.2.3` => `like [1][2.3]` |
| A N | the same after an attribute splat: `x.*.1.2` => the `*` | `Invalid legacy index syntax; When using the legacy index syntax, chaining two indexes together is not permitted. Use the proper index syntax with a full splat expression [*] instead, like [1][2].` After `x[*]` the first form applies |
| G S | a second `.*` within an attribute splat => the second `*` | `Nested splat expression not allowed; A splat expression (*) cannot be used inside another attribute-only splat expression.` |
| G S | `x[e` then no `]` => see below | `Missing close bracket on index; The index operator must end with a closing bracket ("]").` |
| G S | `x[*` then no `]` => see below | `Missing close bracket on splat index; The star for a full splat operator must be immediately followed by a closing bracket ("]").` |

For the two bracket messages the parser first skips to the matching `]` and then reports THAT position: `a = x[1 2]` => `1,10-11`
(the `]`); without one the empty range at the end of the file: `a = x[1\nq\n` => `3,1-1`.

## Tuples and objects

| Mark | Condition => range | Text |
|---|---|---|
| G S | after an item neither `,` nor `]` => the token | `Missing item separator; Expected a comma to mark the beginning of the next item.` |
| G S | the same at the end of the file => the `[` | `Unterminated tuple constructor expression; There is no corresponding closing bracket before the end of the file. This may be caused by incorrect bracket nesting elsewhere in this file.` |
| G S | after a key a line feed or a comma => it | `Missing attribute value; Expected an attribute value, introduced by an equals sign ("=").` |
| G S | after a key an identifier => it | `Missing key/value separator; Expected an equals sign ("=") to mark the beginning of the attribute value. If you intended to given an attribute name containing periods or spaces, write the name in quotes to create a string literal.` ("to given" is literal) |
| G S | after a key anything else, also `}` => it | `Missing key/value separator; Expected an equals sign ("=") to mark the beginning of the attribute value.` |
| G S | after a value neither `,`, line feed nor `}` => it | `Missing attribute separator; Expected a newline or comma to mark the beginning of the next attribute.` |
| G S | after a key or a value the end of the file => the `{` | `Unterminated object constructor expression; There is no corresponding closing brace before the end of the file. This may be caused by incorrect brace nesting elsewhere in this file.` |

`[1,` , `{b =`, `{b = 1,` and `{b = 1\n` at the end of the file: "Missing expression".

## `for` expressions (all summary `Invalid 'for' expression`)

| Mark | Condition => range | Detail |
|---|---|---|
| G S | after `for` no identifier => the token | `For expression requires variable name after 'for'.` |
| G S | after `k,` no identifier => the token | `For expression requires value variable name after comma.` |
| G S | after the names no `in` => the token | `For expression requires the 'in' keyword after its name declarations.` |
| G S | after the collection no `:` => the token | `For expression requires a colon after the collection expression.` |
| G S | before the closing bracket another token (also end of the file) => it | `Extra characters after the end of the 'for' expression.` |
| A N | `[for ... : k => v]` => the key expression | `Key expression is not valid when building a tuple.` |
| A N | `[for ... : v...]` => the `...` | `Grouping ellipsis (...) cannot be used when building a tuple.` |
| A N | `{for ... : v}` => the value expression | `Key expression is required when building an object.` |

The last three are added after the "Extra characters" one: `{for x in y : x = z}` => `1,21-22` Extra characters, then `1,19-20` Key expression is required.
`[for in x : y]`: `in` is taken as the variable name, so the `x` is the error.

## Strings as templates

| Mark | Condition => range | Text |
|---|---|---|
| A N | `\` and an unknown character => both (2 columns) | `Invalid escape sequence; The symbol "X" is not a valid escape sequence selector.` X is one code point (`\` + `e\u0301` => `"e"`, still 2 columns) |
| A N | `\u` with fewer than 4 hex digits => from `\` to the last hex digit | `Invalid escape sequence; The \u escape sequence must be followed by four hexadecimal digits.` |
| A N | `\U` with fewer than 8 | `Invalid escape sequence; The \U escape sequence must be followed by eight hexadecimal digits.` |
| A N | surrogate or above 10FFFF => the whole escape | `Invalid escape sequence; Cannot encode character U+d83d in UTF-8.` lower case hex, at least 4 digits |
| G S | no closing quote: a raw line feed (=> that token), or the end of the file (=> empty range) | `Unterminated template string; No closing marker was found for the string.` |
| G S | `${e` then not `}`/`~}` => the token | text below |
| G S | `${e` then the closing `"` => the `${` | `Unclosed template interpolation sequence; There is no closing brace for this interpolation sequence before the end of the quoted template. This might be caused by incorrect nesting inside the given expression.` |
| G S | `${e` then the end of the file => the `${` | the same with `before the end of the file.` in place of `before the end of the quoted template.` |

`Extra characters after interpolation expression; Expected a closing brace to end the interpolation expression, but found extra characters.` + two line feeds +
`This can happen when you include interpolation syntax for another language, such as shell scripting, but forget to escape the interpolation start token. If this is an embedded sequence for another language, escape it by starting with "$${" instead of just "${".`

- `"${}"` => `1,8-9: Invalid expression` (the `}`).
- Unterminated heredoc => `L,1-1` at the end of the file, or `3,2-2` when the file ends in the marker without a line feed.
- `\u12\n`: only the hex digits belong to the range (`\u12` => 4 columns). Several escapes give several diagnostics.

### Block labels

| Mark | Condition => range | Text |
|---|---|---|
| A S | `${` or `%{` => those 2 characters | `Invalid string literal; Template sequences are not allowed in this string. To include a literal "$", double it (as "$$") to escape it.` (for `%{`: `"%"` and `"%%"`). Each one in the label; the text up to its `}` is skipped; the label is kept and the block goes on |
| A S | a raw line feed => it | `Invalid string literal; This item is not valid in a string literal.` |
| A N | end of the file => empty range | `Unterminated string literal; Unable to find the closing quote mark before the end of the file.` |
| A N | escapes | as above |

## Directives

| Mark | Condition => range | Text |
|---|---|---|
| G S | `%{` then no identifier => the token | `Invalid template directive; A template directive keyword ("if", "for", etc) is expected at the beginning of a %{ sequence.` |
| G S | unknown keyword => it | `Invalid template control keyword; "X" is not a valid template control keyword.` + ` Did you mean "Y"?` when Y is the first of `if`, `for`, `else`, `endif`, `endfor` with edit distance below 3 |
| G S | after if/else/endif/for/endfor complete, no `}`/`~}` => the token | `Extra characters in W marker; Expected a closing brace to end the sequence, but found extra characters.` W = `if`, `else`, `endif`, `for`, `endfor` |
| G S | `for` without a name | `Invalid 'for' directive; For directive requires variable name after 'for'.` |
| G S | after the comma no name | `Invalid 'for' directive; For directive requires value variable name after comma.` |
| G S | no `in` | `Invalid 'for' directive; For directive requires 'in' keyword after names.` |

Keyword distance counts inserted, deleted, replaced characters, case sensitive: `IF` => `if`, `xy` => `if`, `els` => `else`, `end` => `endif`, `elif` => `if`, `endfo` => `endif`,
`enfor` => `for`, `while`, `xyz`, `set`, `elsefoo` => no suggestion.

After the parts of ONE template are read, its structure is checked; these messages (all A N) follow the ones of its parts. `F:R0` is the range of
the opening marker from `%{` to `}`; ranges are whole markers:

| Condition | Text |
|---|---|
| else/endif/endfor with nothing open | `Unexpected W directive; The control directives within this template are unbalanced.` |
| `else` inside `for` | `Unexpected else directive; An else clause is not expected for a for directive.` |
| second `else` | `Unexpected else directive; Already in the else clause for the if started at F:R0.` |
| `endfor` inside `if` | `Unexpected endfor directive; Expecting an endif directive for the if started at F:R0.` |
| `endif` inside `for` | `Unexpected endif directive; Expecting an endfor directive corresponding to the for directive at F:R0.` |
| template ends inside one => the closing quote, or the heredoc end marker name, or the end of the file | `Unexpected end of template; The if directive at F:R0 is missing its corresponding endif directive.` (`for`/`endfor` likewise) |

- After such an error the open construct is closed and reading goes on: `%{ if x }a%{ endfor }b%{ endif }` => endfor error, then "Unexpected endif directive ... unbalanced".
- A conditional without its second result counts as its condition alone: `{for x in y : x ? z}` => the message about the missing key has the range of `x`.
- With flag R on, a marker with extra characters, an array without an end or `a.*.` without a name give no message, and reading goes on after them.
- Several open ones at the end: innermost first. A directive that failed by keyword or `for` names opens nothing, so its end marker is reported as unbalanced;
  one that failed in its expression or by extra characters still opens.

## Deep nesting and size

The original runs out of stack between 1,000 and 2,000 levels (long chains of `? :` later): the promise rejects with `Maximum call stack size exceeded` or never settles.
Do not copy this. 1,500 levels of any kind must work, and for more a clear error. The functions of 07 run out of stack between 500 and 1,250 levels. A 10 MB string and 50,000 attributes work.
