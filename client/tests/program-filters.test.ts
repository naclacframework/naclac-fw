/**
 * @naclac/client: the litesvm providers apply the same `getProgramAccounts`
 * filters (`dataSize`, `memcmp`) as an RPC node, and refuse any other filter
 * instead of ignoring it.
 */

import { strict as assert } from "assert";
import { getBase58Codec } from "@solana/codecs";
import { filterProgramAccounts } from "../src/utils/program-filters";

const accounts = [
  { name: "vault", data: new Uint8Array([1, 2, 3, 4, 9, 9]) },
  { name: "user", data: new Uint8Array([5, 6, 7, 8, 9, 9, 9, 9]) },
  { name: "short", data: new Uint8Array([1, 2]) },
];

const memcmp = (offset: number, bytes: number[]) => ({
  memcmp: { offset, bytes: getBase58Codec().decode(new Uint8Array(bytes)) },
});

describe("filterProgramAccounts", () => {
  it("returns every account when there is no filter", () => {
    assert.equal(filterProgramAccounts(accounts, undefined).length, 3);
    assert.equal(filterProgramAccounts(accounts, []).length, 3);
  });

  it("keeps the accounts whose data starts with the memcmp bytes", () => {
    const found = filterProgramAccounts(accounts, [memcmp(0, [1, 2, 3, 4])]);
    assert.deepEqual(found.map((a) => a.name), ["vault"]);
  });

  it("compares at the given offset and never reads past the end of the data", () => {
    assert.deepEqual(
      filterProgramAccounts(accounts, [memcmp(4, [9, 9])]).map((a) => a.name),
      ["vault", "user"],
    );
    assert.deepEqual(filterProgramAccounts(accounts, [memcmp(1, [2, 3, 4, 5])]), []);
  });

  it("keeps the accounts of the exact size for a dataSize filter", () => {
    assert.deepEqual(
      filterProgramAccounts(accounts, [{ dataSize: 8 }]).map((a) => a.name),
      ["user"],
    );
  });

  it("requires every filter to match", () => {
    const found = filterProgramAccounts(accounts, [memcmp(0, [1, 2]), { dataSize: 6 }]);
    assert.deepEqual(found.map((a) => a.name), ["vault"]);
  });

  it("refuses a filter it cannot apply", () => {
    assert.throws(
      () => filterProgramAccounts(accounts, [{ tokenAccountState: true }]),
      /not supported on litesvm/,
    );
    assert.throws(
      () => filterProgramAccounts(accounts, [{ memcmp: { offset: 0, bytes: "AA==", encoding: "hex" } }]),
      /not supported on litesvm/,
    );
  });
});
