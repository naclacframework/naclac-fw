/**
 * @naclac/client — `sendTo`, the path to a rollup or other custom RPC URL. A
 * failure, whether returned when sending or found while confirming, names the
 * program error and carries the transaction's logs.
 */

import { strict as assert } from "assert";

import { translateRpcError } from "../src/utils/rpc";
import { sendToRemote } from "../src/utils/remote";

const IDL_ERRORS = [{ code: 6001, name: "Unauthorized", msg: "Unauthorized admin action." }];
const translate = (error: Error): never => translateRpcError(error, IDL_ERRORS, []);

type Request = { method: string; params: any[] };

describe("sendTo", () => {
  const realFetch = globalThis.fetch;
  let requests: Request[];

  function respondWith(handler: (request: Request) => unknown) {
    requests = [];
    globalThis.fetch = (async (_url: unknown, init: { body: string }) => {
      const request = JSON.parse(init.body) as Request;
      requests.push(request);
      return { json: async () => handler(request) };
    }) as unknown as typeof fetch;
  }

  afterEach(() => {
    globalThis.fetch = realFetch;
  });

  it("returns the signature and skips preflight unless told not to", async () => {
    respondWith(() => ({ result: "sig" }));
    assert.equal(await sendToRemote("http://rollup", "tx", {}, translate), "sig");
    assert.equal(requests[0].params[1].skipPreflight, true);

    await sendToRemote("http://rollup", "tx", { skipPreflight: false }, translate);
    assert.equal(requests[1].params[1].skipPreflight, false);
  });

  it("names the program error of a failure returned when sending", async () => {
    respondWith(() => ({
      error: {
        message: "failed",
        data: { err: { InstructionError: [0, { Custom: 6001 }] }, logs: ["Program log: no"] },
      },
    }));
    await assert.rejects(
      sendToRemote("http://rollup", "tx", {}, translate),
      /Program error "Unauthorized" \(code 6001\)/,
    );
  });

  it("names the program error of a failure found while confirming", async () => {
    respondWith((request) =>
      request.method === "sendTransaction"
        ? { result: "sig" }
        : request.method === "getSignatureStatuses"
          ? { result: { value: [{ err: { InstructionError: [0, { Custom: 6001 }] } }] } }
          : { result: { meta: { logMessages: ["Program log: no"] } } },
    );
    await assert.rejects(
      sendToRemote("http://rollup", "tx", { confirm: true }, translate),
      /Program error "Unauthorized" \(code 6001\)/,
    );
  });

  it("shows the logs of a failure that matches no program error", async () => {
    respondWith((request) =>
      request.method === "sendTransaction"
        ? { result: "sig" }
        : request.method === "getSignatureStatuses"
          ? { result: { value: [{ err: { InstructionError: [0, "InvalidArgument"] } }] } }
          : { result: { meta: { logMessages: ["Program log: bad argument"] } } },
    );
    await assert.rejects(
      sendToRemote("http://rollup", "tx", { confirm: true }, translate),
      /InvalidArgument[\s\S]*Logs:\nProgram log: bad argument/,
    );
  });

  it("returns once the transaction is confirmed", async () => {
    respondWith((request) =>
      request.method === "sendTransaction"
        ? { result: "sig" }
        : { result: { value: [{ confirmationStatus: "confirmed" }] } },
    );
    assert.equal(await sendToRemote("http://rollup", "tx", { confirm: true }, translate), "sig");
  });

  it("fails when the transaction is never confirmed in time", async () => {
    respondWith((request) =>
      request.method === "sendTransaction" ? { result: "sig" } : { result: { value: [null] } },
    );
    await assert.rejects(
      sendToRemote("http://rollup", "tx", { confirm: true, timeoutMs: 1500 }, translate),
      /confirmation timed out after 1500ms/,
    );
  });
});
