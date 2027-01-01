// The entry for Node.js.
import { readFile, readdir } from "node:fs/promises";
import { join } from "node:path";
import { convertFolder } from "./folder";
import { starter } from "./module";

const convert = starter({
  start: (bytes) => new WebAssembly.Instance(new WebAssembly.Module(bytes)),
  fromBase64: (text) => new Uint8Array(Buffer.from(text, "base64")),
  decode: (bytes) => Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength).toString("utf8"),
});

/** Converts HCL to JSON. `filename` only appears in error messages. */
export async function parse(filename: string, contents: string): Promise<Record<string, any>> {
  return JSON.parse(await convert(filename, contents)) as Record<string, any>;
}

/** Converts all `.tf` and `.tf.json` files of one folder, without the folders in it, to one object. */
export async function convertFiles(workingDirectory: string): Promise<Record<string, any>> {
  return convertFolder(
    {
      names: () => readdir(workingDirectory),
      read: (name) =>
        readFile(join(workingDirectory, name), "utf8").catch((error: NodeJS.ErrnoException) => {
          if (error.code === "EISDIR") return undefined;
          throw error;
        }),
      empty: () => console.error(`No '.tf' or '.tf.json' files found in ${workingDirectory}`),
    },
    parse,
  );
}
