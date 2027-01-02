// Random numbers and changes to texts, the same for the same seed.

/** Returns a function that gives whole numbers below a limit (mulberry32). */
export function generator(seed) {
  let state = seed;
  return (limit) => {
    state = (state + 0x6d2b79f5) | 0;
    let value = Math.imul(state ^ (state >>> 15), 1 | state);
    value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value;
    return ((value ^ (value >>> 14)) >>> 0) % limit;
  };
}

const TOKEN = /[\p{L}_][\p{L}\p{N}_-]*|\d+|\s+|[^]/gu;

/** Returns a function that adds, removes, replaces or repeats one to three parts of a text. */
export function changer(random, pieces) {
  const piece = () => pieces[random(pieces.length)];
  return (text) => {
    const tokens = text.match(TOKEN) ?? [];
    for (let changes = 1 + random(3); changes > 0; changes--) {
      const at = random(tokens.length + 1);
      const kind = random(5);
      if (kind === 0) tokens.splice(at, 1);
      else if (kind === 1) tokens.splice(at, 0, piece());
      else if (kind === 2) tokens.splice(at, 1, piece());
      else if (kind === 3) tokens.splice(at, 0, ...tokens.slice(random(tokens.length + 1)).slice(0, 1 + random(6)));
      else tokens.splice(at, random(6));
    }
    return tokens.join("");
  };
}

/** Parts of the language, whole and broken. */
export const PIECES = [
  ..."()[]{}\"\"\n\n\n  ,,..:=?*-!+/%<>&|^~;'`#$@\\0123456789eabxé",
  ..."${ %{ ~} } } ::  ... => == && || <= << <<E\n <<-E\n E\n \nE\n // /* */ 1.5 1.2.3 1e3 .5 if else endif for endfor in true null".split(" "),
  ..."%{if x} %{else} %{endif} %{for a in b} %{endfor} ${x} ${~ \\n \\u00e9 \\x $${ %%{ [*] .* .0 [0] f( b { \r\n \r e\u0301 \u200d 🇩🇪 “".split(" "),
  " ? ", " : ", " = ", "a = 1\n", "b \"c\" {\n", "}\n", "x y\n", "a = )\n", " if ", " in ",
];
