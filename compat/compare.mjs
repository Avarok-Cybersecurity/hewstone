// Gives every file of a corpus to @cdktf/hcl2json and to hewstone and compares the JSON texts, so also the
// order of the keys, and the messages of the errors. A difference that compat/differences.mjs does not name
// fails the run. Usage: node compat/compare.mjs <corpus>
import { readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { join, relative } from "node:path";
import { nameDifference } from "./differences.mjs";

const require = createRequire(import.meta.url);
const theirs = require("@cdktf/hcl2json");
const ours = require("../dist/index.js");
const corpus = process.argv[2];
if (!corpus) throw new Error("usage: node compat/compare.mjs <corpus>");

const run = async (api, name, text) => {
  try {
    return { json: JSON.stringify(await api.parse(name, text)) };
  } catch (error) {
    return { error: error.message };
  }
};

const files = readdirSync(corpus, { recursive: true, withFileTypes: true })
  .filter((entry) => entry.isFile() && !entry.name.endsWith(".json"))
  .map((entry) => join(entry.parentPath ?? entry.path, entry.name))
  .sort();
const counts = { files: 0, "same JSON": 0, "same error": 0 };
const seen = new Set();
let unnamed = 0;
for (const file of files) {
  const text = readFileSync(file, "utf8");
  if (seen.has(text)) continue;
  seen.add(text);
  counts.files += 1;
  const a = await run(theirs, "main.tf", text);
  const b = await run(ours, "main.tf", text);
  if (a.json !== undefined && a.json === b.json) counts["same JSON"] += 1;
  else if (a.error !== undefined && a.error === b.error) counts["same error"] += 1;
  else {
    const name = nameDifference(text, show(a), show(b));
    const key = name ?? "NOT NAMED";
    counts[key] = (counts[key] ?? 0) + 1;
    if (name === undefined && (unnamed += 1) <= 20) {
      console.error(`${relative(corpus, file)}\n  theirs ${clip(a, b)}\n  ours   ${clip(b, a)}`);
    }
  }
}

function show(result) {
  return result.json ?? `error: ${result.error}`;
}

/** The part around the first place where two results differ. */
function clip(result, other) {
  const [x, y] = [show(result), show(other)];
  let at = 0;
  while (at < x.length && x[at] === y[at]) at += 1;
  return JSON.stringify(x.slice(Math.max(0, at - 60), at + 100));
}

console.log(JSON.stringify(counts, null, 1));
if (unnamed > 0) process.exit(1);
