# 03 Templates: quoted strings and heredocs

Uses V and S of 02. A template is a list of parts: text pieces, interpolations `${...}` and directives `%{...}`.

## Value of a template

1. Quoted string with exactly one part which is an interpolation `"${E}"`: V(E). White space, comments and `~` around E are dropped.
   - `"${x}"`, `"${ x }"`, `"${  x  /*c*/ }"`, `"${\n x\n}"`, `"${~ x ~}"` => `"${x}"`
   - `"${1}"` => 1; `"${true}"` => true; `"${null}"` => null; `"${-1}"` => -1; `"${[1]}"` => `[1]`; `"${{a=1}}"` => `{"a":1}`
   - `"${"s"}"` => `"s"`; `"${"${x}"}"` => `"${x}"`; `"${""}"` => `""`; `"${(x)}"` => `"${(x)}"`; `"${1+1}"` => `"${1+1}"`
   - `"${a ? b : c}"` => `"${a ? b : c}"` (V, so it keeps the conditional)
2. Every other template: a string, S of all parts joined.
   - `"a${ x }b"` => `a${x}b`; `"a${  x + 1  /*c*/ }b"` => `a${x + 1}b`; `"${x}${y}"` => `${x}${y}`
   - `"x${1}"` => `x1`; `"x${true}"` => `xtrue`; `"x${null}"` => `xnull`; `"x${"s${z}"}y"` => `xs${z}y`; `"${1}${2}"` => `"12"`
   - `"x${a ? b : c}"` => `x%{if a}${b}%{else}${c}%{endif}` (S)
   - `"x${[1]}"` => `x${[1]}`; `"x${f("a")}y"` => `x${f("a")}y`; `"x${-1}"` => `x${-1}`
   - `" ${~1~} "` => the string `"1"`: trimmed text pieces still count as parts.
3. A heredoc always has a text piece after an interpolation (at least the line feed), so it is always a string:
   `<<E\n${1}\nE` => `"1\n"`; `<<E\n${[1] ~}\nE` => `"${[1]}"`. A heredoc inside `"${<<E ... }"` is its text.

Nested interpolation ends at its matching `}`: braces and quotes inside are respected: `"${ "}" }"` => `}`. Line feeds and `#` comments are
allowed inside `${ }`: `"x${ # c\n y }"` => `x${y}`.

## Text pieces

- Escapes in quoted strings: `\n`, `\r`, `\t`, `\"`, `\\`, `\uXXXX`, `\UXXXXXXXX`. Everything else is an error (04). Surrogates
  (also as a pair) and values above 10FFFF are errors.
- A heredoc has no escapes: `\n` in it stays a backslash and `n`.
- `$${` and `%%{` mean a literal `${` and `%{`. The result KEEPS the doubled form: `"$${x}"` => `$${x}`, `"%%{x}"` => `%%{x}`,
  so the JSON string is a valid template again. Exact rule: take the final text of the piece (escapes applied) and replace every
  `${` by `$${` and every `%{` by `%%{`. Hence `"\u0024{x}"` and `"$\u007bx}"` => `$${x}`.
- Other `$` and `%` are plain: `"$"`, `"$$"`, `"$$$"`, `"$x"`, `"%"`, `"%%"`, `"100%"`, `"$${"` stay as they are.
- `"$$${x}"`: the scanner takes `$` then `$${`: text `$$${x}`, no interpolation. `"$$$${x}"` => `$$$${x}`.
- Raw tabs, U+0000, U+2028, `<`, `>`, `&` are kept. A raw line feed in a quoted string is an error.
- Each text piece is NFC-normalised after escapes: `"e\u0301"` => `\u00e9`, `"\u212b"` => `\u00c5`, `"\u0344"` => `\u0308\u0301`.
  Pieces are normalised separately, never across parts: `"e${x}\u0301"` and `"${"e"}\u0301"` keep the combining mark apart.
  Copied source text is not normalised: `f("e\u0301")` stays. Variable names in `%{for}` stay as written.

## Directives

Output form is fixed; the white space of the source inside the marker and all `~` disappear; the expression is its source text:

- `%{ if  x  }a%{ endif }` => `%{if x}a%{endif}`
- `%{ if x }a%{ else }b%{ endif }` => `%{if x}a%{else}b%{endif}`
- `%{else}` is left out when the else content converts to the empty string: `%{ if x }a%{ else }%{ endif }` => `%{if x}a%{endif}`;
  the if content may be empty: `%{if x}%{else}b%{endif}`.
- `%{ for v in c }...%{ endfor }` => `%{for v in c}...%{endfor}`; `%{ for  k ,v  in  f( x )  }` => `%{for k, v in f( x )}` (comma and one space).
- Conditions and collections are copied: `%{ if a ? b : c }` => `%{if a ? b : c}`, `%{ if  (x) /*c*/ }` => `%{if (x)}`, `%{ if "${x}" }` => `%{if "${x}"}`.
- Content is S of its parts: `%{ if x }${1}%{ endif }` => `%{if x}1%{endif}`. Nesting works to any depth.
- A template which is only one directive is still a string, also as an object key.

