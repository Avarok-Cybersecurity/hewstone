// The types of the tree that `getExpressionAst` gives, and functions to tell its nodes apart.
// docs/spec/07-expression-functions.md says what each field holds.

/** `byte` and `line` count from 0. `column` counts from 0 in the first line and from 1 in the others. */
export type CodeMarker = { byte: number; line: number; column: number };
export type CodeRange = { end: CodeMarker; start: CodeMarker };

export type TerraformTraversalPartCommon = { segment: string; range: CodeRange };
export type TerraformNameTraversalPart = TerraformTraversalPartCommon & { type: "nameTraversal" };
export type TerraformIndexTraversalPart = TerraformTraversalPartCommon & { type: "indexTraversal" };
export type TerraformTraversalPart = TerraformNameTraversalPart | TerraformIndexTraversalPart;

export type ExpressionMeta = { value: string };
export type ForExpressionMeta = ExpressionMeta & {
  keyVar: string;
  valVar: string;
  collectionExpression: string;
  /** Only there with an `if`. */
  conditionalExpression: string;
  valueExpression: string;
  /** Only there for objects. */
  keyExpression: string;
  groupedValue: boolean;
  openRange: CodeRange;
  openRangeValue: string;
  closeRange: CodeRange;
  closeRangeValue: string;
};
export type FunctionCallMeta = ExpressionMeta & {
  name: string;
  /** In fact a boolean; the type is that of the original package. */
  expandedFinalArgument: string;
  nameRange: CodeRange;
  openParenRange: CodeRange;
  closeParenRange: CodeRange;
  argsRanges: CodeRange[];
};
export type ScopeTraversalExpressionMeta = ExpressionMeta & { fullAccessor: string; traversal: TerraformTraversalPart[] };
export type RelativeTraversalExpressionMeta = ScopeTraversalExpressionMeta & { sourceExpression: string };
export type LiteralValueExpressionMeta = ExpressionMeta & { type: string };
export type IndexExpressionMeta = ExpressionMeta & { keyExpression: string; collectionExpression: string };
export type SplatExpressionMeta = ExpressionMeta & {
  sourceExpression: string;
  eachExpression: string;
  anonSymbolExpression: string;
  markerRange: CodeRange;
};
export type ConditionalExpressionMeta = ExpressionMeta & {
  conditionExpression: string;
  trueExpression: string;
  falseExpression: string;
};
export type UnaryOpExpressionMeta = ExpressionMeta & {
  operator: string;
  valueExpression: string;
  symbolRange: CodeRange;
  returnType: string;
};
export type BinaryOpExpressionMeta = ExpressionMeta & {
  operator: string;
  returnType: string;
  lhsExpression: string;
  rhsExpression: string;
};
export type ObjectExpressionMeta = ExpressionMeta & { items: Record<string, string> };
export type MetaType =
  | ExpressionMeta
  | ScopeTraversalExpressionMeta
  | ForExpressionMeta
  | FunctionCallMeta
  | RelativeTraversalExpressionMeta
  | LiteralValueExpressionMeta
  | IndexExpressionMeta
  | SplatExpressionMeta
  | ConditionalExpressionMeta
  | UnaryOpExpressionMeta
  | BinaryOpExpressionMeta
  | ObjectExpressionMeta;

export type CommonExpressionAst = { children: ExpressionType[]; range: CodeRange };
export type ExpressionAst = CommonExpressionAst & { type: string; meta: MetaType };
type Expression<Type extends string, Meta> = CommonExpressionAst & { type: Type; meta: Meta };

export type ForExpression = Expression<"for", ForExpressionMeta>;
export type TemplateWrapExpression = Expression<"templateWrap", ExpressionMeta>;
export type TemplateExpression = Expression<"template", ExpressionMeta>;
export type FunctionCallExpression = Expression<"function", FunctionCallMeta>;
export type ScopeTraversalExpression = Expression<"scopeTraversal", ScopeTraversalExpressionMeta>;
export type RelativeTraversalExpression = Expression<"relativeTraversal", RelativeTraversalExpressionMeta>;
export type LiteralValueExpression = Expression<"literalValue", LiteralValueExpressionMeta>;
export type IndexExpression = Expression<"index", IndexExpressionMeta>;
export type SplatExpression = Expression<"splat", SplatExpressionMeta>;
export type ConditionalExpression = Expression<"conditional", ConditionalExpressionMeta>;
export type UnaryOpExpression = Expression<"unaryOp", UnaryOpExpressionMeta>;
export type BinaryOpExpression = Expression<"binaryOp", BinaryOpExpressionMeta>;
export type TupleExpression = Expression<"tuple", ExpressionMeta>;
export type ObjectExpression = Expression<"object", ObjectExpressionMeta>;
export type ExpressionType =
  | ForExpression
  | TemplateWrapExpression
  | TemplateExpression
  | FunctionCallExpression
  | ScopeTraversalExpression
  | RelativeTraversalExpression
  | LiteralValueExpression
  | IndexExpression
  | SplatExpression
  | ConditionalExpression
  | UnaryOpExpression
  | BinaryOpExpression
  | TupleExpression
  | ObjectExpression;

export const isForExpression = (ast: ExpressionType): ast is ForExpression => ast.type === "for";
export const isTemplateWrapExpression = (ast: ExpressionType): ast is TemplateWrapExpression => ast.type === "templateWrap";
export const isTemplateExpression = (ast: ExpressionType): ast is TemplateExpression => ast.type === "template";
export const isFunctionCallExpression = (ast: ExpressionType): ast is FunctionCallExpression => ast.type === "function";
export const isScopeTraversalExpression = (ast: ExpressionType): ast is ScopeTraversalExpression => ast.type === "scopeTraversal";
export const isRelativeTraversalExpression = (ast: ExpressionType): ast is RelativeTraversalExpression => ast.type === "relativeTraversal";
export const isLiteralValueExpression = (ast: ExpressionType): ast is LiteralValueExpression => ast.type === "literalValue";
export const isIndexExpression = (ast: ExpressionType): ast is IndexExpression => ast.type === "index";
export const isSplatExpression = (ast: ExpressionType): ast is SplatExpression => ast.type === "splat";
export const isConditionalExpression = (ast: ExpressionType): ast is ConditionalExpression => ast.type === "conditional";
export const isUnaryOpExpression = (ast: ExpressionType): ast is UnaryOpExpression => ast.type === "unaryOp";
export const isBinaryOpExpression = (ast: ExpressionType): ast is BinaryOpExpression => ast.type === "binaryOp";
export const isTupleExpression = (ast: ExpressionType): ast is TupleExpression => ast.type === "tuple";
export const isObjectExpression = (ast: ExpressionType): ast is ObjectExpression => ast.type === "object";
export const isNameTraversalPart = (part: TerraformTraversalPart): part is TerraformNameTraversalPart => part.type === "nameTraversal";
export const isIndexTraversalPart = (part: TerraformTraversalPart): part is TerraformIndexTraversalPart => part.type === "indexTraversal";

/** The first child whose source is this text. Only the children of the node itself are looked at. */
export function getChildWithValue(node: ExpressionAst, value: string): ExpressionType | null | undefined {
  if (!node.children) return null;
  return node.children.find((child) => child.meta && child.meta.value === value);
}
