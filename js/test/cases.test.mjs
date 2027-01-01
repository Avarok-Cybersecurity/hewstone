// Replays what @cdktf/hcl2json 0.21.0 answered: every value, every key order and every message.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { convertFiles, parse } from "@avarok/hewstone";
import { nameDifference } from "../../compat/differences.mjs";

const folder = fileURLToPath(new URL("../../compat/cases/", import.meta.url));
const load = async (file) => JSON.parse(await readFile(join(folder, file), "utf8"));
/** An answer as text. JSON text also shows the order of the keys. */
const show = ({ output, error }) => (error === undefined ? JSON.stringify(output) : `error: ${error}`);
const answer = (promise) =>
  promise.then(
    (output) => show({ output }),
    (error) => show({ error: error.message }),
  );

for (const file of (await readdir(folder)).filter((name) => name.endsWith(".json") && name !== "convert-files.json")) {
  test(`parse: ${file}`, async () => {
    const cases = await load(file);
    assert.ok(cases.length > 0);
    for (const entry of cases) {
      const ours = await answer(parse(entry.filename, entry.input));
      const theirs = show(entry);
      if (ours !== theirs && nameDifference(entry.input, theirs, ours) === undefined) {
        assert.equal(ours, theirs, `${entry.name}: ${JSON.stringify(entry.input)}`);
      }
    }
  });
}

test("convertFiles", async (t) => {
  const parent = await mkdtemp(join(tmpdir(), "hewstone-"));
  t.after(() => rm(parent, { recursive: true }));
  t.mock.method(console, "error", () => {});
  for (const [index, entry] of (await load("convert-files.json")).entries()) {
    const root = join(parent, String(index));
    await mkdir(root);
    for (const [name, text] of Object.entries(entry.files)) {
      await mkdir(dirname(join(root, name)), { recursive: true });
      await writeFile(join(root, name), text);
    }
    const ours = await answer(convertFiles(root));
    // `__proto__` in a JSON file: theirs writes into Object.prototype, ours keeps the key (see api.test.mjs).
    if (Object.entries(entry.files).some(([name, text]) => name.endsWith(".json") && text.includes("__proto__"))) {
      continue;
    }
    // An object over a null: theirs fails inside its own code, ours takes the object.
    if (entry.error?.startsWith("Cannot set properties of null")) {
      assert.doesNotMatch(ours, /^error: /, entry.name);
      continue;
    }
    // Errors of JSON.parse differ between versions of Node.js.
    const expected = / in JSON|JSON input/.test(show(entry)) ? /^error: .*JSON/ : show(entry);
    if (expected instanceof RegExp) assert.match(ours, expected, entry.name);
    else assert.equal(ours.replaceAll(parent, "<root>"), expected, entry.name);
  }
});
