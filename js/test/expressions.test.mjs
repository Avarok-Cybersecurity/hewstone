// The functions for single expressions: what @cdktf/hcl2json 0.21.0 answered for the texts in compat/functions, and
// what those records do not show.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { getExpressionAst, getReferencesInExpression, TFExpressionSyntaxTree, wrapTerraformExpression } from "@avarok/hewstone";

const cases = JSON.parse(await readFile(new URL("../../compat/functions/cases.json", import.meta.url), "utf8"));
/** An answer as text, which also shows the order of the keys. */
const answer = async (call) => {
  try {
    return JSON.stringify({ output: await call() });
  } catch (error) {
    return JSON.stringify({ error: error.message });
  }
};

for (const [name, call] of Object.entries({
  tree: (input) => getExpressionAst("t", input),
  references: (input) => getReferencesInExpression("t", input),
  wrapped: (input) => wrapTerraformExpression(input),
})) {
  test(`recorded: ${name}`, async () => {
    assert.ok(cases.length > 300);
    for (const entry of cases) {
      assert.equal(await answer(() => call(entry.input)), JSON.stringify(entry[name]), JSON.stringify(entry.input));
    }
  });
}

test("the type guards tell the nodes apart", async () => {
  const guards = Object.entries(TFExpressionSyntaxTree).filter(([name]) => name.endsWith("Expression"));
  const texts = {
    For: "[for a in b : a]",
    TemplateWrap: '"${a}"',
    Template: '"a"',
    FunctionCall: "f()",
    ScopeTraversal: "a.b",
    RelativeTraversal: "f().a",
    LiteralValue: "1",
    Index: "a[b]",
    Splat: "a.*",
    Conditional: "a ? b : c",
    UnaryOp: "-a",
    BinaryOp: "a + b",
    Tuple: "[]",
    Object: "{}",
  };
  assert.deepEqual(guards.map(([name]) => name).sort(), Object.keys(texts).map((name) => `is${name}Expression`).sort());
  for (const [name, text] of Object.entries(texts)) {
    const tree = await getExpressionAst("t", text);
    assert.deepEqual(guards.filter(([, guard]) => guard(tree)).map(([guard]) => guard), [`is${name}Expression`]);
  }
  const { traversal } = (await getExpressionAst("t", "a[0]")).meta;
  assert.deepEqual(traversal.map(TFExpressionSyntaxTree.isNameTraversalPart), [true, false]);
  assert.deepEqual(traversal.map(TFExpressionSyntaxTree.isIndexTraversalPart), [false, true]);
});

test("getChildWithValue finds a child by its source", async () => {
  const { getChildWithValue } = TFExpressionSyntaxTree;
  const tree = await getExpressionAst("t", "f(a.b, (c), 1)");
  assert.equal(getChildWithValue(tree, "a.b"), tree.children[0]);
  // Parentheses have no text, and the children of children are not looked at.
  assert.equal(getChildWithValue(tree, "(c)"), undefined);
  assert.equal(getChildWithValue(tree, "c"), undefined);
  assert.equal(getChildWithValue({}, "a"), null);
});

test("what is no text rejects, and the next call works", async () => {
  for (const input of [undefined, null, 1, 1n, {}, []]) {
    await assert.rejects(getReferencesInExpression("t", input), TypeError);
    await assert.rejects(getExpressionAst("t", input), { name: "Error" });
  }
  assert.equal((await getExpressionAst("t", "a")).type, "scopeTraversal");
});
