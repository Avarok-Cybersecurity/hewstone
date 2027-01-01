# 5. Benchmarks

`node bench/run.mjs <corpus> <folder-with-the-packages>` writes one JSON line for each package and group into `bench/results/`.
The tables and the chart in the README are made from that file by `scripts/bench-charts.mjs`, and CI checks that they fit.

**Inputs.** Files of the 700 repositories in `compat/repos.json`, chosen by rule:

- all `.tf` files of the AWS modules eks, vpc and rds, with their examples and tests;
- the `main.tf` at the top of every repository that has one;
- the largest `.tf` file of all;
- among those `main.tf` files, the one of median size.

**One measurement** is a new process. It loads the package, converts every file once in order, and then three times again. Measured are

- *load and convert once*: from before `require` to the last result, as in a tool that starts, reads a project and ends;
- *again, warm*: the median of the three further rounds;
- *load and first file*: from before `require` to the first result;
- *memory*: the largest size of the whole process after the first round, as the operating system reports it.

Files are read before the clock starts. Node.js itself is not in the times, but it is in the memory. The packages take turns, and each number
is the median of five processes.

**What is compared.** All packages get the same text and give their usual result. That of @arkwarden/hcl-parser is a syntax tree and not
JSON, and hcl2-parser has other rules for the JSON, so these two do not do the same work. A file that a package refuses counts as done, in
its favour, and the table gives the number.

**Equal results** are not checked while measuring. `compat/compare.mjs` does it with the same files, on every change.

The numbers in the README come from a runner of GitHub, started by hand with `bench.yml`. Times vary between machines, and less so do ratios.
