// The functions for single expressions, for Node.js and browsers.
import type { Ask } from "./module";
import type { ExpressionType } from "./syntax-tree";
import { wrapTerraformExpression } from "./wrap";

/** A name with the steps after it, such as `aws_vpc.main.id`, and where it stands in bytes. */
export type Reference = {
  value: string;
  startPosition: number;
  endPosition: number;
};

export interface Expressions {
  getReferencesInExpression(filename: string, expression: string): Promise<Reference[]>;
  getExpressionAst(filename: string, expression: string): Promise<ExpressionType | null>;
}

export function expressions(ask: Ask): Expressions {
  return {
    async getReferencesInExpression(filename, expression) {
      const added = expression.startsWith('"') ? 0 : 1;
      const { wrap, wrapOffset } = wrapTerraformExpression(added ? `"${expression}"` : expression);
      const found = JSON.parse(await ask("references", filename, wrap)) as Reference[];
      const before = wrapOffset + added;
      return found.map(({ value, startPosition, endPosition }) => ({
        value,
        startPosition: startPosition - before,
        endPosition: endPosition - before,
      }));
    },
    async getExpressionAst(filename, expression) {
      return JSON.parse(await ask("expression_tree", filename, expression)) as ExpressionType;
    },
  };
}
