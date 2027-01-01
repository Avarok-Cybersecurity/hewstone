// Input made to hurt: deep nesting, long lines, many errors, numbers with huge exponents. Everything has to
// be answered at once, and the next call has to work.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";
import { parse } from "@avarok/hewstone";

const LIMIT = 300;
const NESTING = {
  arrays: (depth) => `a = ${"[".repeat(depth)}${"]".repeat(depth)}\n`,
  parentheses: (depth) => `a = ${"(".repeat(depth)}1${")".repeat(depth)}\n`,
  objects: (depth) => `a = ${"{b=".repeat(depth)}1${"}".repeat(depth)}\n`,
  blocks: (depth) => `${"b {\n".repeat(depth)}${"}\n".repeat(depth)}`,
  strings: (depth) => `a = ${'"x${'.repeat(depth)}1${'}"'.repeat(depth)}\n`,
  calls: (depth) => `a = ${"f(".repeat(depth)}${")".repeat(depth)}\n`,
  elements: (depth) => `a = ${"b[".repeat(depth)}1${"]".repeat(depth)}\n`,
  conditions: (depth) => `a = ${"b ? c : ".repeat(depth)}1\n`,
  directives: (depth) => `a = "${"%{if x}".repeat(depth)}${"%{endif}".repeat(depth)}"\n`,
};
const message = (text) => parse("t", text).then(() => "", (error) => error.message);

for (const [name, nested] of Object.entries(NESTING)) {
  test(`${name} inside each other`, async () => {
    assert.equal(await message(nested(LIMIT - 20)), "");
    // The same without an end: the other way through the code.
    assert.match(await message(nested(LIMIT - 20).slice(0, -3)), /^parse config: \[/);
    for (const depth of [LIMIT + 20, 200_000]) {
      assert.match(await message(nested(depth)), /^t:\d+,\d+-\d+: Nested more than 300 levels deep\.$/);
      assert.match(await message(`${nested(depth)} )`), /Nested more than/);
    }
    assert.deepEqual(await parse("t", "a = 1"), { a: 1 });
  });
}

const fast = (name, text, expected) =>
  test(name, { timeout: 5_000 }, async () => {
    const result = await parse("t", text).then(JSON.stringify, (error) => error.message);
    assert.match(result.slice(0, 200), expected);
  });

fast("a number that is far too large to write out", 'a = "x${1e646456992}"\n', /^t:1,9-9: A number in a text or a key would need more than 4096 digits\.$/);
fast("the same as a value", "a = 1e646456992\n", /^\{"a":null\}$/);
fast("the same as a key", "a = {1e646456992 = 1}\n", /more than 4096 digits/);
fast("a very small number", 'a = "x${1e-2147483646}"\n', /more than 4096 digits/);
fast("many wrong lines", "a b\n".repeat(50_000), /^parse config: \[t:1,4-2,1: Invalid block definition/);
fast("many wrong characters on one line", `a = ${"é@".repeat(200_000)}\n`, /^parse config: \[t:1,6-7: Invalid character/);
fast("many wrong escapes in one string", `a = "${"\\q".repeat(200_000)}"\n`, /^parse config: \[t:1,6-8: Invalid escape/);
fast("many labels", `b${' "l"'.repeat(200_000)} {}\nb {}\n`, /^convert to HCL: .*invalid HCL detected for "b" block/);
fast("many blocks of one type", "b {}\n".repeat(200_000), /^\{"b":\[\{\},/);
fast("many names", Array.from({ length: 100_000 }, (_, i) => `a${i} = ${i}\n`).join(""), /^\{"a0":0,"a1":1,/);
fast("one long string", `a = "${"x".repeat(20_000_000)}"\n`, /^\{"a":"xxx/);
fast("quotes that never close", 'a = "${'.repeat(100_000), /./);
fast("operators that never end", `a = ${"- ".repeat(1_000_000)}`, /Missing expression/);
fast("heredocs that never end", "a = <<E\n".repeat(20_000), /^parse config: \[/);
fast("comments that never end", "/*".repeat(200_000), /^parse config: \[/);

// A module that stops in the middle of its work cannot be had on purpose, so here one of its functions is
// replaced by one that stops once. Everything else is real.
test("after the module has stopped, all other calls get a new one", async () => {
  const { starter } = createRequire(import.meta.url)("../../dist/module.js");
  let starts = 0;
  const convert = starter({
    start: (bytes) => {
      starts += 1;
      const { exports } = new WebAssembly.Instance(new WebAssembly.Module(bytes));
      const well = starts > 1;
      const stop = (...sizes) => {
        if (well) return exports.convert(...sizes);
        throw new WebAssembly.RuntimeError("unreachable");
      };
      return { exports: { ...exports, convert: stop } };
    },
    fromBase64: (text) => new Uint8Array(Buffer.from(text, "base64")),
    decode: (bytes) => Buffer.from(bytes).toString(),
  });
  const results = await Promise.allSettled([convert("t", "a = 1"), convert("t", "a = 2"), convert("t", ")")]);
  assert.match(results[0].reason.message, /unreachable/);
  assert.equal(results[1].value, '{"a":2}');
  assert.match(results[2].reason.message, /^parse config/);
  assert.equal(starts, 2);
});
