import * as naclac from "@naclac-fw/client/kit";
import { TokenCreatorClient } from "../../artifacts/clients/typescript/src/generated/token_creator";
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

describe("Naclac TokenCreator Test Suite (Kit)", () => {
  let creatorClient: TokenCreatorClient;
  let ammClient: AmmClient;
  let payer: naclac.KeyPairSigner;
  let quoteMint: naclac.Address;
  let payerQuoteAccount: naclac.Address;

  const launch = {
    id: BigInt(Math.floor(Math.random() * 100000000) + 1),
    decimals: 6,
    name: "Naclac Launch",
    symbol: "LAUNCH",
    uri: "https://example.invalid/launch.json",
    amountTokenPool: 1_000_000_000n,
    amountTokenLauncher: 500_000_000n,
    amountQuote: 2_000_000_000n,
  };

  before(async () => {
    payer = await naclac.loadNodeWallet();
    creatorClient = new TokenCreatorClient("litesvm", payer);
    ammClient = new AmmClient("litesvm", payer);

    const quoteMintSigner = await naclac.generateExtractableKeyPairSigner();
    quoteMint = (await naclac.createMint(creatorClient.program.provider, quoteMintSigner, naclac.TOKEN_PROGRAM_ID, payer.address, 6)) as naclac.Address;
    payerQuoteAccount = (await naclac.createAta(creatorClient.program.provider, quoteMint, payer.address, naclac.TOKEN_PROGRAM_ID)) as naclac.Address;
    await naclac.mintTo(creatorClient.program.provider, quoteMint, payer.address, 10_000_000_000n, naclac.TOKEN_PROGRAM_ID);
  });

  it("1. Launch a token with a pool and locked liquidity", async () => {
    const [mint] = await creatorClient.getMintPda({ payer: payer.address, args: launch });
    const [launchRecord] = await creatorClient.getLaunchRecordPda({ payer: payer.address, args: launch });

    const [tokenAMint, tokenBMint] =
      compareAddresses(mint, quoteMint) < 0 ? [mint, quoteMint] : [quoteMint, mint];
    const [poolState] = await ammClient.getPoolStatePda({ tokenAMint, tokenBMint, id: launch.id });
    const [poolVaultA] = await ammClient.getVaultAPda({ poolState, tokenAMint });
    const [poolVaultB] = await ammClient.getVaultBPda({ poolState, tokenBMint });
    const [poolLpMint] = await ammClient.getLpMintPda({ poolState });
    const [payerLp] = await ammClient.getDepositorLpPda({
      payer: payer.address,
      lpTokenProgram: naclac.TOKEN_PROGRAM_ID,
      lpMint: poolLpMint,
    });

    const [payerTokenAccount] = await naclac.getAssociatedTokenAddress(
      mint,
      payer.address,
      naclac.TOKEN_2022_PROGRAM_ID,
    );

    await creatorClient
      .launchToken({ args: launch })
      .accounts({
        payer: payer.address,
        quoteMint,
        payerTokenAccount,
        payerQuoteAccount,
        poolState,
        poolVaultA,
        poolVaultB,
        poolLpMint,
        payerLp,
        quoteTokenProgram: naclac.TOKEN_PROGRAM_ID,
        ammProgram: ammClient.programId,
      })
      .rpc();

    const record = await creatorClient.fetchLaunchRecord(launchRecord);
    assert.strictEqual(record.data.creator, payer.address);
    assert.strictEqual(record.data.mint, mint);
    assert.strictEqual(Number(record.data.amountToken), Number(launch.amountTokenPool));
    assert.strictEqual(Number(record.data.amountQuote), Number(launch.amountQuote));
  });
});
