// The inputs: real files from compat/repos.json, chosen by rule and not by result.
import { existsSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

const tf = (folder) =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".tf"))
    .map((entry) => join(entry.parentPath ?? entry.path, entry.name))
    .sort();

/** Name to list of files. The corpus is what compat/fetch.mjs wrote. */
export function groups(corpus) {
  const repos = readdirSync(corpus).sort();
  const modules = ["eks", "vpc", "rds"].flatMap((name) => tf(join(corpus, `terraform-aws-modules__terraform-aws-${name}`)));
  const projects = repos.map((repo) => join(corpus, repo, "main.tf")).filter((file) => existsSync(file) && statSync(file).size > 0);
  const largest = tf(corpus).reduce((best, file) => (statSync(file).size > statSync(best).size ? file : best));
  const bySize = [...projects].sort((a, b) => statSync(a).size - statSync(b).size || (a < b ? -1 : 1));
  return { modules, projects, largest: [largest], "one file": [bySize[bySize.length >> 1]] };
}
