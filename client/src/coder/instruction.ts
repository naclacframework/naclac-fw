import type { IdlInstruction } from "../idl";
import { getIdlCodec, getStructFieldsCodec, getZeroCopyArgCodec } from "./types";
import { toCamelCase } from "../utils/case";

/**
 * Throws when a `string` argument has more UTF-8 bytes, or a `vec` argument
 * more elements, than the program accepts (`maxLen` in the IDL). The program
 * enforces the same limit; this only reports it before a transaction is sent.
 */
function assertWithinMaxLen(
  instructionName: string,
  argName: string,
  type: unknown,
  value: unknown,
  maxLen: number
): void {
  let length: number | undefined;
  let unit = "elements";
  if (type === "string" && typeof value === "string") {
    length = new TextEncoder().encode(value).length;
    unit = "bytes";
  } else if (
    typeof type === "object" &&
    type !== null &&
    "vec" in type &&
    (Array.isArray(value) || value instanceof Uint8Array)
  ) {
    length = value.length;
  }
  if (length !== undefined && length > maxLen) {
    throw new Error(
      `[Naclac] Argument "${argName}" for instruction "${instructionName}" is ${length} ${unit} long, ` +
      `but the program accepts at most ${maxLen}.`
    );
  }
}

/**
 * Serializes the arguments for a single instruction into a Uint8Array.
 *
 * Layout: [ discriminator | arg0 | arg1 | ... ]
 *
 * The discriminator is read directly from the IDL (the name-derived default
 * or the program's custom override) — no runtime hashing needed.
 *
 * @param instruction - The full IDL instruction object.
 * @param args        - A key-value map of argument names to their values.
 * @returns           A Uint8Array ready to be used as instruction data.
 */
export function encodeInstructionData(
  instruction: IdlInstruction,
  args: Record<string, unknown>,
  definedTypes?: readonly any[],
  isZeroCopy = false
): Uint8Array {
  const discriminator = new Uint8Array(instruction.discriminator);

  if (instruction.args.length === 0) {
    return discriminator;
  }

  const encodedArgs: Uint8Array[] = instruction.args.map((argDef) => {
    const camelName = toCamelCase(argDef.name);
    const value = args[camelName];
    if (value === undefined) {
      throw new Error(
        `[Naclac] Missing argument "${camelName}" for instruction "${instruction.name}". ` +
        `Expected arguments: [${instruction.args.map((a) => toCamelCase(a.name)).join(", ")}].`
      );
    }
    if (argDef.maxLen !== undefined) {
      assertWithinMaxLen(instruction.name, camelName, argDef.type, value, argDef.maxLen);
    }
    const codec = isZeroCopy
      ? getZeroCopyArgCodec(argDef.type, definedTypes)
      : getIdlCodec(argDef.type, definedTypes, false);
    return codec.encode(value);
  });

  const totalLength =
    discriminator.length +
    encodedArgs.reduce((sum, buf) => sum + buf.length, 0);

  const data = new Uint8Array(totalLength);
  let offset = 0;

  data.set(discriminator, offset);
  offset += discriminator.length;

  for (const encoded of encodedArgs) {
    data.set(encoded, offset);
    offset += encoded.length;
  }

  return data;
}

/**
 * Decodes raw on-chain account bytes for a named account type.
 * Skips the leading `dataOffset` bytes (the discriminator; 8 unless the
 * program declares a custom one) and deserializes field by field.
 *
 * Uses `getStructFieldsCodec`, which picks the packed zero-copy layout or the
 * Borsh/Wincode layout from `isZeroCopy`.
 *
 * @param fields     - The IDL field definitions for the account type.
 * @param data       - Raw bytes from the RPC (the full account data, excluding length prefix).
 * @param dataOffset - Where the fields start: the discriminator's byte length.
 * @returns          A plain object with decoded field values.
 */
export function decodeAccountData(
  fields: readonly { name: string; type: string | Record<string, unknown> }[],
  data: Uint8Array,
  definedTypes?: readonly any[],
  isZeroCopy = false,
  dataOffset = 8
): Record<string, unknown> {
  const codec = getStructFieldsCodec(fields as any[], definedTypes, isZeroCopy);
  const [value] = codec.read(data, dataOffset);
  return value as Record<string, unknown>;
}

/**
 * Like `decodeAccountData`, for an event: the fields must use up `data`
 * exactly. An account may be larger than its struct; an event written by the
 * program never is, so bytes left over mean the client is out of date.
 *
 * @throws If `data` is shorter than the fields, or bytes remain after them.
 */
export function decodeEventData(
  fields: readonly { name: string; type: string | Record<string, unknown> }[],
  data: Uint8Array,
  definedTypes?: readonly any[],
  isZeroCopy = false,
  dataOffset = 8
): Record<string, unknown> {
  const codec = getStructFieldsCodec(fields as any[], definedTypes, isZeroCopy);
  const [value, end] = codec.read(data, dataOffset);
  if (end !== data.length) {
    throw new Error(
      `[Naclac] ${data.length - end} unexpected byte(s) follow the event's fields; regenerate the client from the program's current IDL.`
    );
  }
  return value as Record<string, unknown>;
}

/**
 * Like `decodeAccountData`, but first requires `data` to start with
 * `discriminator`, so an account of a different type (or an uninitialized
 * one) is rejected instead of being decoded as garbage.
 *
 * @throws If `data` does not start with `discriminator`.
 */
export function decodeDiscriminatedAccountData(
  fields: readonly { name: string; type: string | Record<string, unknown> }[],
  data: Uint8Array,
  discriminator: Uint8Array,
  accountName: string,
  definedTypes?: readonly any[],
  isZeroCopy = false
): Record<string, unknown> {
  if (
    data.length < discriminator.length ||
    !discriminator.every((byte, i) => data[i] === byte)
  ) {
    throw new Error(
      `[Naclac] Account data does not start with the "${accountName}" discriminator (wrong account type, or not initialized).`
    );
  }
  return decodeAccountData(fields, data, definedTypes, isZeroCopy, discriminator.length);
}
