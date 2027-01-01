// Builds dist/: the WebAssembly module, put into a script as Base64 so that bundlers need no set-up, and the
// compiled TypeScript. Usage: node scripts/build.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(root, "dist");
const run = (command, args) => execFileSync(command, args, { cwd: root, stdio: "inherit" });

run("cargo", ["build", "--locked", "--release", "-p", "hewstone-wasm", "--target", "wasm32-unknown-unknown", "--target-dir", "target"]);
const wasm = readFileSync(join(root, "target/wasm32-unknown-unknown/release/hewstone_wasm.wasm"));
const generated = join(root, "js/src/wasm.ts");
writeFileSync(generated, `// Written by scripts/build.mjs from crates/hewstone-wasm.\nexport const WASM_BASE64 =\n  "${wasm.toString("base64")}";\n`);

rmSync(dist, { recursive: true, force: true });
mkdirSync(dist);
const tsc = createRequire(import.meta.url).resolve("typescript/bin/tsc");
run(process.execPath, [tsc, "-p", "js/tsconfig.json"]);

// The browser entry is an ES module of its own. The Node.js entry is CommonJS, and the ES module passes its
// functions on, so that a program that loads both ways has one module.
run(process.execPath, [tsc, "-p", "js/tsconfig.browser.json"]);
for (const name of ["browser", "expressions", "module", "syntax-tree", "wasm", "wrap"]) {
  const source = readFileSync(join(dist, "esm", `${name}.js`), "utf8").replace(/(from "\.\/[\w-]+)"/g, '$1.mjs"');
  writeFileSync(join(dist, `${name}.mjs`), source);
}
const types = readFileSync(join(dist, "esm/browser.d.ts"), "utf8").replace(/"(\.\/[\w-]+)"/g, '"$1.js"');
writeFileSync(join(dist, "browser.d.mts"), types);
rmSync(join(dist, "esm"), { recursive: true });
const names = Object.keys(createRequire(import.meta.url)(join(dist, "index.js"))).join(", ");
writeFileSync(join(dist, "index.mjs"), `import api from "./index.js";\nexport const { ${names} } = api;\n`);
writeFileSync(join(dist, "index.d.mts"), 'export * from "./index.js";\n');
console.log(`hewstone.wasm: ${wasm.length} bytes`);
