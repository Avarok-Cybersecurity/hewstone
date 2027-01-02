# hewstone

The library inside the npm package [`@avarok/hewstone`](../../README.md): HCL, the language of Terraform files, to JSON
text, and single expressions to syntax trees and references. It is not on crates.io. `no_std` with `alloc`, no `unsafe`, no dependencies, Rust 1.82 or newer.

```rust
let mut json = Vec::new();
hewstone::write_json("a = \"${b}\"\nc \"d\" {}\n", &mut json)?;
assert_eq!(json, br#"{"a":"${b}","c":{"d":[{}]}}"#);

let error = hewstone::write_json("a = ", &mut json).unwrap_err();
assert!(error.message("main.tf").starts_with("parse config: [main.tf:1,5-5: Missing expression"));

let mut references = Vec::new();
hewstone::write_references("max(var.a, 2)", &mut references)?;
assert_eq!(references, br#"[{"value":"var.a","startPosition":4,"endPosition":9}]"#);
# Ok::<(), hewstone::Error>(())
```
