// Writes compat/cases/functions.json: what @cdktf/hcl2json answers for the texts of compat/expressions.txt, one
// text per line as a JSON string. Usage: node compat/record.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";

const original = createRequire(import.meta.url)("@cdktf/hcl2json");
const here = (name) => new URL(name, import.meta.url);

const answer = async (call) => {
  try {
    return { output: await call() };
  } catch (error) {
    return { error: error.message };
  }
};
const lines = [];
for (const line of readFileSync(here("expressions.txt"), "utf8").trim().split("\n")) {
  const input = JSON.parse(line);
  lines.push(JSON.stringify({
    input,
    tree: await answer(() => original.getExpressionAst("t", input)),
    references: await answer(() => original.getReferencesInExpression("t", input)),
    wrapped: await answer(() => original.wrapTerraformExpression(input)),
  }));
}
writeFileSync(here("cases/functions.json"), `[\n${lines.join(",\n")}\n]\n`);
console.log(`${lines.length} texts`);
process.exit();
