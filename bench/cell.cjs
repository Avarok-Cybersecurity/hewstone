// One measurement in its own process: loads one package, converts every file of a list once, as a tool that
// starts, reads a project and ends does, and then again with everything warm. Prints one JSON line.
// Usage: node bench/cell.cjs <package> <folder-with-node_modules> <list.json>
"use strict";
const { readFileSync } = require("node:fs");
const { performance } = require("node:perf_hooks");
const { load } = require("./packages.cjs");

const WARM_PASSES = 3;
const [name, from, list] = process.argv.slice(2);
const sources = JSON.parse(readFileSync(list, "utf8")).map((file) => readFileSync(file, "utf8"));

/** Converts the sources in order; a file that a package refuses counts as done, and is counted. */
async function convertAll(convert, files) {
  let refused = 0;
  for (const source of files) {
    try {
      await convert(source);
    } catch {
      refused += 1;
    }
  }
  return refused;
}

(async () => {
  const before = process.resourceUsage().maxRSS;
  const start = performance.now();
  const convert = load(name, from);
  const loaded = performance.now();
  let refused = await convertAll(convert, sources.slice(0, 1));
  const first = performance.now();
  refused += await convertAll(convert, sources.slice(1));
  const once = performance.now();
  const after = process.resourceUsage().maxRSS;
  const warm = [];
  for (let i = 0; i < WARM_PASSES; i += 1) {
    const begin = performance.now();
    await convertAll(convert, sources);
    warm.push(performance.now() - begin);
  }
  warm.sort((a, b) => a - b);
  console.log(JSON.stringify({
    refused,
    load_ms: loaded - start,
    first_ms: first - loaded,
    once_ms: once - start,
    warm_ms: warm[WARM_PASSES >> 1],
    rss_mb: after / 1024,
    base_rss_mb: before / 1024,
  }));
})();
