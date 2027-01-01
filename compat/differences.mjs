// The intended differences from @cdktf/hcl2json, each with the texts it applies to. docs/COMPAT.md says why.

const ERROR = "error: ";
const LONG_DIGITS = /\d(?:\.?\d){154}/;

const DIFFERENCES = {
  // In texts and keys theirs rounds numbers to 154 digits; ours keeps them all.
  "digits after the 154th": (text, theirs, ours) =>
    LONG_DIGITS.test(text) && !theirs.startsWith(ERROR) && !ours.startsWith(ERROR),
  // Theirs writes thousands or millions of zeros, or does not come back; ours refuses.
  "more than 4096 digits": (_text, _theirs, ours) => ours.includes("would need more than 4096 digits"),
  // Theirs ends with a stack overflow, after which the module no longer answers.
  "more than 1000 levels": (_text, _theirs, ours) => ours.includes("Nested more than 1000 levels deep"),
};

/** The name of the intended difference between two answers, or undefined for any other one. */
export function nameDifference(text, theirs, ours) {
  return Object.keys(DIFFERENCES).find((name) => DIFFERENCES[name](text, theirs, ours));
}
