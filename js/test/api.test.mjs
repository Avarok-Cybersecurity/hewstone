// What the functions do besides converting: types, promises, names in messages, folders that are not there.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";
import * as hewstone from "@avarok/hewstone";

const { parse, convertFiles } = hewstone;
const NAMES = ["TFExpressionSyntaxTree", "convertFiles", "getExpressionAst", "getReferencesInExpression", "parse", "wrapTerraformExpression"];
const NOT_HCL = "1,1-2: Argument or block definition required; An argument or block definition is required here.]";

test("the package is the same however it is loaded", async () => {
  const required = createRequire(import.meta.url)("@avarok/hewstone");
  assert.deepEqual(Object.keys(hewstone).sort(), NAMES);
  assert.deepEqual(Object.keys(required).sort(), NAMES);
  assert.equal(required.parse, parse);
  assert.equal(parse.length, 2);
  assert.equal(convertFiles.length, 1);
  assert.equal(hewstone.getExpressionAst.length, 2);
  assert.equal(hewstone.getReferencesInExpression.length, 2);
  assert.equal(hewstone.wrapTerraformExpression.length, 1);
});

test("the browser entry gives the same answers", async () => {
  const browser = await import(pathToFileURL(createRequire(import.meta.url).resolve("../../dist/browser.mjs")).href);
  assert.deepEqual(Object.keys(browser).sort(), NAMES.filter((name) => name !== "convertFiles"));
  const text = 'a = "é${b}"\nc "d" {\n e = [1, null]\n}\n';
  assert.deepEqual(await browser.parse("t", text), await parse("t", text));
  const expression = '"é${a.b}" == f(c[0]...)';
  assert.deepEqual(await browser.getExpressionAst("t", expression), await hewstone.getExpressionAst("t", expression));
  assert.deepEqual(await browser.getReferencesInExpression("t", "é${a.b}"), [{ value: "a.b", startPosition: 4, endPosition: 7 }]);
  await assert.rejects(browser.parse("t.tf", ")"), { message: `parse config: [t.tf:${NOT_HCL}` });
});

test("never throws at the call and shares nothing between results", async () => {
  const promises = [parse("t", "a = {b = 1}"), parse("t", "a = {b = 1}")];
  const [first, second] = await Promise.all(promises);
  assert.deepEqual(first, { a: { b: 1 } });
  assert.notEqual(first.a, second.a);
  assert.equal(Object.getPrototypeOf(first), Object.prototype);
});

test("calls may overlap, and an error leaves nothing behind", async () => {
  const texts = Array.from({ length: 200 }, (_, index) => (index % 3 === 0 ? `a = ${index} )` : `a = ${index}`));
  const results = await Promise.allSettled(texts.map((text) => parse("t", text)));
  results.forEach((result, index) => {
    assert.equal(result.status, index % 3 === 0 ? "rejected" : "fulfilled");
    if (result.status === "fulfilled") assert.deepEqual(result.value, { a: index });
  });
});

test("values that are no text", async () => {
  for (const value of [undefined, null, 12, true, {}, [], Buffer.from("a = 1"), Symbol("a")]) {
    await assert.rejects(parse("t", value), { name: "Error", message: `parse config: [t:${NOT_HCL}` });
  }
  const names = [[undefined, "<undefined>"], [null, "<null>"], [5, "<number: 5>"], [true, "<boolean: true>"], [{}, "<object>"]];
  for (const [name, shown] of [...names, ["", ""], ["a b:\n%", "a b:\n%"], ["\ud800", "\ufffd"]]) {
    await assert.rejects(parse(name, ")"), { message: `parse config: [${shown}:${NOT_HCL}` });
  }
  assert.deepEqual(await parse(undefined, "a = 1"), { a: 1 });
});

test("text outside ASCII that needs more room than it has characters", async () => {
  const text = "日本語 🇯🇵 ".repeat(50_000);
  assert.deepEqual(await parse("名", `a = "${text}"`), { a: text });
  assert.deepEqual(await parse("t", 'a = "\ud800"'), { a: "\ufffd" });
});

test("__proto__ is an ordinary key", async (t) => {
  const result = await parse("t", "__proto__ = {polluted = 1}");
  assert.deepEqual(Object.keys(result), ["__proto__"]);
  const root = await mkdtemp(join(tmpdir(), "hewstone-"));
  t.after(() => rm(root, { recursive: true }));
  await writeFile(join(root, "a.tf.json"), '{"__proto__": {"polluted": 1}, "a": {"__proto__": {"polluted": 2}}}');
  await writeFile(join(root, "b.tf.json"), '{"__proto__": {"more": 1}}');
  const merged = await convertFiles(root);
  assert.equal({}.polluted, undefined);
  assert.deepEqual(Object.getOwnPropertyDescriptor(merged, "__proto__").value, { polluted: 1, more: 1 });
});

test("folders", async (t) => {
  const root = await mkdtemp(join(tmpdir(), "hewstone-"));
  t.after(() => rm(root, { recursive: true }));
  const error = t.mock.method(console, "error", () => {});
  assert.deepEqual(await convertFiles(root), {});
  assert.deepEqual(error.mock.calls[0].arguments, [`No '.tf' or '.tf.json' files found in ${root}`]);
  await mkdir(join(root, "x.tf"));
  assert.deepEqual(await convertFiles(root), {});
  await writeFile(join(root, "elsewhere"), "a = 1");
  await symlink(join(root, "elsewhere"), join(root, "a.tf"));
  assert.deepEqual(await convertFiles(`${root}/`), { a: 1 });
  await symlink(join(root, "nowhere"), join(root, "b.tf"));
  await assert.rejects(convertFiles(root), { code: "ENOENT", syscall: "open" });
  const missing = join(root, "missing");
  await assert.rejects(convertFiles(missing), {
    code: "ENOENT",
    path: missing,
    message: `ENOENT: no such file or directory, scandir '${missing}'`,
  });
  await assert.rejects(convertFiles(join(root, "elsewhere")), { code: "ENOTDIR" });
  await assert.rejects(convertFiles(undefined), { code: "ERR_INVALID_ARG_TYPE" });
});
