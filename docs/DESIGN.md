# Design

hewstone turns HCL2, the language of Terraform files, into the JSON that @cdktf/hcl2json gives for it, and single expressions into its syntax trees. Nothing is evaluated.

| Note | What it covers |
|---|---|
| [01-interface.md](design/01-interface.md) | what the functions promise, and why |
| [02-architecture.md](design/02-architecture.md) | the layers, and why valid and invalid texts have a reader each |
| [03-speed.md](design/03-speed.md) | where the time goes, and why this is WebAssembly and not JavaScript |
| [04-proof.md](design/04-proof.md) | how equal results are checked |
| [05-bench.md](design/05-bench.md) | how the benchmarks are measured |

Rules the code keeps:

- **No I/O in the core.** Text goes in, and JSON text or an error comes out: `no_std` with `alloc`. Only
  `js/src/index.ts` opens files, and the module imports nothing from its host.
- **No panic, and limits for everything that a short text could make large**: nesting, digits, messages, trees.
- **No `unsafe` in the library.** The compiler forbids it there.
- exception (unsafe): six functions of `hewstone-wasm` are exported with `#[no_mangle]`. The compiler counts that
  attribute as unsafe code, because two functions of one name would clash. There is no `unsafe` block, and CI checks both.
- **No dependencies**, neither on npm nor on crates.io.
