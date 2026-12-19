import * as naclac from "@naclac-fw/client/legacy";
import { TokenCreatorClient } from "../../artifacts/clients/typescript/src/generated/token_creator/client-legacy";
import { AmmClient } from "../../artifacts/clients/typescript/src/generated/amm/client-legacy";
import assert from "assert";

describe("Naclac TokenCreator Test Suite (Legacy)", () => {
  let creatorClient: TokenCreatorClient;
  let ammClient: AmmClient;
  let payer: naclac.Keypair;
  let quoteMint: naclac.PublicKey;
  let payerQuoteAccount: naclac.PublicKey;

  const tokenProgramId = new naclac.PublicKey(naclac.TOKEN_PROGRAM_ID);

  const launch = {
    id: BigInt(Math.floor(Math.random() * 100000000) + 1),
    decimals: 6,
    amountTokenPool: 1_000_000_000n,
    amountTokenLauncher: 500_000_000n,
    amountQuote: 2_000_000_000n,
  };

  before(async () => {
    payer = await naclac.loadNodeWallet();
    creatorClient = new TokenCreatorClient("litesvm", payer);
    ammClient = new AmmClient("litesvm", payer);

    const quoteMintKeypair = await naclac.Keypair.generate();
    quoteMint = (await naclac.createMint(creatorClient.program.provider, quoteMintKeypair, tokenProgramId, payer.publicKey, 6)) as naclac.PublicKey;
    payerQuoteAccount = (await naclac.createAta(creatorClient.program.provider, quoteMint, payer.publicKey, tokenProgramId)) as naclac.PublicKey;
    await naclac.mintTo(creatorClient.program.provider, quoteMint, payer.publicKey, 10_000_000_000n, tokenProgramId);
  });

  it("1. Launch a token with a pool and locked liquidity", async () => {
    const [mint] = await creatorClient.getMintPda({ payer: payer.publicKey, args: launch });
    const [launchRecord] = await creatorClient.getLaunchRecordPda({ payer: payer.publicKey, args: launch });

    const [tokenAMint, tokenBMint] =
      Buffer.compare(mint.toBuffer(), quoteMint.toBuffer()) < 0 ? [mint, quoteMint] : [quoteMint, mint];
    const [poolState] = await ammClient.getPoolStatePda({ tokenAMint, tokenBMint, id: launch.id });
    const [poolVaultA] = await ammClient.getVaultAPda({ poolState, tokenAMint });
    const [poolVaultB] = await ammClient.getVaultBPda({ poolState, tokenBMint });
    const [poolLpMint] = await ammClient.getLpMintPda({ poolState });
    const [payerLp] = await ammClient.getDepositorLpPda({
      payer: payer.publicKey,
      lpTokenProgram: tokenProgramId,
      lpMint: poolLpMint,
    });

    await creatorClient
      .launchToken({ args: launch })
      .accounts({
        payer: payer.publicKey,
        quoteMint,
        payerQuoteAccount,
        poolState,
        poolVaultA,
        poolVaultB,
        poolLpMint,
        payerLp,
        quoteTokenProgram: tokenProgramId,
        ammProgram: ammClient.programId,
      })
      .rpc();

    const record = (await creatorClient.fetchLaunchRecord(launchRecord)) as any;
    assert.strictEqual(record.creator, payer.publicKey.toBase58());
    assert.strictEqual(record.mint, mint.toBase58());
    assert.strictEqual(Number(record.amountToken), Number(launch.amountTokenPool));
    assert.strictEqual(Number(record.amountQuote), Number(launch.amountQuote));
  });
});
