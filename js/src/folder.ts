// All Terraform files of one folder as one object.

/** What is needed from the file system. */
export interface Folder {
  names(): Promise<string[]>;
  /** The text of a file, or undefined for something that is no file. */
  read(name: string): Promise<string | undefined>;
  /** Called when the folder has no Terraform files. */
  empty(): void;
}

type Json = Record<string, any>;

const NAME = "hcl2json.tf";

const isObject = (value: unknown): value is Json => typeof value === "object" && value !== null;

/** Puts what is in `source` into `target`: arrays are joined, objects merged, anything else replaced. */
function merge(target: Json, source: unknown): Json {
  // Object.keys says it itself for null.
  if (source !== null && typeof source !== "object") {
    throw new Error(`Invalid usage. Both source (${JSON.stringify(source)}) and target (${JSON.stringify(target)}) must be objects`);
  }
  for (const key of Object.keys(source as Json)) {
    const value: unknown = (source as Json)[key];
    const known: unknown = Object.hasOwn(target, key) ? target[key] : undefined;
    let merged = value;
    if (Array.isArray(value)) {
      if (Array.isArray(known)) merged = [...known, ...value];
    } else if (isObject(value)) {
      merged = merge(isObject(known) ? known : {}, value);
    }
    // An assignment to `__proto__` would change the prototype instead.
    Object.defineProperty(target, key, { value: merged, writable: true, enumerable: true, configurable: true });
  }
  return target;
}

/** The `.tf` files are read as one text, and then the `.tf.json` files are merged into the result. */
export async function convertFolder(
  folder: Folder,
  parse: (filename: string, contents: string) => Promise<Json>,
): Promise<Json> {
  const names = (await folder.names())
    .filter((name) => name.endsWith(".tf") || name.endsWith(".tf.json"))
    .sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
  const files = (await Promise.all(names.map(async (name) => ({ name, text: await folder.read(name) })))).filter(
    (file): file is { name: string; text: string } => file.text !== undefined,
  );
  if (files.length === 0) {
    folder.empty();
    return {};
  }
  const json = files.filter((file) => file.name.endsWith(".json")).map((file): unknown => JSON.parse(file.text));
  const hcl = files.filter((file) => file.name.endsWith(".tf")).map((file) => file.text);
  const target = hcl.length > 0 ? await parse(NAME, hcl.join("\n")) : {};
  return json.reduce<Json>(merge, target);
}
