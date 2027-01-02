# Should you replace @cdktf/hcl2json with hewstone?

If you use CDK Terrain: no. Take [@cdktn/hcl2json](https://www.npmjs.com/package/@cdktn/hcl2json). It is the same package, kept up by
the people who continue CDK for Terraform. It has HashiCorp's own parser inside, and it gives exactly the same JSON: I compared both on
61,721 files.

If you need a syntax tree of whole files with positions, look at
[@arkwarden/hcl-parser](https://www.npmjs.com/package/@arkwarden/hcl-parser), a young parser in Rust under the Apache licence. The original
and hewstone give trees of single expressions only.

hewstone is for everyone else who turns Terraform files into JSON or looks for references in them: scanners, dependency checkers, documentation tools.

Nobody maintains the original any more. Its repository, [hashicorp/terraform-cdk](https://github.com/hashicorp/terraform-cdk), was archived on
10 December 2025. That doesn't break anything today. npm still counted about 7 million downloads in December 2026, and a package like this
can work for years. But the next security notice for one of the parts inside will find nobody who makes a release.

And there are parts inside: [4 npm packages](DEPENDENCIES.md) and 7 Go modules in a WebAssembly file of 6.5 MB. hewstone has none. Its
module is 300 KB. That is also why the first answer comes sooner and why it takes less memory; the
[benchmark tables](../README.md#benchmarks) have the numbers, next to the fork and two other parsers.

```diff
- "@cdktf/hcl2json": "0.21.0"
+ "@avarok/hewstone": "0.1.0"
```

```diff
- import { parse, convertFiles } from "@cdktf/hcl2json";
+ import { parse, convertFiles } from "@avarok/hewstone";
```

The pin is exact, so no later version reaches you before you choose it. Renovate and similar tools still offer you each new version as
a pull request.

## The case against, as strong as I can make it

**"Parsing is not my bottleneck."** It almost never is. Once the original is loaded, it needs less than 20 milliseconds for a normal file. You would
notice the difference in a command that starts, reads a few files and ends, in a function with little memory, or over thousands of files.
If you have none of these, speed is no reason.

**"It's version 0.1, and HCL has odd corners."** It has. Comparisons are my answer. Both packages convert every file of 700 public
repositories on every change, and give the same JSON for each valid one and the same message for each invalid one. 2,307 recorded cases and
random changes of them come on top. The differences that are left are [written down](COMPAT.md). Going back is the same two lines.

**"HashiCorp's parser defines the language. Yours only follows."** True. New syntax will be there first. HCL2 itself has changed little in the last years, but if being first matters to you, the fork is right.

**"I use getExpressionAst."** It is here, with the same trees, types and type guards, and so are `getReferencesInExpression` and
`wrapTerraformExpression`. They are the youngest part. I compared them with the original on 743,601 texts from public files, on every
short text over two small alphabets and on random changes, and found no difference that is not written down. If your program depends on details of the tree,
run your own tests before you change.

**"Another package from a stranger is a supply-chain risk."** A fair worry. There is one package to look at instead of five, and no
code from anybody else in it. npm shows from which commit it was built.

**"No dependencies only means that you wrote the risky parts yourself."** Yes. They are written in safe Rust without `unsafe`, run inside
WebAssembly without access to anything, are fuzzed on every change, and have limits. A text of 15 characters, `a = 1e646456992`, keeps the original
busy for more than a minute; here it takes a tenth of a millisecond.

**"One maintainer. What if you stop?"** That can happen, as it did with the original. The licence lets anyone continue, and the function
names are the original's, so the way to the fork stays two lines long.

**"Why not help with the fork instead?"** Its parser is HashiCorp's on purpose, and that is its strength. Another core would take it away. Small
fixes belong there.

## So, should you?

- You call these functions from a tool of your own: try it, and keep it if your own tests agree.
- You are on the archived package and want to change as little as possible: the fork is the smallest step.
- You use CDK Terrain: the fork.

The original's licence, the MPL-2.0, is a mild one and no reason to leave. hewstone is MIT or Apache-2.0.

Thanks to the CDK for Terraform team at HashiCorp, to everyone who contributed, and to those who keep CDK Terrain going.
