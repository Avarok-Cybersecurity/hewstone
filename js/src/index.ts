// The entry for Node.js.
import { starter } from "./module";

const start = starter({
  start: (bytes) => new WebAssembly.Instance(new WebAssembly.Module(bytes)),
  fromBase64: (text) => new Uint8Array(Buffer.from(text, "base64")),
  decode: (bytes) => Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength).toString("utf8"),
});

/** Converts HCL to JSON. `filename` only appears in error messages. */
export async function parse(filename: string, contents: string): Promise<Record<string, any>> {
  return JSON.parse((await start())(filename, contents)) as Record<string, any>;
}
export async function convertFiles(_folder: string): Promise<Record<string, any>> {
  throw new Error("not yet");
}
