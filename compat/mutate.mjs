// Changes valid and invalid texts at random places and compares what both packages say about them.
// usage: node compat/mutate.mjs [count] [seed]
import { readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { nameDifference } from "./differences.mjs";

const require = createRequire(import.meta.url);
const original = require("@cdktf/hcl2json");
const ours = require("../dist/index.js");
const count = Number(process.argv[2] ?? 20000);
let state = Number(process.argv[3] ?? 1);

// The same numbers for the same seed (mulberry32).
const random = (limit) => {
  state = (state + 0x6d2b79f5) | 0;
  let value = Math.imul(state ^ (state >>> 15), 1 | state);
  value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value;
  return ((value ^ (value >>> 14)) >>> 0) % limit;
};
const pick = (list) => list[random(list.length)];

const cases = new URL("./cases/", import.meta.url);
const texts = readdirSync(cases)
  .filter((file) => file.endsWith(".json") && file !== "convert-files.json")
  .flatMap((file) => JSON.parse(readFileSync(new URL(file, cases), "utf8")))
  .map((entry) => entry.input)
  .filter((text) => text.length < 2000 && !/e\d{6}/i.test(text));
const PIECES = [
  ..."()[]{}\"\"\n\n\n  ,,..:=?*-!+/%<>&|^~;'`#$@\\0123456789eabxé",
  ..."${ %{ ~} } } ::  ... => == && || <= << <<E\n <<-E\n E\n \nE\n // /* */ 1.5 1.2.3 1e3 .5 if else endif for endfor in true null".split(" "),
  ..."%{if x} %{else} %{endif} %{for a in b} %{endfor} ${x} ${~ \\n \\u00e9 \\x $${ %%{ [*] .* .0 [0] f( b { \r\n \r e\u0301 \u200d 🇩🇪 “".split(" "),
  " ? ", " : ", " = ", "a = 1\n", "b \"c\" {\n", "}\n", "x y\n", "a = )\n", " if ", " in ",
];
const TOKEN = /[\p{L}_][\p{L}\p{N}_-]*|\d+|\s+|[^]/gu;

function change(text) {
  const tokens = text.match(TOKEN) ?? [];
  for (let changes = 1 + random(3); changes > 0; changes--) {
    const at = random(tokens.length + 1);
    const kind = random(5);
    if (kind === 0) tokens.splice(at, 1);
    else if (kind === 1) tokens.splice(at, 0, pick(PIECES));
    else if (kind === 2) tokens.splice(at, 1, pick(PIECES));
    else if (kind === 3) tokens.splice(at, 0, ...tokens.slice(random(tokens.length + 1)).slice(0, 1 + random(6)));
    else tokens.splice(at, random(6));
  }
  return tokens.join("");
}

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
