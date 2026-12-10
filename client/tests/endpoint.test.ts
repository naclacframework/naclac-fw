/**
 * @naclac/client — a custom RPC URL is used as given. Only the `localnet`
 * moniker means the default local validator; a local URL with another port
 * (for example a local rollup on 7799) must reach that port.
 */

import { strict as assert } from "assert";

import { createProvider } from "../src/legacy/setup";
import { websocketUrlFor } from "../src/utils/endpoint";

describe("websocketUrlFor", () => {
  it("swaps only the scheme of a remote URL and keeps its query", () => {
    assert.equal(
      websocketUrlFor("https://devnet-tee.magicblock.app?token=abc"),
      "wss://devnet-tee.magicblock.app?token=abc",
    );
    assert.equal(websocketUrlFor("http://rpc.example.com:8899"), "ws://rpc.example.com:8899");
  });

  it("moves an explicit local port up by one, as local validators serve pubsub", () => {
    assert.equal(websocketUrlFor("http://localhost:7799"), "ws://localhost:7800/");
    assert.equal(websocketUrlFor("http://127.0.0.1:8899"), "ws://127.0.0.1:8900/");
  });

  it("leaves a local URL without a port alone", () => {
    assert.equal(websocketUrlFor("http://localhost"), "ws://localhost");
  });
});

describe("legacy createProvider endpoints", () => {
  it("uses a local URL exactly as given", () => {
    assert.equal(createProvider("http://localhost:7799").connection.rpcEndpoint, "http://localhost:7799");
    assert.equal(createProvider("http://127.0.0.1:9000").connection.rpcEndpoint, "http://127.0.0.1:9000");
  });

  it("maps only the localnet moniker to the default local validator", () => {
    assert.equal(createProvider("localnet").connection.rpcEndpoint, "http://127.0.0.1:8899");
  });
});