## `~` trimming

`${~`, `%{~` trim white space at the end of the text piece before; `~}` at the start of the text piece after. All Unicode white space
counts (U+00A0, U+3000; not U+200B), also white space from escapes: `"a \u0020 ${~ x ~} \u0020 \u00a0 b"` => `a${x}b`.

A piece is what matters:
- In a quoted string, all text between two `${`/`%{` sequences is ONE piece: `"a \n ${~x~} \n b"` => `a${x}b`.
- In a heredoc, every line is its own piece, ending with its line feed. So at most the rest of the current line including
  its line feed is removed, never the indentation of the next line and never a previous line feed:
  - `<<E\na ${x ~}\n\n\n b\nE` => `"a ${x}\n\n b\n"`
  - `<<E\na\n\n\n ${~ x }b\nE` => `"a\n\n\n${x}b\n"`
  - `<<E\n%{ if x ~}\n  a\n%{ else ~}\n  b\n%{ endif ~}\nc\nE` => `"%{if x}  a\n%{else}  b\n%{endif}c\n"`
  - CRLF is removed as a whole: `a ${x ~}\r\n b\r\n` => `a ${x} b\r\n`
- A text that is trimmed to nothing stays an empty piece (matters for dedenting and for rule 2).

## Heredoc form

- `<<NAME` or `<<-NAME`, no white space and no quotes between, NAME an identifier (`E-F_1`, `\u00e9` are fine), then directly a line feed or CRLF.
  `<< E`, `<<E ` (trailing space), `<<"E"`, `<<1` are errors.
- The content starts on the next line. It ends at the first line which, without leading and trailing white space, equals
  NAME. So `  E`, `E ` and `\tE\t` also end it, with `<<` too. `E # c`, `E, 1`, `E x`, `E2` do not.
  Only a line that starts outside `${...}` is looked at: `<<E\n${f(\nE\n)}\nE` has the content `${f(\nE\n)}\n`.
- The end marker line must itself end with a line feed: `<<E\nx\nE` at the end of the file is "Unterminated template string" (04).
- The line feed after the marker is a normal line end: it ends the attribute. In a tuple or call the next item or `,` goes on the next line:
  `[<<E\nx\nE\n, 1]` => `["x\n",1]`.
- White space around the end marker, also after it and also of kinds outside ASCII, belongs to it (`<<E\nE \n`); in copies and ranges too.
- The line feed before the end marker belongs to the content: `<<E\nx\nE` => `"x\n"`; `<<E\nE` => `""`; `<<E\n\nE` => `"\n"`.
- CRLF in the content is kept: `<<E\r\nx\r\nE\r\n` => `"x\r\n"`. A lone CR is an error.
- Quotes and backslashes are plain text.

## `<<-` dedenting

Works on the flat list of parts (pieces per line, interpolations, markers) AFTER `~` trimming:

1. A part is a "line start" when it is the first part or the part before it is a text piece that ends with a line feed.
2. Indentation: for each line start that is text, the number of leading white space characters (a tab, U+00A0, U+3000 count 1 each). What is taken off are that many grapheme clusters, so a joiner after them goes too.
   A piece of only white space that ends with a line feed is skipped. A piece of only white space without one (before `${`) counts its full length.
   An interpolation or directive as line start counts 0.
3. The minimum of all is removed from every counted piece. Skipped pieces stay unchanged.

The indentation of the end marker has no influence.

- `<<-E\n    x\n  y\n\n   z\n  E` => `"  x\ny\n\n z\n"`
- `<<-E\n    x\n  \n   z\n  E` => `" x\n  \nz\n"` (the white space line is skipped and kept)
- `<<-E\n\tx\n  y\n  E` => `"x\n y\n"` (minimum 1)
- `<<-E\n  a\n    ${x}\n  E` => `"a\n  ${x}\n"`
- `<<-E\n    a\n${x}\n    b\n  E` => `"    a\n${x}\n    b\n"` (0)
- `<<-E\n  a\n %{ if x }b%{ endif }\n  E` => `" a\n%{if x}b%{endif}\n"`
- After `~}` the trimmed line feed is an empty piece, so the next line is not a line start: it is neither counted nor dedented:
  `<<-E\n  %{ if x ~}\n    a\n  %{ endif ~}\n  b\n  E` => `"%{if x}    a\n%{endif}  b\n"`
- `${~` at the start of a line empties its indentation piece, which then counts 0, so nothing is dedented:
  `<<-E\n    a\n    ${~ y}\n    b\n  E` => `"    a\n${y}\n    b\n"`
- Inside copied text a heredoc is not touched: `f(<<-E\n  x\n  E\n)` keeps its source.

In a heredoc `$` and `%` take the next byte with them if a line feed or carriage return follows that: `$\r` and then a line end is text, while `$$\r\r\n` and any other lone
carriage return are invalid characters.
