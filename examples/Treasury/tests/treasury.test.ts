import * as naclac from "@naclac-fw/client/kit";
import { TreasuryClient } from "../artifacts/clients/typescript/src/generated/treasury/client-kit";

describe("Naclac Treasury Test Suite (Kit)", () => {
  let client: TreasuryClient;
  let payer: naclac.KeyPairSigner;
  let treasury: naclac.Address;
  let vault: naclac.Address;
  let vaultBump: number;

  before(async () => {
    payer = await naclac.loadNodeWallet();
    client = new TreasuryClient("litesvm", payer);
    [treasury] = await client.getTreasuryPda({ admin: payer.address });
    [vault, vaultBump] = await client.getVaultPda({ treasury });
  });

  it("1. Creates a treasury with its threshold and admin", async () => {
    await client
      .createTreasury({ vaultBump, threshold: 1 })
      .accounts({ admin: payer.address, treasury, vault })
      .rpc();

    const state = await client.fetchTreasury(treasury);
    if (Number(state.data.threshold) !== 1) {
      throw new Error("The threshold was not stored");
    }
    if (state.data.admin.toString() !== payer.address.toString()) {
      throw new Error("The admin was not stored");
    }
  });

  it("2. Adds a member", async () => {
    const member = await naclac.generateExtractableKeyPairSigner();

    await client
      .addMember({ member: member.address })
      .accounts({ admin: payer.address, treasury })
      .rpc();

    const state = await client.fetchTreasury(treasury);
    if (state.data.members.length !== 1) {
      throw new Error("The member was not added");
    }
  });
});
