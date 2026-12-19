// Applies the `getProgramAccounts` filters (`dataSize` and `memcmp`) a real RPC
// node applies, for the litesvm providers, which list every account of a
// program and have no node to filter for them.

import { getBase58Codec } from "@solana/codecs";
import { decodeBase64 } from "./common";

type AccountData = { data: Uint8Array };

function filterBytes(bytes: string, encoding: unknown): Uint8Array {
  if (encoding === undefined || encoding === "base58") {
    return new Uint8Array(getBase58Codec().encode(bytes));
  }
  if (encoding === "base64") {
    return decodeBase64(bytes);
  }
  throw new Error(
    `Naclac Error: a memcmp filter with encoding "${String(encoding)}" is not supported on litesvm. Use base58 or base64.`,
  );
}

function compileFilter(filter: unknown): (data: Uint8Array) => boolean {
  const candidate = filter as {
    dataSize?: unknown;
    memcmp?: { offset?: unknown; bytes?: unknown; encoding?: unknown };
  };

  if (typeof candidate?.dataSize === "number") {
    const size = candidate.dataSize;
    return (data) => data.length === size;
  }

  const memcmp = candidate?.memcmp;
  if (
    memcmp !== undefined &&
    typeof memcmp.offset === "number" &&
    typeof memcmp.bytes === "string"
  ) {
    const offset = memcmp.offset;
    const expected = filterBytes(memcmp.bytes, memcmp.encoding);
    return (data) => {
      if (data.length < offset + expected.length) return false;
      for (let i = 0; i < expected.length; i++) {
        if (data[offset + i] !== expected[i]) return false;
      }
      return true;
    };
  }

  throw new Error(
    `Naclac Error: the getProgramAccounts filter ${JSON.stringify(filter)} is not supported on litesvm. Use { dataSize } or { memcmp: { offset, bytes } }.`,
  );
}

/** The `accounts` that match every filter, as a real RPC node would return them. */
export function filterProgramAccounts<T extends AccountData>(
  accounts: readonly T[],
  filters: readonly unknown[] | undefined,
): T[] {
  const checks = (filters ?? []).map(compileFilter);
  return accounts.filter((account) => checks.every((check) => check(account.data)));
}
