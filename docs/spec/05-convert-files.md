# 05 convertFiles(dir)

`convertFiles(dir: string): Promise<Record<string, any>>`. One object for all Terraform files of ONE folder.

## Which files

- Direct children of `dir` only. Sub-folders, `.terraform`, `node_modules` are not entered. A folder named `x.tf` is ignored.
- Names ending in `.tf` or `.tf.json`, case sensitive, hidden files included: `.tf`, `.a.tf`, `a b.tf`, `.tf.json` count;
  `A.TF`, `x.tf.JSON`, `a.tf.bak`, `a.tf~`, `x.tofu`, `y.hcl`, `v.tfvars`, `z.json`, `x.tfjson` do not.
- Symbolic links to files are followed. A broken link rejects (ENOENT on `open`).
- Order: that of Node's `fs.readdir`, on the test system byte order of the names: `1.tf`, `10.tf`, `2.tf`, `B.tf`, `Z.tf`, `_.tf`, `a-b.tf`, `a.b.tf`, `a.tf`, `\u00e9.tf`.
  Sort by bytes to be stable. `override.tf` files get no special treatment.
- No matching file: resolves to `{}` and writes one line to stderr: `No '.tf' or '.tf.json' files found in ` + dir as given.

## `.tf` files

All of them are joined, in order, into ONE text with one line feed between files, and parsed once as by
`parse("hcl2json.tf", text)`. Consequences:

- Blocks of one type in several files append in file order: `l { p = 1 }` in a.tf and `l { q = 2 }` in b.tf => `{"l":[{"p":1},{"q":2}]}`.
- The same top-level attribute in two files is an error.
- Messages use the name `hcl2json.tf` and the line in the joined text: with a.tf = `a = 1\n` and b.tf = `b = )\n` the error is at `hcl2json.tf:3,5-6`
  (line 2 is the empty line from joining).
- A file may end without a line feed, also right after a heredoc end marker or in a comment. A block may even begin in one file and end in the next.
- The BOM is skipped only at the very start of the joined text; in a later file it is an "Invalid character" error.

## `.tf.json` files

- Each is read as UTF-8 and given to `JSON.parse` in order. Failures reject with the engine's SyntaxError (empty file: `Unexpected end of JSON input`). A BOM fails.
  A JSON syntax error wins over an error in a `.tf` file.
- No HCL rules, no `${}` handling, no key sorting apart from the merge below.

## Merging

Start with the object of the `.tf` text (or `{}`), then merge each JSON object into it in order, later wins. merge(target, source), for each key of source:

| Source value | Target value | Result |
|---|---|---|
| array | array | concatenation, no de-duplication: `[1]` + `[1]` => `[1,1]`; `[]` adds nothing |
| object | object | merged recursively, keys of the target stay in place, new keys are appended |
| object | array | properties are set on the array: `[1]` + `{"0":9,"a":1}` => array `[9]` with an extra property `a`. So `.tf` blocks (`[{x:1}]`) and a JSON object `{x:2}` give `[ {x:1}, x: 2 ]` |
| object | missing, number, string, boolean | the source object (from a copy) |
| object | `null` | the original rejects with `TypeError: Cannot set properties of null (setting 'a')` |
| anything else (number, string, boolean, `null`, array over a non-array) | any | the source value; `null` overwrites |

- `{a = 1, k = {p = 1}}` + `{"b":2,"a":3,"k":{"q":2}}` => `{"a":3,"k":{"p":1,"q":2},"b":2}`.
- Root of a JSON file: an array is merged by its indices (`[1,2]` => `{"0":1,"1":2}`). `null` rejects with `TypeError: Cannot convert undefined or null to object`.
  A string, number or boolean rejects with `Error: Invalid usage. Both source (V) and target (T) must be objects`, V and T as JSON text: `Both source ("s") and target ({}) must be objects`.
- `__proto__` in a JSON file: the original writes into `Object.prototype` (a security fault). Do NOT copy it: ignore the key or define it as an own property.
- Key order: HCL part as in 01, then new JSON keys in their own order (integer-like keys first as always in JavaScript).

## Errors of the folder itself

- Missing folder: rejects with Node's error, `ENOENT: no such file or directory, scandir 'DIR'`, with `errno`, `code`, `syscall`, `path`. Empty string: the same with `''`.
- A file in place of a folder: `ENOTDIR: not a directory, scandir 'PATH'`.
- Not a string: rejects with Node's TypeError, code `ERR_INVALID_ARG_TYPE`: `The "path" argument must be of type string or an instance of Buffer or URL. Received undefined`.
- Relative paths are resolved against the current working directory; a trailing slash is fine; glob characters in the path have no meaning.
- HCL errors: as in 04 with the name `hcl2json.tf`, rejected as plain `Error`.

Cases: `cases/convert-files.json`, an array of `{name, files: {path: content}, output | error}`; `<root>` stands for the parent of the test folder.
`Infinity` and extra properties on arrays are not visible in the JSON of the cases.
