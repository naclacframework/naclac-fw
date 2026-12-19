import * as naclac from "@naclac-fw/client/kit";
import { AmmClient } from "../../artifacts/clients/typescript/src/generated/amm";
import assert from "assert";

function compareAddresses(a: naclac.Address, b: naclac.Address): number {
  const left = naclac.getAddressEncoder().encode(a);
  const right = naclac.getAddressEncoder().encode(b);
  for (let i = 0; i < 32; i++) {
    if (left[i] !== right[i]) return left[i] - right[i];
  }
  return 0;
}

describe("Naclac AMM Test Suite (Kit)", () => {
  let client: AmmClient;
  let payer: naclac.KeyPairSigner;
  let tokenAMint: naclac.Address;
  let tokenBMint: naclac.Address;
  let userTokenA: naclac.Address;
  let userTokenB: naclac.Address;
  let userLp: naclac.Address;
  let poolState: naclac.Address;
  let vaultA: naclac.Address;
  let vaultB: naclac.Address;
  let lpMint: naclac.Address;

  const id = 100n;
  const amountA = 2_000_000_000n;
  const amountB = 4_000_000_000n;
  const addAmountA = 500_000_000n;
  const addAmountB = 1_000_000_000n;
  const swapIn = 100_000_000n;
  const minOut = 150_000_000n;
  const removeLpAmount = 500_000_000n;

  const provider = () => client.program.provider;
  const balance = (address: naclac.Address) => provider().getTokenBalance(address);

  before(async () => {
    payer = await naclac.loadNodeWallet();
    client = new AmmClient("litesvm", payer);

    const firstSigner = await naclac.generateExtractableKeyPairSigner();
    const secondSigner = await naclac.generateExtractableKeyPairSigner();
    const first = (await naclac.createMint(provider(), firstSigner, naclac.TOKEN_PROGRAM_ID, payer.address, 6)) as naclac.Address;
    const second = (await naclac.createMint(provider(), secondSigner, naclac.TOKEN_PROGRAM_ID, payer.address, 6)) as naclac.Address;
    [tokenAMint, tokenBMint] = compareAddresses(first, second) < 0 ? [first, second] : [second, first];

    userTokenA = (await naclac.createAta(provider(), tokenAMint, payer.address, naclac.TOKEN_PROGRAM_ID)) as naclac.Address;
    userTokenB = (await naclac.createAta(provider(), tokenBMint, payer.address, naclac.TOKEN_PROGRAM_ID)) as naclac.Address;
    await naclac.mintTo(provider(), tokenAMint, payer.address, 10_000_000_000n, naclac.TOKEN_PROGRAM_ID);
    await naclac.mintTo(provider(), tokenBMint, payer.address, 10_000_000_000n, naclac.TOKEN_PROGRAM_ID);

    [poolState] = await client.getPoolStatePda({ tokenAMint, tokenBMint, id });
    [vaultA] = await client.getVaultAPda({ poolState, tokenAMint });
    [vaultB] = await client.getVaultBPda({ poolState, tokenBMint });
    [lpMint] = await client.getLpMintPda({ poolState });
    [userLp] = await client.getDepositorLpPda({
      payer: payer.address,
      lpTokenProgram: naclac.TOKEN_PROGRAM_ID,
      lpMint,
    });
  });

  it("1. Initialize Pool", async () => {
    await client
      .initialize({ id, amountA, amountB })
      .accounts({
        payer: payer.address,
        tokenAMint,
        tokenBMint,
        depositorTokenA: userTokenA,
        depositorTokenB: userTokenB,
        tokenProgramA: naclac.TOKEN_PROGRAM_ID,
        tokenProgramB: naclac.TOKEN_PROGRAM_ID,
      })
      .rpc();

    assert.strictEqual(Number(await balance(vaultA)), Number(amountA) / 1_000_000);
    assert.strictEqual(Number(await balance(vaultB)), Number(amountB) / 1_000_000);

    const expectedLp = Math.floor(Math.sqrt(Number(amountA) * Number(amountB)));
    assert.strictEqual(Number(await balance(userLp)), expectedLp / 1_000_000);
  });

  it("2. Add Liquidity", async () => {
    const lpBefore = Number(await balance(userLp));

    await client
      .addLiquidity({ maxAmountA: addAmountA, maxAmountB: addAmountB, minLp: 1n })
      .accounts({
        user: payer.address,
        poolState,
        tokenAMint,
        tokenBMint,
        vaultA,
        vaultB,
        lpMint,
        userTokenA,
        userTokenB,
        userLp,
        tokenProgramA: naclac.TOKEN_PROGRAM_ID,
        tokenProgramB: naclac.TOKEN_PROGRAM_ID,
      })
      .rpc();

    assert.strictEqual(Number(await balance(vaultA)), Number(amountA + addAmountA) / 1_000_000);
    assert.ok(Number(await balance(userLp)) > lpBefore);
  });

  it("3. Execute Swap", async () => {
    await client
      .swap({ amountIn: swapIn, minimumAmountOut: minOut })
      .accounts({
        user: payer.address,
        poolState,
        tokenAMint,
        tokenBMint,
        poolSourceVault: vaultA,
        poolDestinationVault: vaultB,
        userSourceToken: userTokenA,
        userDestinationToken: userTokenB,
        tokenProgramA: naclac.TOKEN_PROGRAM_ID,
        tokenProgramB: naclac.TOKEN_PROGRAM_ID,
      })
      .rpc();

    assert.strictEqual(
      Number(await balance(vaultA)),
      Number(amountA + addAmountA + swapIn) / 1_000_000,
    );
  });

  it("4. Remove Liquidity", async () => {
    const lpBefore = Number(await balance(userLp));

    await client
      .removeLiquidity({ lpAmount: removeLpAmount, minAmountA: 1n, minAmountB: 1n })
      .accounts({
        user: payer.address,
        poolState,
        tokenAMint,
        tokenBMint,
        vaultA,
        vaultB,
        lpMint,
        userTokenA,
        userTokenB,
        userLp,
        tokenProgramA: naclac.TOKEN_PROGRAM_ID,
        tokenProgramB: naclac.TOKEN_PROGRAM_ID,
      })
      .rpc();

    const lpAfter = Number(await balance(userLp));
    assert.ok(Math.abs(lpAfter - (lpBefore - Number(removeLpAmount) / 1_000_000)) < 1e-6);
  });
});
