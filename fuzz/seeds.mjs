// Writes the texts of the recorded cases as seeds: fuzz/corpus/json and fuzz/corpus/expression.
// Usage: node fuzz/seeds.mjs
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";

const compat = new URL("../compat/", import.meta.url);
const inputs = (file) => JSON.parse(readFileSync(new URL(file, compat), "utf8")).map(({ input }) => input);
const files = readdirSync(new URL("cases/", compat)).filter((file) => file.endsWith(".json") && file !== "convert-files.json");

for (const [target, texts] of Object.entries({
  json: files.flatMap((file) => inputs(`cases/${file}`)),
  expression: inputs("functions/cases.json"),
})) {
  const seeds = new URL(`./corpus/${target}/`, import.meta.url);
  mkdirSync(seeds, { recursive: true });
  const short = texts.filter((text) => text.length < 2000);
  short.forEach((text, index) => writeFileSync(new URL(`case-${index + 1}`, seeds), text));
  console.log(`${target}: ${short.length} seeds`);
}
