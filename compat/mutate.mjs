// Changes valid and invalid texts at random places and compares what both packages say about them.
// usage: node compat/mutate.mjs [count] [seed]
import { readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { nameDifference } from "./differences.mjs";
import { changer, generator, PIECES } from "./random.mjs";

const require = createRequire(import.meta.url);
const original = require("@cdktf/hcl2json");
const ours = require("../dist/index.js");
const count = Number(process.argv[2] ?? 20000);
const random = generator(Number(process.argv[3] ?? 1));
const pick = (list) => list[random(list.length)];
const change = changer(random, PIECES);

const cases = new URL("./cases/", import.meta.url);
const texts = readdirSync(cases)
  .filter((file) => file.endsWith(".json") && file !== "convert-files.json")
  .flatMap((file) => JSON.parse(readFileSync(new URL(file, cases), "utf8")))
  .map((entry) => entry.input)
  .filter((text) => text.length < 2000 && !/e\d{6}/i.test(text));

async function answer(parse, text) {
  try {
    return JSON.stringify(await parse("t.tf", text));
  } catch (error) {
    return `error: ${error.message}`;
  }
}

const totals = { inputs: 0, values: 0, errors: 0, differences: 0 };
const named = {};
for (let index = 0; index < count; index++) {
  const text = change(random(4) === 0 ? pick(texts) + pick(texts) : pick(texts));
  if (/e\d{6}/i.test(text)) continue;
  totals.inputs++;
  const [a, b] = [await answer(original.parse, text), await answer(ours.parse, text)];
  if (a === b) {
    totals[a.startsWith("error: ") ? "errors" : "values"]++;
    continue;
  }
  const name = nameDifference(text, a, b);
  if (name !== undefined) {
    named[name] = (named[name] ?? 0) + 1;
    continue;
  }
  if (totals.differences++ < 40) console.log([text, a, b].map((value) => JSON.stringify(value)).join("\n  "));
}
console.log(JSON.stringify({ ...totals, named }));
if (totals.differences > 0) process.exitCode = 1;
