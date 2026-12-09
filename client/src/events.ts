import type { NaclacIdl } from "./idl";
import { resolveDiscriminator } from "./utils/hash";
import { decodeEventData } from "./coder/instruction";
import { decodeBase64 } from "./utils/common";
import { getBase58Codec } from "@solana/codecs";

const PROGRAM_DATA_PREFIX = "Program data: ";
const PROGRAM_ID_PATTERN = /^[1-9A-HJ-NP-Za-km-z]{32,44}$/;

/**
 * The `Program data:` lines `programId` itself wrote, in log order. The runtime
 * brackets each program's output with `Program <id> invoke [n]` and
 * `Program <id> success` / `failed`, and a line belongs to the program on top
 * of that stack. A program cannot forge a bracket: everything it logs is
 * prefixed `Program log:` or `Program data:`, and a bracket carries a base58
 * program id.
 */
export function logsWrittenBy(programId: string, logs: readonly string[]): string[] {
  const stack: string[] = [];
  const written: string[] = [];
  for (const log of logs) {
    if (log.startsWith(PROGRAM_DATA_PREFIX)) {
      if (stack[stack.length - 1] === programId) written.push(log);
      continue;
    }
    if (!log.startsWith("Program ")) continue;
    const rest = log.slice("Program ".length);
    const space = rest.indexOf(" ");
    if (space < 0) continue;
    const id = rest.slice(0, space);
    const tail = rest.slice(space + 1);
    if (!PROGRAM_ID_PATTERN.test(id)) continue;
    if (tail.startsWith("invoke [")) {
      stack.push(id);
    } else if (tail === "success" || tail.startsWith("failed")) {
      stack.pop();
    }
  }
  return written;
}

/**
 * Decodes a single "Program data: ..." log line as `eventDef`'s event,
 * returning `null` if the line isn't a program-data log or its discriminator
 * doesn't match. Callers pass only lines `logsWrittenBy` returned for the
 * event's program. Shared by the Legacy and Kit clients' live subscription
 * paths and the race-free `parseEventsFromLogs` path below, so there's exactly
 * one place that knows how a Naclac event is actually encoded in a log line.
 *
 * @throws If the line carries the event's discriminator but is not exactly
 * that event: more than one data field, or bytes left after the event's fields.
 */
export function tryDecodeEventLog(
  eventDef: { fields: unknown },
  discriminator: Uint8Array,
  log: string,
  definedTypes?: readonly any[],
  isZeroCopy = false,
): any | null {
  if (!log.startsWith(PROGRAM_DATA_PREFIX)) return null;

  const fields = log.slice(PROGRAM_DATA_PREFIX.length).trim().split(/\s+/);
  let first: Uint8Array;
  try {
    first = decodeBase64(fields[0]);
  } catch {
    return null;
  }
  const match =
    first.length >= discriminator.length &&
    discriminator.every((b, i) => first[i] === b);
  if (!match) return null;

  if (fields.length !== 1) {
    throw new Error(
      `[Naclac] An event is logged as one data field, but this line has ${fields.length}.`,
    );
  }
  return decodeEventData(
    eventDef.fields as any,
    new Uint8Array(first),
    definedTypes,
    isZeroCopy,
    discriminator.length,
  );
}

/**
 * The events of one kind in the lines `programId` wrote to `logs`, for a live
 * subscription. A line that carries the event's discriminator but does not
 * decode is reported with `console.error` and skipped, so one bad line never
 * ends the subscription.
 */
export function decodeLiveEventLogs(
  programId: string,
  eventName: string,
  eventDef: { fields: unknown },
  discriminator: Uint8Array,
  logs: readonly string[],
  definedTypes?: readonly any[],
  isZeroCopy = false,
): any[] {
  const decoded: any[] = [];
  for (const log of logsWrittenBy(programId, logs)) {
    try {
      const event = tryDecodeEventLog(eventDef, discriminator, log, definedTypes, isZeroCopy);
      if (event !== null) decoded.push(event);
    } catch (error) {
      console.error(
        `[Naclac] A "${eventName}" event line from ${programId} could not be decoded:`,
        error,
      );
    }
  }
  return decoded;
}

/**
 * Decodes every occurrence of `eventName` found in an already-fetched list of
 * transaction log lines.
 *
 * Unlike `Program.addEventListener`/`waitForEvent` (a live websocket
 * subscription — the right tool for reacting to events across many *future*
 * transactions you don't know the signature of yet, e.g. an indexer or bot),
 * this reads events out of a transaction that has already confirmed, with no
 * timing window to race: the logs already exist and aren't going anywhere.
 * This is what `.rpc()`'s returned `parseEvents()` uses to read events from
 * the transaction you just sent — mirroring the Rust SDK's
 * `tx_meta.parse_events_zero_copy()`/`parse_events_borsh()`.
 */
export function parseEventsFromLogs<T = any>(
  idl: NaclacIdl,
  eventName: string,
  logs: readonly string[],
  isZeroCopy = false,
): T[] {
  const eventDef = idl.events?.find((e) => e.name === eventName);
  if (!eventDef) {
    throw new Error(`[Naclac] Event "${eventName}" not found in IDL.`);
  }

  const discriminator = resolveDiscriminator(eventDef.discriminator, "event", eventName);
  const results: T[] = [];

  for (const log of logsWrittenBy(idl.address, logs)) {
    const decoded = tryDecodeEventLog(eventDef as any, discriminator, log, idl.definedTypes, isZeroCopy);
    if (decoded !== null) results.push(decoded as T);
  }

  return results;
}

/**
 * A CPI-invoked instruction from a transaction's inner-instruction trace,
 * with its account keys already resolved to base58 addresses.
 */
