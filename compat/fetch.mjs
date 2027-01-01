// Fetches the HCL files of the repositories in repos.json, each at its recorded commit, as test data.
// Nothing of it is committed here. Usage: node compat/fetch.mjs <output-folder> [count]
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { gunzipSync } from "node:zlib";

const WANTED = /\.(tf|tofu|hcl|tfvars|tf\.json)$/;
const out = process.argv[2];
if (!out) throw new Error("usage: node compat/fetch.mjs <output-folder> [count]");
const all = JSON.parse(readFileSync(new URL("repos.json", import.meta.url), "utf8"));
const repos = all.slice(0, process.argv[3] ? Number(process.argv[3]) : all.length);

const text = (buf, from, length) => {
  const end = buf.indexOf(0, from);
  return buf.toString("utf8", from, end === -1 || end > from + length ? from + length : end);
};

/** The regular files of a tar archive as [path, bytes]; understands ustar prefixes and pax and GNU long names. */
function* files(tar) {
  let long = "";
  for (let at = 0; at + 512 <= tar.length && tar[at] !== 0; ) {
    const size = parseInt(text(tar, at + 124, 12), 8) || 0;
    const type = String.fromCharCode(tar[at + 156]);
    const body = tar.subarray(at + 512, at + 512 + size);
    const prefix = text(tar, at + 345, 155);
    const name = long || (prefix ? `${prefix}/` : "") + text(tar, at, 100);
    at += 512 + Math.ceil(size / 512) * 512;
    if (type === "x") long = /(?:^|\n)\d+ path=([^\n]*)\n/.exec(body.toString("utf8"))?.[1] ?? "";
    else if (type === "L") long = text(body, 0, body.length);
    else if (type !== "g") {
      if (type === "0" || type === "\0") yield [name, body];
      long = "";
    }
  }
}

async function fetchRepo({ repo, commit }) {
  const target = join(out, repo.replace("/", "__"));
  if (existsSync(target)) return 0;
  const response = await fetch(`https://codeload.github.com/${repo}/tar.gz/${commit}`);
  if (!response.ok) throw new Error(`${repo}@${commit}: HTTP ${response.status}`);
  const partial = `${target}.partial`;
  mkdirSync(partial, { recursive: true });
  let count = 0;
  for (const [name, body] of files(gunzipSync(Buffer.from(await response.arrayBuffer())))) {
    const path = name.split("/").slice(1);
    if (!WANTED.test(name) || path.some((part) => part === ".." || part === "")) continue;
    const file = join(partial, ...path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, body);
    count += 1;
  }
  renameSync(partial, target);
  return count;
}

let total = 0;
const failed = [];
const queue = [...repos];
await Promise.all(Array.from({ length: 4 }, async () => {
  for (let next = queue.shift(); next; next = queue.shift()) {
    try {
      const count = await fetchRepo(next);
      total += count;
    } catch (error) { failed.push(String(error.message)); }
  }
}));
console.log(`${total} files from ${repos.length - failed.length} repositories`);
if (failed.length) { console.error(failed.join("\n")); process.exit(1); }
