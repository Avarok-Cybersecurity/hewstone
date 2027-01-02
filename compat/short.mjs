// Gives every short text over two small alphabets to both packages, in several surroundings. Random changes
// rarely put the same rare things next to each other; here every combination comes up.
// Usage: node compat/short.mjs [longest text, default 3]
import { createRequire } from "node:module";
import * as ours from "@avarok/hewstone";
import { nameDifference } from "./differences.mjs";

const theirs = createRequire(import.meta.url)("@cdktf/hcl2json");
const longest = Number(process.argv[2] ?? 3);
const ALPHABETS = {
  characters: {
    parts: [..."${}\r\n~\" a\\%\u0301"],
    around: [["a = <<E\n", "\nE\n"], ['a = "', '"\n'], ["a = <<-E\n ", "\n b\n E\n"]],
  },
  tokens: {
    parts: ["a", " b", "1", ".", "*", "[", "]", "(", ")", "{", "}", ",", " ? ", ":", "=", "\n", "-", "...", '"', " if ", "=>", "${", "%{"],
    around: [["a = ", "\n"], ["a = [for x in y : ", "]\n"], ["b = )\na = {for x in y : ", "}\n"], ['a = "${', '}"\n']],
  },
};

const answer = async (call) => {
  try {
    return JSON.stringify(await call());
  } catch (error) {
    return `error: ${error.message}`;
  }
};

const counts = { texts: 0, named: 0, differences: 0 };
const compare = async (name, text) => {
  const [a, b] = await Promise.all([theirs, ours].map((side) => answer(() => side[name]("t.tf", text))));
  counts.texts += 1;
  if (a === b) return;
  if (nameDifference(text, a, b)) return void (counts.named += 1);
  counts.differences += 1;
  if (counts.differences <= 20) console.log(`${name} ${JSON.stringify(text)}\n  theirs ${a.slice(0, 400)}\n  ours   ${b.slice(0, 400)}`);
};

for (const { parts, around } of Object.values(ALPHABETS)) {
  for (let length = 1; length <= longest; length += 1) {
    for (let number = 0; number < parts.length ** length; number += 1) {
      let text = "";
      for (let rest = number, place = 0; place < length; place += 1, rest = Math.floor(rest / parts.length)) {
        text += parts[rest % parts.length];
      }
      for (const [before, after] of around) await compare("parse", before + text + after);
      await compare("getExpressionAst", text);
      await compare("getReferencesInExpression", `\${${text}}`);
    }
  }
}
console.log(JSON.stringify(counts));
process.exit(counts.differences === 0 ? 0 : 1);
