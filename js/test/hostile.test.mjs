// Input made to hurt: deep nesting, long lines, many errors, numbers with huge exponents. Everything has to
// be answered at once, and the next call has to work.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";
import { getExpressionAst, getReferencesInExpression, parse } from "@avarok/hewstone";

const LIMIT = 5_000;
/** An empty pair of brackets holds nothing, so one level more is the first that is too deep for every kind. */
const TOO_DEEP = LIMIT + 2;
const NESTING = {
  arrays: (depth) => `a = ${"[".repeat(depth)}${"]".repeat(depth)}\n`,
  parentheses: (depth) => `a = ${"(".repeat(depth)}1${")".repeat(depth)}\n`,
  objects: (depth) => `a = ${"{b=".repeat(depth)}1${"}".repeat(depth)}\n`,
  blocks: (depth) => `${"b {\n".repeat(depth)}${"}\n".repeat(depth)}`,
  strings: (depth) => `a = ${'"x${'.repeat(depth)}1${'}"'.repeat(depth)}\n`,
  calls: (depth) => `a = ${"f(".repeat(depth)}${")".repeat(depth)}\n`,
  elements: (depth) => `a = ${"b[".repeat(depth)}1${"]".repeat(depth)}\n`,
  directives: (depth) => `a = "${"%{if x}".repeat(depth)}${"%{endif}".repeat(depth)}"\n`,
};
/** What holds nothing open has no limit. */
const CHAINS = {
  conditions: (depth) => `a = ${"b ? c : ".repeat(depth)}1\n`,
  "conditions in conditions": (depth) => `a = ${"b ? ".repeat(depth)}1${" : c".repeat(depth)}\n`,
  signs: (depth) => `a = ${"-".repeat(depth)}b\n`,
  members: (depth) => `a = b${".c".repeat(depth)}\n`,
  "elements of elements": (depth) => `a = b${"[c]".repeat(depth)}\n`,
  operators: (depth) => `a = b${" + c".repeat(depth)}\n`,
};
const expression = (text) => text.slice("a = ".length, -1);
const message = (text) => parse("t", text).then(() => "", (error) => error.message);

for (const [name, nested] of Object.entries(NESTING)) {
  test(`${name} inside each other`, async () => {
    assert.equal(await message(nested(LIMIT - 1)), "");
    // The same without an end: the other way through the code.
    assert.match(await message(nested(LIMIT - 1).slice(0, -3)), /^parse config: \[/);
    for (const depth of [TOO_DEEP, 200_000]) {
      assert.match(await message(nested(depth)), /^t:\d+,\d+-\d+: Nested more than 5000 levels deep\.$/);
      assert.match(await message(`${nested(depth)} )`), /Nested more than/);
    }
    assert.deepEqual(await parse("t", "a = 1"), { a: 1 });
  });
}

for (const [name, chain] of Object.entries(CHAINS)) {
  test(`${name} one after the other`, { timeout: 10_000 }, async () => {
    const text = chain(100_000);
    assert.equal(await message(text), "");
    assert.match(await message(`${text.slice(0, -1)} )`), /^parse config: \[/);
    assert.ok(Array.isArray(await getReferencesInExpression("t", `\${${expression(text)}}`)));
    assert.equal(typeof (await getExpressionAst("t", expression(chain(1_000)))).type, "string");
  });
}

for (const [name, nested] of Object.entries(NESTING).filter(([name]) => name !== "blocks")) {
  test(`trees and references: ${name} inside each other`, async () => {
    const shown = (call) => call.then(() => "", (error) => error.message);
    const deep = /^t:0,\d+-\d+: Nested more than 5000 levels deep\.$/;
    for (const [call, added] of [[getExpressionAst, 0], [getReferencesInExpression, name === "strings" || name === "directives" ? 0 : 1]]) {
      const text = (depth) => (added ? `\${${expression(nested(depth))}}` : expression(nested(depth)));
      // The texts of 5,000 directives inside each other would fill more than a tree may have.
      assert.equal(await shown(call("t", text(name === "directives" ? 3_000 : LIMIT - 1))), "");
      assert.match(await shown(call("t", text(TOO_DEEP))), deep);
      assert.match(await shown(call("t", text(200_000))), deep);
    }
    assert.equal((await getExpressionAst("t", "a")).type, "scopeTraversal");
  });
}

test("a tree that would need too much memory is refused", async () => {
  const text = `${"[".repeat(4_000)}"${"x".repeat(100_000)}"${"]".repeat(4_000)}`;
  await assert.rejects(getExpressionAst("t", text), { message: "t: The tree of this expression would need more than 256 MB." });
  assert.equal((await getExpressionAst("t", "a")).type, "scopeTraversal");
});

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
  const ask = starter({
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
  const results = await Promise.allSettled([ask("convert", "t", "a = 1"), ask("convert", "t", "a = 2"), ask("convert", "t", ")")]);
  assert.match(results[0].reason.message, /unreachable/);
  assert.equal(results[1].value, '{"a":2}');
  assert.match(results[2].reason.message, /^parse config/);
  assert.equal(starts, 2);
});
