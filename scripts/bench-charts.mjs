#!/usr/bin/env node
// Writes assets/bench[-dark].svg, the benchmark section of the README, its headline and its speed badge from
// the results that bench/charts.json names. Every benchmark number in the README comes from here.
// Usage: node scripts/bench-charts.mjs --write | --check   (--check fails on any stale output)
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { barChart } from "./bench/svg.mjs";

const mode = process.argv[2];
if (mode !== "--write" && mode !== "--check") throw new Error("usage: bench-charts.mjs --write | --check");
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const config = JSON.parse(readFileSync(join(root, "bench/charts.json"), "utf8"));
const { input, ours, theirs, headline, labels, groups } = config;
if (input === null) {
  console.log("no results yet");
  process.exit(0);
}
const lines = readFileSync(join(root, input), "utf8").trim().split("\n").map((line) => JSON.parse(line));
const find = (group, name) => {
  const found = lines.find((line) => line.group === group && line.package === name);
  if (!found) throw new Error(`no result for ${group}, ${name}`);
  return found;
};
const digits = (value) => value.toFixed(value >= 100 ? 0 : value >= 10 ? 1 : 2);
const ms = (value) => (value >= 1000 ? `${digits(value / 1000)} s` : `${digits(value)} ms`);
const times = (a, b) => `${digits(b / a)}×`;
const thousands = (value) => value.toLocaleString("en-US");

const outputs = new Map();
for (const theme of ["light", "dark"]) {
  outputs.set(`assets/bench${theme === "dark" ? "-dark" : ""}.svg`, barChart({
    title: "Load the package and convert every file once",
    subtitle: "Milliseconds, lower is better. Every line is ten times the one before.",
    groups: Object.entries(groups).map(([id, label]) => ({ label, values: [find(id, ours).once_ms, find(id, theirs).once_ms] })),
    series: [`${labels[ours]} ${find(headline, ours).version}`, `${labels[theirs]} ${find(headline, theirs).version}`],
    theme,
    format: ms,
  }));
}

const cell = (line, text) => (line.refused === line.files ? "refused" : text);
const tables = Object.entries(groups).map(([id, label]) => {
  const base = find(id, theirs);
  const rows = Object.entries(labels).map(([name, title]) => {
    const line = find(id, name);
    const note = line.refused > 0 && line.refused < line.files ? ` (refuses ${line.refused})` : "";
    const cells = [ms(line.once_ms), times(line.once_ms, base.once_ms), ms(line.warm_ms), ms(line.load_ms + line.first_ms), `${Math.round(line.rss_mb)} MB`];
    return `| ${title} ${line.version}${note} | ${cells.map((text) => cell(line, text)).join(" | ")} |`;
  });
  return `**${label[0].toUpperCase()}${label.slice(1)}** (${thousands(base.files)} ${base.files === 1 ? "file" : "files"}, ${thousands(Math.round(base.bytes / 1000))} kB)

| | load and convert once | against ${labels[theirs]} | again, warm | load and first file | memory |
|---|---:|---:|---:|---:|---:|
${rows.join("\n")}`;
});
const machine = find(headline, ours);
const section = `
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/bench-dark.svg">
  <img src="assets/bench.svg" alt="Time to load each package and convert every file once, from the tables below" width="100%">
</picture>

${tables.join("\n\n")}

Machine: ${machine.cpu}, ${machine.cores} logical cores, ${machine.os}, Node.js ${machine.node}. Median of ${machine.runs} processes. Memory is the peak of the whole process; Node.js alone takes ${Math.round(machine.base_rss_mb)} MB of it. Raw data: [\`${input}\`](${input}).
`;

const replace = (text, name, body) => {
  const from = text.indexOf("-->", text.indexOf(`<!-- ${name}:start`)) + 3;
  const end = text.indexOf(`<!-- ${name}:end -->`);
  if (end < from) throw new Error(`README.md has no ${name} markers`);
  return text.slice(0, from) + body + text.slice(end);
};
const [a, b] = [find(headline, ours), find(headline, theirs)];
let readme = readFileSync(join(root, "README.md"), "utf8");
readme = replace(readme, "headline", `${times(a.once_ms, b.once_ms)} faster than ${labels[theirs]} ${b.version} on ${a.files} files of three AWS modules (${ms(a.once_ms)} against ${ms(b.once_ms)}), with ${Math.round(a.rss_mb)} MB of memory against ${Math.round(b.rss_mb)} MB`);
readme = replace(readme, "bench", section);
const badge = /\d+(\.\d+)?(?=%C3%97%20faster%20than)/g;
if ((readme.match(badge) ?? []).length !== 1) throw new Error("README.md has no speed badge");
outputs.set("README.md", readme.replace(badge, digits(b.once_ms / a.once_ms)));

let stale = 0;
for (const [name, text] of outputs) {
  const path = join(root, name);
  if ((existsSync(path) ? readFileSync(path, "utf8") : null) === text) continue;
  if (mode === "--write") writeFileSync(path, text);
  else {
    console.error(`stale: ${name}`);
    stale += 1;
  }
}
if (stale > 0) process.exit(1);
console.log(mode === "--write" ? "chart and README sections written" : "chart and README sections are current");
