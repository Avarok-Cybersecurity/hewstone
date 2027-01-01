// The entry for browsers, workers and bundlers: `parse` without files.
import { starter } from "./module";

const decoder = new TextDecoder();
const convert = starter({
  start: async (bytes) => (await WebAssembly.instantiate(bytes)).instance,
  fromBase64: (text) => Uint8Array.from(atob(text), (character) => character.charCodeAt(0)),
  decode: (bytes) => decoder.decode(bytes),
});

/** Converts HCL to JSON. `filename` only appears in error messages. */
export async function parse(filename: string, contents: string): Promise<Record<string, any>> {
  return JSON.parse(await convert(filename, contents)) as Record<string, any>;
}
