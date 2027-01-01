// Runs every cell in processes of its own, in turns, and writes one JSON line per package and group with the
// median of each measure. Usage: node bench/run.mjs <corpus> <folder-with-node_modules> [runs]
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { arch, cpus, loadavg, release, tmpdir, totalmem, type } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { groups } from "./groups.mjs";

const require = createRequire(import.meta.url);
const packages = require("./packages.cjs");
const here = dirname(fileURLToPath(import.meta.url));
const [corpus, from, runsText = "5"] = process.argv.slice(2);
if (!corpus || !from) throw new Error("usage: node bench/run.mjs <corpus> <folder-with-node_modules> [runs]");
const runs = Number(runsText);

const version = (name) => {
  const main = require.resolve(packages.module(name), { paths: [from] });
  const root = main.slice(0, main.lastIndexOf(`${packages.module(name)}/`) + packages.module(name).length);
  return JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version;
};
const median = (values) => [...values].sort((a, b) => a - b)[values.length >> 1];
const machine = {
  cpu: cpus()[0].model.trim(), cores: cpus().length, ram_gb: Math.round(totalmem() / 2 ** 30),
  os: `${type()} ${release()} ${arch()}`, node: process.version, date: new Date().toISOString().slice(0, 10),
};

const temporary = mkdtempSync(join(tmpdir(), "hewstone-bench-"));
const lines = [];
try {
  for (const [group, files] of Object.entries(groups(corpus))) {
    const list = join(temporary, "list.json");
    writeFileSync(list, JSON.stringify(files));
    const bytes = files.reduce((sum, file) => sum + statSync(file).size, 0);
    const cells = new Map(packages.names.map((name) => [name, []]));
    for (let run = 0; run < runs; run += 1)
      for (const name of packages.names) {
        try {
          cells.get(name)?.push(JSON.parse(execFileSync(process.execPath, [join(here, "cell.cjs"), name, from, list], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] })));
        } catch (error) {
          console.error(`${name} fails on ${group}: ${String(error.stderr).split("\n").find((line) => line.includes("Error")) ?? error.message}`);
          cells.delete(name);
        }
      }
    for (const [name, results] of cells) {
      const line = { group, package: name, version: version(name), files: files.length, bytes, runs };
      for (const key of Object.keys(results[0])) line[key] = Number(median(results.map((result) => result[key])).toPrecision(4));
      lines.push({ ...line, load: Number(loadavg()[0].toFixed(2)), ...machine });
      console.log(group, name, line.once_ms, "ms once", line.warm_ms, "ms warm", line.first_ms, "ms first", line.rss_mb, "MB");
    }
  }
} finally {
  rmSync(temporary, { recursive: true });
}
const results = join(here, "results");
mkdirSync(results, { recursive: true });
const slug = machine.cpu.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
const out = join(results, `${machine.date}-${slug}.jsonl`);
writeFileSync(out, lines.map((line) => JSON.stringify(line)).join("\n") + "\n");
console.log(out);
