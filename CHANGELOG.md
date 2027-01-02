# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2027-01-01

The first release.

### Added

- The npm package `@avarok/hewstone`: `parse` and `convertFiles` with the results and error messages
  of @cdktf/hcl2json 0.21.0. No dependencies.
- `getReferencesInExpression`, `getExpressionAst` and `wrapTerraformExpression`, with the types and type
  guards of `TFExpressionSyntaxTree`.
- In browsers and workers: everything but `convertFiles`.
- 5,000 levels of nesting, in every engine. Beyond that there is an error with the place.

[Unreleased]: https://github.com/Avarok-Cybersecurity/hewstone/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Avarok-Cybersecurity/hewstone/releases/tag/v0.1.0
