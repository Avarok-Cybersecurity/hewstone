// The connection to the WebAssembly module: text in, JSON text or the text of an error out.
import { WASM_BASE64 } from "./wasm";

/** What the module makes of a text. Each takes the lengths of the name and of both, and returns 1 for JSON. */
export type Work = "convert" | "expression_tree" | "references";

interface Exports extends Record<Work, (name: number, length: number) => number> {
  readonly memory: WebAssembly.Memory;
  input(length: number): number;
  output(): number;
  output_len(): number;
}

/** What differs between Node.js and browsers: compiling, and decoding. */
export interface Platform {
  /** Compiles and starts the module. It has no imports. */
  start(bytes: Uint8Array<ArrayBuffer>): WebAssembly.Instance | Promise<WebAssembly.Instance>;
  fromBase64(text: string): Uint8Array<ArrayBuffer>;
  /** UTF-8 to text. */
  decode(bytes: Uint8Array): string;
}

const encoder = new TextEncoder();

/** The JSON text, or the message of the original package. */
interface Answer {
  readonly fine: boolean;
  readonly text: string;
}
type Run = (work: Work, filename: string, contents: string) => Answer;
/** Gives a text to the module and returns JSON text, or rejects with the message of the module. */
export type Ask = (work: Work, filename: string, contents: string) => Promise<string>;

/** What stands for a value that is no text. As contents it is an error, as a name it is only shown. */
function describe(value: unknown): string {
  if (typeof value === "string") return value;
  if (value === undefined || value === null) return `<${value}>`;
  return typeof value === "number" || typeof value === "boolean" ? `<${typeof value}: ${value}>` : `<${typeof value}>`;
}

function connect(exports: Exports, platform: Platform): Run {
  /** Writes text at `at` in the input and returns where it ends. Most text is ASCII and fits at once. */
  const write = (text: string, at: number): number => {
    let rest = text;
    let end = at;
    let room = rest.length;
    for (;;) {
      const start = exports.input(end + room) + end;
      const { read, written } = encoder.encodeInto(rest, new Uint8Array(exports.memory.buffer, start, room));
      end += written;
      if (read === rest.length) return end;
      rest = rest.slice(read);
      room = rest.length * 3;
    }
  };
  return (work, filename, contents) => {
    const name = write(describe(filename), 0);
    const length = write(describe(contents), name);
    const fine = exports[work](name, length) === 1;
    const text = platform.decode(new Uint8Array(exports.memory.buffer, exports.output(), exports.output_len()));
    return { fine, text };
  };
}

/**
 * Starts the module at the first call; every later call uses the same one. Should it ever stop in the middle
 * of its work (no memory left), what it holds is not to be trusted any more, and the calls after that get a
 * new one.
 */
export function starter(platform: Platform): Ask {
  let started: Promise<Run> | undefined;
  return async (work, filename, contents) => {
    for (;;) {
      const current = (started ??= Promise.resolve(platform.start(platform.fromBase64(WASM_BASE64))).then(
        (instance) => connect(instance.exports as unknown as Exports, platform),
      ));
      const run = await current;
      // Another call may have broken it while this one waited.
      if (started !== current) continue;
      let answer: Answer;
      try {
        answer = run(work, filename, contents);
      } catch (error) {
        started = undefined;
        throw error;
      }
      if (!answer.fine) throw new Error(answer.text);
      return answer.text;
    }
  };
}
