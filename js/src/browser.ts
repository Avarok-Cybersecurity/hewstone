// The entry for browsers, workers and bundlers: everything but `convertFiles`.
import { expressions } from "./expressions";
import { starter } from "./module";

const decoder = new TextDecoder();
const ask = starter({
  start: async (bytes) => (await WebAssembly.instantiate(bytes)).instance,
  fromBase64: (text) => Uint8Array.from(atob(text), (character) => character.charCodeAt(0)),
  decode: (bytes) => decoder.decode(bytes),
});

const { getReferencesInExpression, getExpressionAst } = expressions(ask);
export {
  /** The references in an expression. What does not begin with a quote is read as the inside of a quoted text. */
  getReferencesInExpression,
  /** The tree of a single expression, without the `${ }` around it. Nothing is evaluated. */
  getExpressionAst,
};
export { wrapTerraformExpression } from "./wrap";
export type { Reference } from "./expressions";
export * as TFExpressionSyntaxTree from "./syntax-tree";

/** Converts HCL to JSON. `filename` only appears in error messages. */
export async function parse(filename: string, contents: string): Promise<Record<string, any>> {
  return JSON.parse(await ask("convert", filename, contents)) as Record<string, any>;
}
