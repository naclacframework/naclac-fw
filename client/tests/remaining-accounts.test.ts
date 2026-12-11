/**
 * @naclac/client — accounts passed after the declared ones. A bare address is
 * writable and not a signer; an object sets either flag, so a program can take
 * read-only (for example undelegated) or signing accounts there.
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
  const builder = () => new MethodsBuilder(idl, idl.instructions[0], {}, provider);

  it("keeps a bare address writable and not a signer", async () => {
    const admin = await generateKeyPairSigner();
    const bet = await generateKeyPairSigner();
    const ix = await builder()
      .accounts({ admin: admin.address })
      .remainingAccounts([bet.address])
      .instruction();
    assert.equal(ix.accounts![1].address, bet.address);
    assert.equal(ix.accounts![1].role, AccountRole.WRITABLE);
  });

  it("marks an account read-only when asked, in the order given", async () => {
    const admin = await generateKeyPairSigner();
    const bet = await generateKeyPairSigner();
    const stake = await generateKeyPairSigner();
    const ix = await builder()
      .accounts({ admin: admin.address })
      .remainingAccounts([bet.address, { address: stake.address, isWritable: false }])
      .instruction();
    assert.deepEqual(
      ix.accounts!.slice(1).map((meta) => [meta.address, meta.role]),
      [
        [bet.address, AccountRole.WRITABLE],
        [stake.address, AccountRole.READONLY],
      ],
    );
  });

  it("defaults an object entry to writable", async () => {
    const admin = await generateKeyPairSigner();
    const bet = await generateKeyPairSigner();
    const ix = await builder()
      .accounts({ admin: admin.address })
      .remainingAccounts([{ address: bet.address }])
      .instruction();
    assert.equal(ix.accounts![1].role, AccountRole.WRITABLE);
  });

  it("attaches the signer of a remaining signer account", async () => {
    const admin = await generateKeyPairSigner();
    const extra = await generateKeyPairSigner();
    const ix = await builder()
      .accounts({ admin: admin.address })
      .signers([extra])
      .remainingAccounts([{ address: extra.address, isSigner: true, isWritable: false }])
      .instruction();
    assert.equal(ix.accounts![1].role, AccountRole.READONLY_SIGNER);
    assert.equal((ix.accounts![1] as any).signer, extra);
  });

  it("rejects a signer account that no signer was passed for", async () => {
    const admin = await generateKeyPairSigner();
    const extra = await generateKeyPairSigner();
    await assert.rejects(
      builder()
        .accounts({ admin: admin.address })
        .remainingAccounts([{ address: extra.address, isSigner: true }])
        .instruction(),
      /marked as a signer, but no signer for it was passed/,
    );
  });
});

describe("remaining accounts: legacy builder", () => {
  const builder = () => new LegacyMethodsBuilder(idl, idl.instructions[0], {}, provider);

  it("keeps a bare address writable and not a signer", async () => {
    const admin = await Keypair.generate();
    const bet = await Keypair.generate();
    const ix = await builder()
      .accounts({ admin: admin.publicKey })
      .remainingAccounts([bet.publicKey])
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
      .accounts({ admin: admin.publicKey })
      .remainingAccounts([bet.publicKey.toString(), { address: stake.publicKey, isWritable: false }])
      .instruction();
    assert.deepEqual(
      ix.keys.slice(1).map((key) => [key.pubkey.toString(), key.isWritable, key.isSigner]),
      [
        [bet.publicKey.toString(), true, false],
        [stake.publicKey.toString(), false, false],
      ],
    );
  });

  it("flags a remaining signer account when its signer was passed", async () => {
    const admin = await Keypair.generate();
    const extra = await Keypair.generate();
    const ix = await builder()
      .accounts({ admin: admin.publicKey })
      .signers([extra])
      .remainingAccounts([{ address: extra.publicKey, isSigner: true, isWritable: false }])
      .instruction();
    assert.equal(ix.keys[1].isSigner, true);
    assert.equal(ix.keys[1].isWritable, false);
  });

  it("rejects a signer account that no signer was passed for", async () => {
    const admin = await Keypair.generate();
    const extra = await Keypair.generate();
    await assert.rejects(
      builder()
        .accounts({ admin: admin.publicKey })
        .remainingAccounts([{ address: extra.publicKey, isSigner: true }])
        .instruction(),
      /marked as a signer, but no signer for it was passed/,
    );
  });
});
