// The connection to the WebAssembly module: text in, JSON text or the text of an error out.
import { WASM_BASE64 } from "./wasm";

interface Exports {
  readonly memory: WebAssembly.Memory;
  input(length: number): number;
  convert(name: number, length: number): number;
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

/** Converts one text: the JSON text, or an exception with the message of the original package. */
export type Convert = (filename: string, contents: string) => string;

/** What stands for a value that is no text. As contents it is an error, as a name it is only shown. */
function describe(value: unknown): string {
  if (typeof value === "string") return value;
  if (value === undefined || value === null) return `<${value}>`;
  return typeof value === "number" || typeof value === "boolean" ? `<${typeof value}: ${value}>` : `<${typeof value}>`;
}

function connect(exports: Exports, platform: Platform): Convert {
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
  return (filename, contents) => {
    const name = write(describe(filename), 0);
    const length = write(describe(contents), name);
    const fine = exports.convert(name, length) === 1;
    const text = platform.decode(new Uint8Array(exports.memory.buffer, exports.output(), exports.output_len()));
    if (!fine) throw new Error(text);
    return text;
  };
}

/**
 * Starts the module at the first call; every later call gets the same one. Should it ever stop in the middle
 * of its work (no memory left), the next call gets a new one.
 */
export function starter(platform: Platform): () => Promise<Convert> {
  let started: Promise<Convert> | undefined;
  return () =>
    (started ??= Promise.resolve(platform.start(platform.fromBase64(WASM_BASE64))).then((instance) => {
      const convert = connect(instance.exports as unknown as Exports, platform);
      return (filename, contents) => {
        try {
          return convert(filename, contents);
        } catch (error) {
          if (error instanceof WebAssembly.RuntimeError) started = undefined;
          throw error;
        }
      };
    }));
}
