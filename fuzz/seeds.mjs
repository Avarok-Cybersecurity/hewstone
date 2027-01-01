// Writes the texts of the recorded cases as seeds: fuzz/corpus/json. Usage: node fuzz/seeds.mjs
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";

const cases = new URL("../compat/cases/", import.meta.url);
const seeds = new URL("./corpus/json/", import.meta.url);
mkdirSync(seeds, { recursive: true });
let count = 0;
for (const file of readdirSync(cases)) {
  if (!file.endsWith(".json") || file === "convert-files.json") continue;
  for (const { input } of JSON.parse(readFileSync(new URL(file, cases), "utf8"))) {
    if (input.length < 2000) writeFileSync(new URL(`case-${(count += 1)}`, seeds), input);
  }
}
console.log(`${count} seeds`);
