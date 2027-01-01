#!/usr/bin/env bash
# CI guards: every tracked source file has at most 250 lines, the crates have no unsafe code, no fetched
# configuration is committed, and every shown dependency line pins this version.
set -euo pipefail
limit=250
failures=0
fail() { echo "::error::$1"; failures=$((failures + 1)); }

while IFS= read -r file; do
  lines=$(wc -l < "$file" | tr -d '[:space:]')
  [ "$lines" -le "$limit" ] || fail "${file} has ${lines} lines (limit ${limit})"
done < <(git ls-files '*.rs' '*.ts' '*.mjs' '*.cjs' '*.sh' '*.yml' '*.md' ':!:CHANGELOG.md')

grep -q '^#!\[forbid(unsafe_code)\]' crates/hewstone/src/lib.rs || fail "the library does not forbid unsafe code"
# The binding may name its exports and nothing else.
if git grep -n -E '\bunsafe\b' -- 'crates/*.rs' | grep -v -E 'forbid\(unsafe_code\)|deny\(unsafe_code\)|#\[allow\(unsafe_code\)\] // an export$|//! '; then
  fail "unsafe code in the crates"
fi
exports=$(grep -c 'allow(unsafe_code)' crates/hewstone-wasm/src/lib.rs)
[ "$exports" -eq "$(grep -c '^#\[no_mangle\]$' crates/hewstone-wasm/src/lib.rs)" ] || fail "an allowance that is not an export"

configurations=$(git ls-files '*.tf' '*.tofu' '*.hcl' '*.tfvars' | grep -v '^js/test/data/' || true)
[ -z "$configurations" ] || fail "configurations of other projects: ${configurations}"

[ "$(node -p "Object.keys(require('./package.json').dependencies ?? {}).length")" = 0 ] || fail "package.json has dependencies"
if sed -n '/^\[dependencies\]/,$p' crates/hewstone/Cargo.toml | grep -q .; then fail "the library has dependencies"; fi

# Whoever copies a line from our texts gets an exact pin of this version.
version=$(node -p "require('./package.json').version")
[ "$version" = "$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\([^"]*\)".*/\1/p;}' Cargo.toml)" ] || fail "Cargo.toml has another version"
pins=$(git grep -n -E 'npm (install|i) .*hewstone|"@avarok/hewstone": "|^[+ ]*hewstone = ' -- README.md llms.txt refresh.toml docs crates/hewstone/README.md || true)
[ "$(wc -l <<<"$pins")" -ge 5 ] || fail "the pins are no longer where this check looks"
if grep -v -F -e "--save-exact @avarok/hewstone@${version}" -e "\"@avarok/hewstone\": \"${version}\"" -e "hewstone = \"=${version}\"" <<<"$pins"; then
  fail "a line above does not pin ${version}"
fi

[ "$failures" -eq 0 ] || { echo "${failures} guard failure(s)"; exit 1; }
echo "guards: all clear"
