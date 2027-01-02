// Puts an expression into the form in which it can stand as the value of an argument.

/** What is a value as it stands: numbers, `true`, `false`, arrays, objects. */
function isValue(input: string): boolean {
  return !Number.isNaN(Number(input)) || input === "true" || input === "false" || input.startsWith("[") || input.startsWith("{");
}

/**
 * Puts a backslash before the quotes inside a quoted text. What is inside an interpolation would need a parser, so a
 * text with one stays as it is, and so does one without a quote at its end or with line ends in it.
 */
function escapeQuotes(input: string): string {
  if (/[^$]\$\{/.test(input)) return input;
  const quoted = /^(\s*")(.*)("\s*)$/.exec(input);
  return quoted ? `${quoted[1]}${(quoted[2] as string).replaceAll('"', '\\"')}${quoted[3]}` : input;
}

/**
 * Wraps the source of an expression so that it is a value. `wrapOffset` is how many characters were put in front.
 *
 * - Numbers, `true`, `false`, arrays, objects and heredocs stay as they are.
 * - A quoted text stays quoted, with backslashes before the quotes inside it; with a line feed it becomes a heredoc.
 * - Everything else is put in quotes.
 */
export function wrapTerraformExpression(input: string): { wrap: string; wrapOffset: number } {
  if (isValue(input)) return { wrap: input, wrapOffset: 0 };
  if (input.startsWith("<<")) return { wrap: input.endsWith("\n") ? input : `${input}\n`, wrapOffset: 0 };
  const text = escapeQuotes(input);
  if (!text.startsWith('"')) return { wrap: `"${text}"`, wrapOffset: 1 };
  if (!text.includes("\n")) return { wrap: text, wrapOffset: 0 };
  return { wrap: `<<EOE\n${text.slice(1, -1)}\nEOE\n`, wrapOffset: 5 };
}
