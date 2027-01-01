// Writes crates/hewstone/src/unicode/*.bin from the Unicode Character Database, version 15.0: which
// characters make names, how text is normalised (NFC), and where a visible character ends.
// Usage: node scripts/gen-unicode.mjs <folder with UnicodeData.txt, DerivedCoreProperties.txt,
//   CompositionExclusions.txt, GraphemeBreakProperty.txt and emoji-data.txt>
//   from https://www.unicode.org/Public/15.0.0/ucd/ (the last two in auxiliary/ and emoji/)
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const folder = process.argv[2];
if (!folder) throw new Error("usage: gen-unicode.mjs <folder>");
const lines = (file) => readFileSync(join(folder, file), "utf8").split("\n").map((line) => line.replace(/#.*/, "").trim()).filter(Boolean);
const hex = (text) => parseInt(text, 16);

/** [from, to, value] for each line whose property is a key of `values`, sorted, neighbours joined. */
function ranges(file, values) {
  const found = [];
  for (const line of lines(file)) {
    const [codes, property] = line.split(";").map((part) => part.trim());
    if (!(property in values)) continue;
    const [from, to = from] = codes.split("..").map(hex);
    found.push([from, to, values[property]]);
  }
  return join_(found);
}

function join_(found) {
  const joined = [];
  for (const [from, to, value] of found.sort((a, b) => a[0] - b[0])) {
    const last = joined.at(-1);
    if (last && last[1] === from - 1 && last[2] === value) last[1] = to;
    else joined.push([from, to, value]);
  }
  return joined;
}

const number = (bytes, value) => {
  for (; value >= 0x80; value = Math.floor(value / 0x80)) bytes.push((value % 0x80) | 0x80);
  bytes.push(value);
};

/** The gap since the range before, the length less one, the value. */
function packRanges(list) {
  const bytes = [];
  let at = 0;
  for (const [from, to, value] of list) {
    number(bytes, from - at);
    number(bytes, to - from);
    bytes.push(value);
    at = to;
  }
  return bytes;
}

// Names: 1 may begin one, 2 may only continue one. ASCII is handled in code.
const start = new Set();
const names = [];
for (const [from, to] of ranges("DerivedCoreProperties.txt", { ID_Start: 1 })) for (let c = from; c <= to; c += 1) start.add(c);
for (const [from, to] of ranges("DerivedCoreProperties.txt", { ID_Continue: 1 })) {
  for (let c = Math.max(from, 0x80); c <= to; c += 1) names.push([c, c, start.has(c) ? 1 : 2]);
}

// Visible characters. The numbers are those of `Class` in grapheme.rs. Hangul syllables are computed.
const classes = { Control: 1, Extend: 2, ZWJ: 3, Regional_Indicator: 4, Prepend: 5, SpacingMark: 6, L: 7, V: 8, T: 9, Extended_Pictographic: 10 };
const visible = join_([...ranges("GraphemeBreakProperty.txt", classes), ...ranges("emoji-data.txt", classes)].filter(([, to]) => to >= 0x80).map(([from, to, value]) => [Math.max(from, 0x80), to, value]));

// Normalisation.
const excluded = new Set(lines("CompositionExclusions.txt").map(hex));
const order = [];
const parts = new Map();
const classOf = new Map();
for (const line of lines("UnicodeData.txt")) {
  const fields = line.split(";");
  const code = hex(fields[0]);
  const rank = Number(fields[3]);
  classOf.set(code, rank);
  if (rank > 0) order.push([code, code, rank]);
  if (fields[5] && !fields[5].startsWith("<")) parts.set(code, fields[5].split(" ").map(hex));
}
const decompositions = [];
let before = 0;
for (const [code, [first, second]] of [...parts].sort((a, b) => a[0] - b[0])) {
  // 0: one character. 1: two that do not compose again. 2: two that do.
  const composes = second !== undefined && !excluded.has(code) && !classOf.get(code) && !classOf.get(first);
  number(decompositions, code - before);
  decompositions.push(second === undefined ? 0 : composes ? 2 : 1);
  number(decompositions, first);
  if (second !== undefined) number(decompositions, second);
  before = code;
}

const tables = { names: packRanges(join_(names)), visible: packRanges(visible), order: packRanges(join_(order)), parts: decompositions };
for (const [name, bytes] of Object.entries(tables)) {
  writeFileSync(new URL(`../crates/hewstone/src/unicode/${name}.bin`, import.meta.url), Buffer.from(bytes));
  console.log(name, bytes.length);
}
