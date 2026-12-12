/**
 * @naclac/client — the accounts of a `Remaining` list. The IDL entry carries the
 * most accounts the program takes; a bare address is writable and not a signer;
 * an object sets either flag; the entry's own `writable` and `signer` apply to
 * every account of the list.
 */

import { strict as assert } from "assert";
import { Keypair } from "@solana/web3.js";
import { AccountRole, generateKeyPairSigner } from "@solana/kit";

import { LegacyMethodsBuilder } from "../src/legacy";
import { MethodsBuilder } from "../src/kit/methods";
import type { NaclacIdl } from "../src/idl";

const PROGRAM_ID = "Fg6PaFpoGXkYsidMpWTK6W2BeZ7FEfcYkg476zPFsLnS";

const idl: NaclacIdl = {
  address: PROGRAM_ID,
  metadata: { name: "remaining_lab", version: "0.1.0", spec: "0.1.0" },
  instructions: [
    {
      name: "score",
      discriminator: [1, 26],
      accounts: [{ name: "admin", signer: true }, { name: "bets", remaining: { max: 3 } }],
      args: [],
    },
    {
      name: "settle",
      discriminator: [2, 26],
      accounts: [
        { name: "admin", signer: true },
        { name: "approvers", writable: true, signer: true, remaining: { max: 2 } },
      ],
      args: [],
    },
    {
      name: "plain",
      discriminator: [3, 26],
      accounts: [{ name: "admin", signer: true }],
      args: [],
    },
  ],
  accounts: [],
  events: [],
  errors: [],
};

const provider = {} as any;

describe("remaining accounts: kit builder", () => {
  const builder = (index = 0) =>
    new MethodsBuilder(idl, idl.instructions[index], {}, provider);

  it("keeps a bare address writable and not a signer", async () => {
    const admin = await generateKeyPairSigner();
    const bet = await generateKeyPairSigner();
    const ix = await builder().accounts({ admin: admin.address, bets: [bet.address] }).instruction();
    assert.equal(ix.accounts![1].address, bet.address);
    assert.equal(ix.accounts![1].role, AccountRole.WRITABLE);
  });

  it("marks an account read-only when asked, in the order given", async () => {
    const admin = await generateKeyPairSigner();
    const bet = await generateKeyPairSigner();
    const stake = await generateKeyPairSigner();
    const ix = await builder()
      .accounts({
        admin: admin.address,
        bets: [bet.address, { address: stake.address, isWritable: false }],
      })
      .instruction();
    assert.deepEqual(
      ix.accounts!.slice(1).map((meta) => [meta.address, meta.role]),
      [
        [bet.address, AccountRole.WRITABLE],
        [stake.address, AccountRole.READONLY],
      ],
    );
  });

  it("attaches the signer of a remaining signer account", async () => {
    const admin = await generateKeyPairSigner();
    const extra = await generateKeyPairSigner();
    const ix = await builder()
      .accounts({
        admin: admin.address,
        bets: [{ address: extra.address, isSigner: true, isWritable: false }],
      })
      .signers([extra])
      .instruction();
    assert.equal(ix.accounts![1].role, AccountRole.READONLY_SIGNER);
    assert.equal((ix.accounts![1] as any).signer, extra);
  });

  it("rejects a signer account that no signer was passed for", async () => {
    const admin = await generateKeyPairSigner();
    const extra = await generateKeyPairSigner();
    await assert.rejects(
      builder()
        .accounts({ admin: admin.address, bets: [{ address: extra.address, isSigner: true }] })
        .instruction(),
      /marked as a signer, but no signer for it was passed/,
    );
  });

  it("rejects more accounts than the program takes, naming the limit", async () => {
    const admin = await generateKeyPairSigner();
    const four = await Promise.all([1, 2, 3, 4].map(() => generateKeyPairSigner()));
    assert.throws(
      () => builder().accounts({ admin: admin.address, bets: four.map((s) => s.address) }),
      /"bets" takes at most 3 accounts, but 4 were passed/,
    );
  });

  it("applies the entry's own flags to every account of the list", async () => {
    const admin = await generateKeyPairSigner();
    const first = await generateKeyPairSigner();
    const second = await generateKeyPairSigner();
    const ix = await builder(1)
      .accounts({
        admin: admin.address,
        approvers: [
          { address: first.address, isWritable: false, isSigner: false },
          second.address,
        ],
      })
      .signers([first, second])
      .instruction();
    assert.deepEqual(
      ix.accounts!.slice(1).map((meta) => meta.role),
      [AccountRole.WRITABLE_SIGNER, AccountRole.WRITABLE_SIGNER],
    );
  });

  it("takes an array for a list and an address for one account", async () => {
    const admin = await generateKeyPairSigner();
    const bet = await generateKeyPairSigner();
    assert.throws(
      () => builder().accounts({ admin: admin.address, bets: bet.address }),
      /"bets" is a list of accounts. Pass an array/,
    );
    assert.throws(
      () => builder().accounts({ admin: [bet.address] }),
      /"admin" is one account, not a list/,
    );
  });

  it("has no remaining-accounts method at all", () => {
    assert.equal(typeof (builder(2) as any).remainingAccounts, "undefined");
  });
});

describe("remaining accounts: legacy builder", () => {
  const builder = (index = 0) =>
    new LegacyMethodsBuilder(idl, idl.instructions[index], {}, provider);

  it("keeps a bare address writable and not a signer", async () => {
    const admin = await Keypair.generate();
    const bet = await Keypair.generate();
    const ix = await builder()
      .accounts({ admin: admin.publicKey, bets: [bet.publicKey] })
      .instruction();
    assert.equal(ix.keys[1].pubkey.toString(), bet.publicKey.toString());
    assert.equal(ix.keys[1].isWritable, true);
    assert.equal(ix.keys[1].isSigner, false);
  });

  it("marks an account read-only when asked, in the order given", async () => {
    const admin = await Keypair.generate();
    const bet = await Keypair.generate();
    const stake = await Keypair.generate();
    const ix = await builder()
      .accounts({
        admin: admin.publicKey,
        bets: [bet.publicKey.toString(), { address: stake.publicKey, isWritable: false }],
      })
      .instruction();
    assert.deepEqual(
      ix.keys.slice(1).map((key) => [key.pubkey.toString(), key.isWritable, key.isSigner]),
      [
        [bet.publicKey.toString(), true, false],
        [stake.publicKey.toString(), false, false],
      ],
    );
  });

  it("rejects more accounts than the program takes, naming the limit", async () => {
    const admin = await Keypair.generate();
    const four = [1, 2, 3, 4].map(() => Keypair.generate().publicKey);
    assert.throws(
      () => builder().accounts({ admin: admin.publicKey, bets: four }),
      /"bets" takes at most 3 accounts, but 4 were passed/,
    );
  });

  it("applies the entry's own flags to every account of the list", async () => {
    const admin = await Keypair.generate();
    const first = await Keypair.generate();
    const ix = await builder(1)
      .accounts({
        admin: admin.publicKey,
        approvers: [{ address: first.publicKey, isWritable: false, isSigner: false }],
      })
      .signers([first])
      .instruction();
    assert.equal(ix.keys[1].isWritable, true);
    assert.equal(ix.keys[1].isSigner, true);
  });

  it("has no remaining-accounts method at all", () => {
    assert.equal(typeof (builder(2) as any).remainingAccounts, "undefined");
  });
});
