/**
 * @naclac/client — log-line event decoding
 *
 * A log line counts only when the event's own program wrote it, an event is
 * logged as one data field, and an event's payload is used up exactly, in a log
 * line and in a self-CPI alike. A live listener reports a malformed line and
 * keeps going.
 *
 * Run: pnpm test
 */

import { strict as assert } from "assert";
import {
  decodeLiveEventLogs,
  logsWrittenBy,
  parseEventsFromInnerInstructions,
  parseEventsFromLogs,
  type NaclacInnerInstruction,
} from "../src/events";
import type { NaclacIdl } from "../src/idl";

const PROGRAM = "11111111111111111111111111111112";
const OTHER = "11111111111111111111111111111113";
const AUTHORITY = "11111111111111111111111111111114";
const DISCRIMINATOR = [9, 9];
const TAG = [1, 2, 3];

const idl = {
  address: PROGRAM,
  metadata: { name: "t", version: "0", description: "" },
  instructions: [],
  accounts: [],
  events: [
    { name: "Counter", discriminator: DISCRIMINATOR, fields: [{ name: "value", type: "u64" }] },
  ],
  errors: [],
  constants: [],
  definedTypes: [],
  pdas: [],
  eventCpiTag: TAG,
} as unknown as NaclacIdl;

function u64(value: bigint): number[] {
  const bytes = new Uint8Array(8);
  new DataView(bytes.buffer).setBigUint64(0, value, true);
  return [...bytes];
}

const b64 = (bytes: number[]) => Buffer.from(bytes).toString("base64");
const frame = (value: bigint, extra: number[] = []) => [...DISCRIMINATOR, ...u64(value), ...extra];
const dataLine = (bytes: number[]) => `Program data: ${b64(bytes)}`;
const invoke = (program: string, depth: number) => `Program ${program} invoke [${depth}]`;
const success = (program: string) => `Program ${program} success`;
const values = (events: any[]) => events.map((event) => event.value);

describe("logsWrittenBy", () => {
  it("keeps the lines the program itself wrote", () => {
    const line = dataLine(frame(5n));
    assert.deepEqual(logsWrittenBy(PROGRAM, [invoke(PROGRAM, 1), line, success(PROGRAM)]), [line]);
  });

  it("drops a line another program wrote, inside a CPI", () => {
    const logs = [
      invoke(PROGRAM, 1),
      invoke(OTHER, 2),
      dataLine(frame(5n)),
      success(OTHER),
      success(PROGRAM),
    ];
    assert.deepEqual(logsWrittenBy(PROGRAM, logs), []);
  });

  it("gives a line back to the caller once the CPI returns, or fails", () => {
    const returned = [invoke(PROGRAM, 1), invoke(OTHER, 2), success(OTHER), dataLine(frame(6n))];
    assert.equal(logsWrittenBy(PROGRAM, returned).length, 1);
    const failed = [
      invoke(PROGRAM, 1),
      invoke(OTHER, 2),
      `Program ${OTHER} failed: custom program error: 0x1`,
      dataLine(frame(7n)),
    ];
    assert.equal(logsWrittenBy(PROGRAM, failed).length, 1);
  });

  it("cannot be fooled by a program log message shaped like a bracket", () => {
    const logs = [
      invoke(PROGRAM, 1),
      invoke(OTHER, 2),
      "Program log: success",
      `Program log: Program ${OTHER} success`,
      `Program log: Program ${PROGRAM} invoke [3]`,
      dataLine(frame(8n)),
      success(OTHER),
      success(PROGRAM),
    ];
    assert.deepEqual(logsWrittenBy(PROGRAM, logs), []);
  });
});

describe("log events", () => {
  const parse = (logs: string[]) => parseEventsFromLogs(idl, "Counter", logs);

  it("decodes an event the program logged itself", () => {
    const logs = [invoke(PROGRAM, 1), dataLine(frame(5n)), success(PROGRAM)];
    assert.deepEqual(values(parse(logs)), [5n]);
  });

  it("ignores an event line another program wrote", () => {
    const logs = [invoke(PROGRAM, 1), invoke(OTHER, 2), dataLine(frame(5n)), success(OTHER)];
    assert.deepEqual(parse(logs), []);
  });

  it("rejects a line with our discriminator and several data fields", () => {
    const line = `Program data: ${b64(DISCRIMINATOR)} ${b64(u64(5n))}`;
    assert.throws(() => parse([invoke(PROGRAM, 1), line]), /one data field/);
  });

  it("skips a several-field line of another discriminator", () => {
    const line = `Program data: ${b64([1, 1])} ${b64(u64(5n))}`;
    assert.deepEqual(parse([invoke(PROGRAM, 1), line]), []);
  });

  it("rejects bytes left after the event's fields, and a short payload", () => {
    assert.throws(
      () => parse([invoke(PROGRAM, 1), dataLine(frame(5n, [0]))]),
      /1 unexpected byte/,
    );
    assert.throws(() => parse([invoke(PROGRAM, 1), dataLine(frame(5n).slice(0, -1))]));
  });
});

describe("self-CPI events", () => {
  const call = (data: number[]): NaclacInnerInstruction => ({
    outerIndex: 0,
    stackHeight: 2,
    programId: PROGRAM,
    accounts: [AUTHORITY],
    data: Uint8Array.from(data),
  });
  const parse = (data: number[]) =>
    parseEventsFromInnerInstructions(idl, "Counter", [call(data)], AUTHORITY);

  it("decodes an exact payload", () => {
    assert.deepEqual(values(parse([...TAG, ...frame(5n)])), [5n]);
  });

  it("rejects bytes left after the event's fields", () => {
    assert.throws(() => parse([...TAG, ...frame(5n, [0])]), /1 unexpected byte/);
  });
});

describe("live listeners", () => {
  const eventDef = idl.events![0] as any;
  const discriminator = Uint8Array.from(DISCRIMINATOR);

  it("reports a malformed line from the program and keeps decoding the rest", () => {
    const logs = [
      invoke(PROGRAM, 1),
      dataLine(frame(1n, [0])),
      dataLine(frame(2n)),
      success(PROGRAM),
    ];
    const reported: unknown[][] = [];
    const original = console.error;
    console.error = (...args: unknown[]) => {
      reported.push(args);
    };
    let decoded: any[];
    try {
      decoded = decodeLiveEventLogs(PROGRAM, "Counter", eventDef, discriminator, logs);
    } finally {
      console.error = original;
    }
    assert.deepEqual(values(decoded), [2n]);
    assert.equal(reported.length, 1);
  });

  it("ignores lines another program wrote", () => {
    const logs = [invoke(PROGRAM, 1), invoke(OTHER, 2), dataLine(frame(3n)), success(OTHER)];
    assert.deepEqual(decodeLiveEventLogs(PROGRAM, "Counter", eventDef, discriminator, logs), []);
  });
});