export interface NaclacInnerInstruction {
  /** Index of the top-level instruction this CPI was made under. */
  outerIndex: number;
  /** 2 for a CPI made by a top-level instruction; 0 if the node didn't report it. */
  stackHeight: number;
  programId: string;
  accounts: readonly string[];
  data: Uint8Array;
}

/** Compiled inner instructions exactly as `getTransaction` reports them. */
export interface RpcInnerInstructions {
  index: number;
  instructions: ReadonlyArray<{
    programIdIndex: number;
    accounts: readonly number[];
    /** base58 */
    data: string;
    stackHeight?: number | null;
  }>;
}

/**
 * Resolves RPC-reported compiled inner instructions against the
 * transaction's full account-key list (static keys, then address-lookup-table
 * writable keys, then readonly keys). `undefined` means "unavailable" — the
 * node omitted them or a key couldn't be resolved — which is different from
 * `[]` (the transaction made no CPIs).
 */
export function resolveRpcInnerInstructions(
  accountKeys: readonly string[],
  list: readonly RpcInnerInstructions[] | null | undefined,
): NaclacInnerInstruction[] | undefined {
  if (!list) return undefined;
  const base58 = getBase58Codec();
  const resolved: NaclacInnerInstruction[] = [];
  for (const set of list) {
    for (const ix of set.instructions) {
      const programId = accountKeys[ix.programIdIndex];
      const accounts = ix.accounts.map((index) => accountKeys[index]);
      if (programId === undefined || accounts.some((key) => key === undefined)) {
        return undefined;
      }
      resolved.push({
        outerIndex: set.index,
        stackHeight: ix.stackHeight ?? 0,
        programId,
        accounts,
        data: Uint8Array.from(base58.encode(ix.data)),
      });
    }
  }
  return resolved;
}

/**
 * Decodes every occurrence of `eventName` that the program emitted as a
 * self-CPI (`emit_cpi!`). A call counts only if it invokes this program, its
 * first account is the program's own `event_authority` PDA (`eventAuthority`,
 * base58 — the caller derives it from seeds `["__event_authority"]`), and its
 * data starts with the IDL's `eventCpiTag`; the program's receive arm rejects
 * the call unless that PDA actually signed. Returns `[]` for a program whose
 * IDL has no `eventCpiTag`. Only pass inner instructions of a *successful*
 * transaction — a failed one's calls were never committed.
 */
export function parseEventsFromInnerInstructions<T = any>(
  idl: NaclacIdl,
  eventName: string,
  innerInstructions: readonly NaclacInnerInstruction[],
  eventAuthority: string,
  isZeroCopy = false,
): T[] {
  const eventDef = idl.events?.find((e) => e.name === eventName);
  if (!eventDef) {
    throw new Error(`[Naclac] Event "${eventName}" not found in IDL.`);
  }
  const tag = idl.eventCpiTag;
  if (!tag || tag.length === 0) return [];

  const discriminator = resolveDiscriminator(eventDef.discriminator, "event", eventName);
  const results: T[] = [];

  for (const call of innerInstructions) {
    if (call.programId !== idl.address || call.accounts[0] !== eventAuthority) continue;
    const data = call.data;
    if (data.length < tag.length + discriminator.length) continue;
    if (!tag.every((b, i) => data[i] === b)) continue;
    const body = data.subarray(tag.length);
    if (!discriminator.every((b, i) => body[i] === b)) continue;

    results.push(
      decodeEventData(
        eventDef.fields as any,
        new Uint8Array(body),
        idl.definedTypes,
        isZeroCopy,
        discriminator.length,
      ) as T,
    );
  }

  return results;
}

/**
 * Decodes `eventName` from everything a confirmed transaction recorded: its
 * log lines (`emit()`), then — when `innerInstructions` and `eventAuthority`
 * are supplied — its self-CPI events (`emit_cpi!`), in that order.
 */
export function parseEventsFromTransaction<T = any>(
  idl: NaclacIdl,
  eventName: string,
  tx: {
    logs: readonly string[];
    innerInstructions?: readonly NaclacInnerInstruction[];
    eventAuthority?: string;
  },
  isZeroCopy = false,
): T[] {
  const fromLogs = parseEventsFromLogs<T>(idl, eventName, tx.logs, isZeroCopy);
  if (!tx.innerInstructions || tx.eventAuthority === undefined) return fromLogs;
  return [
    ...fromLogs,
    ...parseEventsFromInnerInstructions<T>(
      idl,
      eventName,
      tx.innerInstructions,
      tx.eventAuthority,
      isZeroCopy,
    ),
  ];
}

/**
 * The result of `.rpc()`: the confirmed transaction's signature and logs,
 * plus a convenience method to decode any events it emitted. Reading events
 * this way (rather than via `Program.addEventListener`/`waitForEvent`, a live
 * websocket subscription) is race-free — these logs belong to a transaction
 * that has already confirmed, so there's no timing window where an event
 * could be missed. `parseEvents` also decodes events the program emitted as
 * self-CPIs (`emit_cpi!`), which never appear in the logs; those are visible
 * only here and in `innerInstructions`, not to the live listeners.
 */
export interface NaclacRpcResult {
  signature: string;
  logs: string[];
  /** `undefined` when the backend couldn't supply them (not the same as `[]`). */
  innerInstructions?: NaclacInnerInstruction[];
  /**
   * Set when fetching the confirmed transaction failed. `logs` is then empty
   * and `innerInstructions` is `undefined` without being data from the chain,
   * and `parseEvents` throws.
   */
  logsError?: Error;
  parseEvents<T = any>(eventName: string): T[];
}
