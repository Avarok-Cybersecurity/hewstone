// Gives expressions to the three functions for expressions of @cdktf/hcl2json and of hewstone and compares the
// answers as JSON text, so also the order of the keys, and the messages of the errors. The expressions are those
// in the files of a corpus, the recorded ones, and changed ones of both. A difference that
// compat/differences.mjs does not name fails the run.
// Usage: node compat/functions/compare.mjs <corpus> [changed texts] [seed]
import { readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { nameDifference } from "../differences.mjs";
import { changer, generator, PIECES } from "../random.mjs";

const require = createRequire(import.meta.url);
const theirs = require("@cdktf/hcl2json");
const ours = require("../../dist/index.js");
const [corpus, count = "40000", seed = "1"] = process.argv.slice(2);
if (!corpus) throw new Error("usage: node compat/functions/compare.mjs <corpus> [changed texts] [seed]");

const FUNCTIONS = {
  getExpressionAst: (api, text) => api.getExpressionAst("t.tf", text),
  getReferencesInExpression: (api, text) => api.getReferencesInExpression("t.tf", text),
  wrapTerraformExpression: async (api, text) => api.wrapTerraformExpression(text),
};
const answer = (call) => call.then(JSON.stringify, (error) => `error: ${error.message}`);

/** Every text in a value, and the expression alone if it is one interpolation. */
function collect(value, texts) {
  if (typeof value === "string") {
    texts.add(value);
    if (/^\$\{[^]*\}$/.test(value)) texts.add(value.slice(2, -1));
  } else if (value && typeof value === "object") {
    Object.values(value).forEach((inner) => collect(inner, texts));
  }
}

/** What stands after an equals sign, if that is all of it. */
const ON_ONE_LINE = /^[ \t]*[\w-]+[ \t]*=[ \t]*(\S.*)$/gm;
const real = new Set();
const files = readdirSync(corpus, { recursive: true, withFileTypes: true })
  .filter((entry) => entry.isFile() && !entry.name.endsWith(".json"))
  .map((entry) => join(entry.parentPath ?? entry.path, entry.name))
  .sort();
for (const file of files) {
  const source = readFileSync(file, "utf8");
  for (const [, text] of source.matchAll(ON_ONE_LINE)) real.add(text);
  // A file that is not valid only has its lines.
  const json = await ours.parse("t.tf", source).catch(() => undefined);
  collect(json, real);
}

const totals = {};
const named = {};
let unnamed = 0;
async function compare(kind, text) {
  for (const [name, call] of Object.entries(FUNCTIONS)) {
    const [a, b] = [await answer(call(theirs, text)), await answer(call(ours, text))];
    const total = (totals[`${kind}: ${name}`] ??= { texts: 0, "same result": 0, "same error": 0 });
    total.texts += 1;
    if (a === b) {
      total[a.startsWith("error: ") ? "same error" : "same result"] += 1;
      continue;
    }
    const difference = nameDifference(text, a, b);
    if (difference !== undefined) named[difference] = (named[difference] ?? 0) + 1;
    else if ((unnamed += 1) <= 20) {
      let at = 0;
      while (a[at] === b[at]) at += 1;
      const clip = (value) => JSON.stringify(value.slice(Math.max(0, at - 80), at + 80));
      console.error(`${name} ${JSON.stringify(text.slice(0, 300))}\n  theirs ${clip(a)}\n  ours   ${clip(b)}`);
    }
  }
}

const recorded = readFileSync(new URL("texts.txt", import.meta.url), "utf8").trim().split("\n").map((line) => JSON.parse(line));
for (const text of real) await compare("real", text);
for (const text of recorded) await compare("recorded", text);

const random = generator(Number(seed));
const change = changer(random, PIECES);
const sources = [recorded, [...real].filter((text) => text.length < 400)];
const pick = () => {
  const list = sources[random(2)];
  return list[random(list.length)];
};
for (let index = 0; index < Number(count); index += 1) {
  const text = change(random(4) === 0 ? pick() + pick() : pick());
  await compare("changed", text);
}
console.log(JSON.stringify({ files: files.length, ...totals, named, unnamed }, null, 1));
process.exit(unnamed > 0 ? 1 : 0);
