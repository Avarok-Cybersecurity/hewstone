# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- The npm package `@avarok/hewstone`: `parse` and `convertFiles` with the results and error messages
  of @cdktf/hcl2json 0.21.0. No dependencies.
- `getReferencesInExpression`, `getExpressionAst` and `wrapTerraformExpression`, with the types and type
  guards of `TFExpressionSyntaxTree`.
- In browsers and workers: everything but `convertFiles`.
- 5,000 levels of nesting, in every engine. Beyond that there is an error with the place.

### Fixed

Found while the functions for expressions were compared with the original, before the first release:

- `[*]` with line ends inside the brackets was refused.
- The end marker of a heredoc followed by white space other than a space or a tab was not found.
- A line of a heredoc that ends with `$` or `%`, a carriage return and a line end was refused without a
  reason, and `0e9223372036854775807` as no number.
- When two attributes had one name and two blocks did not fit together, the message was about the blocks.
- Columns in messages after a joined emoji, a control character or U+FFFD, and after a mark that follows
  a wrong escape.
- The first token of a template in a heredoc, in messages about its missing end.
- A few places in messages after an earlier error, and after a conditional without its second result.
- In `<<-`, a zero width joiner after the indentation now goes with it.
