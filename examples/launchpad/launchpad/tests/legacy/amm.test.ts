import * as naclac from "@naclac-fw/client/legacy";
import { AmmClient } from "../../artifacts/clients/typescript/src/generated/amm/client-legacy";
import assert from "assert";

describe("Naclac AMM Test Suite (Legacy)", () => {
  let client: AmmClient;
  let payer: naclac.Keypair;
  let tokenAMint: naclac.PublicKey;
  let tokenBMint: naclac.PublicKey;
  let userTokenA: naclac.PublicKey;
  let userTokenB: naclac.PublicKey;
  let userLp: naclac.PublicKey;
  let poolState: naclac.PublicKey;
  let vaultA: naclac.PublicKey;
  let vaultB: naclac.PublicKey;
  let lpMint: naclac.PublicKey;

  const id = 100n;
  const amountA = 2_000_000_000n;
  const amountB = 4_000_000_000n;
  const addAmountA = 500_000_000n;
  const addAmountB = 1_000_000_000n;
  const swapIn = 100_000_000n;
  const minOut = 150_000_000n;
  const removeLpAmount = 500_000_000n;

  const tokenProgramId = new naclac.PublicKey(naclac.TOKEN_PROGRAM_ID);

  const provider = () => client.program.provider;
  const balance = (address: naclac.PublicKey) => provider().getTokenBalance(address);

  before(async () => {
    payer = await naclac.loadNodeWallet();
    client = new AmmClient("litesvm", payer);

    const firstKeypair = await naclac.Keypair.generate();
    const secondKeypair = await naclac.Keypair.generate();
    const first = new naclac.PublicKey(await naclac.createMint(provider(), firstKeypair, tokenProgramId, payer.publicKey, 6));
    const second = new naclac.PublicKey(await naclac.createMint(provider(), secondKeypair, tokenProgramId, payer.publicKey, 6));
    [tokenAMint, tokenBMint] =
      Buffer.compare(first.toBuffer(), second.toBuffer()) < 0 ? [first, second] : [second, first];

    userTokenA = new naclac.PublicKey(await naclac.createAta(provider(), tokenAMint, payer.publicKey, tokenProgramId));
    userTokenB = new naclac.PublicKey(await naclac.createAta(provider(), tokenBMint, payer.publicKey, tokenProgramId));
    await naclac.mintTo(provider(), tokenAMint, payer.publicKey, 10_000_000_000n, tokenProgramId);
    await naclac.mintTo(provider(), tokenBMint, payer.publicKey, 10_000_000_000n, tokenProgramId);

    poolState = new naclac.PublicKey((await client.getPoolStatePda({ tokenAMint, tokenBMint, id }))[0]);
    vaultA = new naclac.PublicKey((await client.getVaultAPda({ poolState, tokenAMint }))[0]);
    vaultB = new naclac.PublicKey((await client.getVaultBPda({ poolState, tokenBMint }))[0]);
    lpMint = new naclac.PublicKey((await client.getLpMintPda({ poolState }))[0]);
    userLp = new naclac.PublicKey(
      (
        await client.getDepositorLpPda({
          payer: payer.publicKey,
          lpTokenProgram: tokenProgramId,
          lpMint,
        })
      )[0],
    );
  });

  it("1. Initialize Pool", async () => {
    await client
      .initialize({ id, amountA, amountB })
      .accounts({
        payer: payer.publicKey,
        tokenAMint,
        tokenBMint,
        depositorTokenA: userTokenA,
        depositorTokenB: userTokenB,
        tokenProgramA: tokenProgramId,
        tokenProgramB: tokenProgramId,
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
        user: payer.publicKey,
        poolState,
        tokenAMint,
        tokenBMint,
        vaultA,
        vaultB,
        lpMint,
        userTokenA,
        userTokenB,
        userLp,
        tokenProgramA: tokenProgramId,
        tokenProgramB: tokenProgramId,
      })
      .rpc();

    assert.strictEqual(Number(await balance(vaultA)), Number(amountA + addAmountA) / 1_000_000);
    assert.ok(Number(await balance(userLp)) > lpBefore);
  });

  it("3. Execute Swap", async () => {
    await client
      .swap({ amountIn: swapIn, minimumAmountOut: minOut })
      .accounts({
        user: payer.publicKey,
        poolState,
        tokenAMint,
        tokenBMint,
        poolSourceVault: vaultA,
        poolDestinationVault: vaultB,
        userSourceToken: userTokenA,
        userDestinationToken: userTokenB,
        tokenProgramA: tokenProgramId,
        tokenProgramB: tokenProgramId,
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
        user: payer.publicKey,
        poolState,
        tokenAMint,
        tokenBMint,
        vaultA,
        vaultB,
        lpMint,
        userTokenA,
        userTokenB,
        userLp,
        tokenProgramA: tokenProgramId,
        tokenProgramB: tokenProgramId,
      })
      .rpc();

    const lpAfter = Number(await balance(userLp));
    assert.ok(Math.abs(lpAfter - (lpBefore - Number(removeLpAmount) / 1_000_000)) < 1e-6);
  });
});
