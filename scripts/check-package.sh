#!/usr/bin/env bash
# Installs the packed package into an empty project, the way a user does, and uses it there: nothing else is
# installed, both ways of loading it work, and the types are found. Run `npm run build` first.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
tarball=$(cd "$root" && npm pack --silent --ignore-scripts --pack-destination "$work" | tail -1)
mkdir "$work/user"; cd "$work/user"
echo '{"name":"user","private":true}' > package.json
npm install --silent --ignore-scripts --no-audit --no-fund "$work/$tarball"
count=$(jq '[.packages | keys[] | select(. != "")] | length' node_modules/.package-lock.json)
[ "$count" -eq 1 ] || { echo "::error::${count} packages are installed instead of 1"; exit 1; }

printf 'resource "a" "b" {\n  c = var.d\n}\n' > main.tf
expected='{"resource":{"a":{"b":[{"c":"${var.d}"}]}}}'
cat > use.cjs <<'JS'
const { parse, convertFiles } = require("@avarok/hewstone");
parse("main.tf", require("node:fs").readFileSync("main.tf", "utf8")).then(async (a) => {
  const b = await convertFiles(".");
  if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error("convertFiles gives something else");
  console.log(JSON.stringify(a));
});
JS
cat > use.mjs <<'JS'
import { readFileSync } from "node:fs";
import { getExpressionAst, getReferencesInExpression, parse, TFExpressionSyntaxTree, wrapTerraformExpression } from "@avarok/hewstone";
const [found] = await getReferencesInExpression("main.tf", "${var.d}");
const tree = await getExpressionAst("main.tf", found.value);
if (!TFExpressionSyntaxTree.isScopeTraversalExpression(tree)) throw new Error("another tree");
if (wrapTerraformExpression(found.value).wrap !== '"var.d"') throw new Error("wrapped in another way");
console.log(JSON.stringify(await parse("main.tf", readFileSync("main.tf", "utf8"))));
JS
for script in use.cjs use.mjs; do
  got=$(node "$script"); [ "$got" = "$expected" ] || { echo "::error::${script} prints ${got}"; exit 1; }
done
got=$(node --conditions=browser use.mjs); [ "$got" = "$expected" ] || { echo "::error::the browser entry prints ${got}"; exit 1; }

cat > both.mts <<'TS'
import { getExpressionAst, getReferencesInExpression, parse, TFExpressionSyntaxTree, wrapTerraformExpression } from "@avarok/hewstone";
import type { Reference } from "@avarok/hewstone";
export const a: Promise<Record<string, unknown>> = parse("a.tf", "");
export const references: Promise<Reference[]> = getReferencesInExpression("a.tf", "");
export const offset: number = wrapTerraformExpression("a").wrapOffset;
export async function name(): Promise<string | undefined> {
  const tree = await getExpressionAst("a.tf", "f()");
  return tree && TFExpressionSyntaxTree.isFunctionCallExpression(tree) ? tree.meta.name : undefined;
}
TS
{ cat both.mts; printf 'import { convertFiles } from "@avarok/hewstone";\nexport const b = convertFiles(".");\n'; } > use.mts
cp use.mts use.cts
check=("$root/node_modules/.bin/tsc" --noEmit --strict --module NodeNext --moduleResolution NodeNext --target ES2022 --skipLibCheck false)
"${check[@]}" use.mts use.cts
"${check[@]}" --customConditions browser both.mts
echo "package: 1 installed, $(wc -c < "$work/$tarball" | tr -d ' ') bytes packed, loads as CommonJS, ES module and in browsers"
