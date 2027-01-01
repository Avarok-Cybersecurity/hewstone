// The packages that are measured, and the one call that turns a source into a result with each.
"use strict";
const { createRequire } = require("node:module");
const { join } = require("node:path");

const packages = {
  hewstone: { module: "@avarok/hewstone", call: (api) => (source) => api.parse("main.tf", source) },
  cdktf: { module: "@cdktf/hcl2json", call: (api) => (source) => api.parse("main.tf", source) },
  cdktn: { module: "@cdktn/hcl2json", call: (api) => (source) => api.parse("main.tf", source) },
  // The next two do something else, or the same in another way; docs/design/05-bench.md says what.
  "hcl2-parser": { module: "hcl2-parser", call: (api) => (source) => api.parseToObject(source) },
  arkwarden: { module: "@arkwarden/hcl-parser", call: (api) => (source) => api.parse(source) },
};

/** The main file of a package that is installed in a folder. (`require.resolve` with `paths` would find this repository.) */
const resolve = (name, from) => createRequire(join(from, "any.js")).resolve(packages[name].module);

/** Loads one package from a folder where it is installed. */
function load(name, from) {
  const entry = packages[name];
  if (!entry) throw new Error(`unknown package ${name}`);
  const api = require(resolve(name, from));
  return entry.call(api);
}

module.exports = { names: Object.keys(packages), module: (name) => packages[name].module, resolve, load };
