// End-to-end lifecycle of a swiv_privacy pool through the generated Kit client on litesvm.

import * as naclac from "@naclac-fw/client/kit";
import { SwivPrivacyClient } from "../artifacts/clients/typescript/src/generated/swiv_privacy/client-kit";

const START = 1_700_000_000;
const END = START + 200;
const SETTLE_WAIT = 60;
const USER_TOKENS = 10_000n;
const FEE_BPS = 500n;

const UNAUTHORIZED = 6001;
const WEIGHTS_INCOMPLETE = 6019;
const BET_NOT_DELEGATED = 6029;
const BET_NOT_PLACED = 6030;

interface Bettor {
  signer: naclac.KeyPairSigner;
  tokens: naclac.Address;
  bet: naclac.Address;
  stake: naclac.Address;
}

function expectEqual(actual: unknown, expected: unknown, what: string) {
  if (actual !== expected) {
    throw new Error(`${what}: expected ${String(expected)}, got ${String(actual)}`);
  }
}

function describeError(error: unknown): string {
  if (error instanceof Error) {
    const cause = (error as { cause?: unknown }).cause;
    return cause === undefined ? error.message : `${error.message}\n${describeError(cause)}`;
  }
  return String(error);
}

describe("Naclac SwivPrivacy Test Suite (Kit)", () => {
  let client: SwivPrivacyClient;
  let payer: naclac.KeyPairSigner;
  let mint: naclac.Address;
  let treasuryWallet: naclac.KeyPairSigner;
  let treasuryTokens: naclac.Address;
  let protocol: naclac.Address;
  let pool: naclac.Address;
  let poolVault: naclac.Address;
  let alice: Bettor;
  let bob: Bettor;

  const provider = () => client.program.provider;

  function litesvm() {
    const svm = provider().litesvm;
    if (!svm) throw new Error("This suite needs a litesvm-backed provider to control the clock.");
    return svm;
  }

  function setClock(unixTimestamp: number) {
    litesvm().setClockUnixTimestamp(unixTimestamp);
  }

  async function send(builder: { rpc(): Promise<unknown> }) {
    litesvm().expireBlockhash();
    return builder.rpc();
  }

  async function expectProgramError(action: Promise<unknown>, code: number) {
    const entry = client.errors[code as keyof typeof client.errors];
    try {
      await action;
    } catch (error) {
      const text = describeError(error);
      const matches = [
        `0x${code.toString(16)}`,
        `Custom(${code})`,
        `"Custom":${code}`,
        `custom program error: ${code}`,
        entry.message,
      ].some((needle) => text.includes(needle));
      if (!matches) {
        throw new Error(`Expected program error ${code} (${entry.name}), got: ${text}`);
      }
      return;
    }
    throw new Error(`Expected program error ${code} (${entry.name}), but the call succeeded`);
  }

  function markDelegated(bet: naclac.Address) {
    const info = litesvm().getAccountInfo(bet);
    if (!info) throw new Error(`Bet ${bet} does not exist`);
    const data = Buffer.from(info.data);
    const statusIndex = data.length - 2;
    expectEqual(data[statusIndex], 0, "bet status before delegation");
    data[statusIndex] = 1;
    litesvm().setAccount(bet, data, info.owner, info.lamports);
  }

  async function tokenBalance(tokens: naclac.Address) {
    const result = await provider().rpc.getTokenAccountBalance(naclac.address(tokens)).send();
    return BigInt(result.value.amount);
  }

  async function expectClosed(address: string, what: string) {
    const info = await provider().rpc.getAccountInfo(naclac.address(address)).send();
    if (info.value !== null) throw new Error(`${what} should have been closed`);
  }

  async function newBettor(): Promise<Bettor> {
    const signer = await naclac.generateKeyPairSigner();
    await naclac.transferSol(provider(), signer.address, 1_000_000_000n);
    const tokens = (await naclac.createAta(
      provider(),
      mint,
      signer.address,
      naclac.TOKEN_PROGRAM_ID
    )) as naclac.Address;
    await naclac.mintTo(provider(), mint, signer.address, USER_TOKENS, naclac.TOKEN_PROGRAM_ID);
    const [bet] = await client.getBetPda({ pool, user: signer.address });
    const [stake] = await client.getStakePda({ pool, user: signer.address });
    return { signer, tokens, bet, stake };
  }

  before(async () => {
    payer = await naclac.loadNodeWallet();
    client = new SwivPrivacyClient("litesvm", payer);
    setClock(START);

    [protocol] = await client.getProtocolPda({});
    [pool] = await client.getCreatePoolPoolPda({
      createdBy: payer.address,
      protocolTotalPools: 0n,
    });
    [poolVault] = await client.getPoolVaultPda({ pool });

    const mintSigner = await naclac.generateKeyPairSigner();
    mint = (await naclac.createMint(
      provider(),
      mintSigner,
      naclac.TOKEN_PROGRAM_ID,
      payer.address,
      0
    )) as naclac.Address;

    treasuryWallet = await naclac.generateKeyPairSigner();
    treasuryTokens = (await naclac.createAta(
      provider(),
      mint,
      treasuryWallet.address,
      naclac.TOKEN_PROGRAM_ID
    )) as naclac.Address;

    alice = await newBettor();
    bob = await newBettor();
  });

  it("1. Initializes the protocol", async () => {
    await send(
      client.initializeProtocol({ protocolFeeBps: FEE_BPS }).accounts({
        protocol,
        admin: payer.address,
        treasuryWallet: treasuryWallet.address,
        systemProgram: naclac.SYSTEM_PROGRAM_ID,
      })
    ).catch(naclac.logError);

    const state = (await client.fetchProtocol(protocol)).data;
    expectEqual(String(state.admin), payer.address, "protocol admin");
    expectEqual(String(state.treasuryWallet), treasuryWallet.address, "treasury wallet");
    expectEqual(BigInt(state.protocolFeeBps), FEE_BPS, "protocol fee");
    expectEqual(BigInt(state.batchSettleWaitDuration), BigInt(SETTLE_WAIT), "settle wait");
    expectEqual(BigInt(state.totalPools), 0n, "total pools");
  });

  it("2. Creates a pool with its vault", async () => {
    await send(
      client
        .createPool({
          args: {
            title: "BTC above 100k",
            startTime: START,
            endTime: END,
            maxAccuracyBuffer: 0,
            convictionBonusBps: 0,
            validator: (await naclac.generateKeyPairSigner()).address,
          },
        })
        .accounts({
          protocol,
          pool,
          poolVault,
          tokenMint: mint,
          createdBy: payer.address,
          tokenProgram: naclac.TOKEN_PROGRAM_ID,
          systemProgram: naclac.SYSTEM_PROGRAM_ID,
        })
    ).catch(naclac.logError);

    const state = (await client.fetchPool(pool)).data;
    expectEqual(BigInt(state.endTime), BigInt(END), "end time");
    expectEqual(BigInt(state.cutoffTime), BigInt(END - 10), "cutoff time");
    expectEqual(String(state.stakeTokenMint), mint, "stake mint");
    expectEqual(BigInt((await client.fetchProtocol(protocol)).data.totalPools), 1n, "total pools");
  });

  it("3. Takes deposits and records predictions", async () => {
    for (const bettor of [alice, bob]) {
      await send(
        client
          .initBet({ amount: 100n })
          .accounts({
            user: bettor.signer.address,
            sponsor: payer.address,
            protocol,
            pool,
            tokenMint: mint,
            poolVault,
            userTokenAccount: bettor.tokens,
            bet: bettor.bet,
            stake: bettor.stake,
            tokenProgram: naclac.TOKEN_PROGRAM_ID,
            systemProgram: naclac.SYSTEM_PROGRAM_ID,
          })
          .signers([bettor.signer])
      ).catch(naclac.logError);
    }

    for (const [bettor, prediction] of [
      [alice, 100n],
      [bob, 110n],
    ] as const) {
      await expectProgramError(
        send(
          client
            .placeBet({ prediction })
            .accounts({ user: bettor.signer.address, protocol, pool, bet: bettor.bet })
            .signers([bettor.signer])
        ),
        BET_NOT_DELEGATED
      );
      markDelegated(bettor.bet);
      await expectProgramError(
        send(
          client
            .updateBet({ newPrediction: prediction })
            .accounts({ user: bettor.signer.address, protocol, pool, bet: bettor.bet })
            .signers([bettor.signer])
        ),
        BET_NOT_PLACED
      );
      await send(
        client
          .placeBet({ prediction })
          .accounts({ user: bettor.signer.address, protocol, pool, bet: bettor.bet })
          .signers([bettor.signer])
      ).catch(naclac.logError);
    }

    const state = (await client.fetchPool(pool)).data;
    expectEqual(BigInt(state.totalStaked), 200n, "total staked");
    expectEqual(BigInt(state.totalParticipants), 2n, "participants");
    expectEqual(await tokenBalance(poolVault), 200n, "vault balance");
    expectEqual(await tokenBalance(alice.tokens), USER_TOKENS - 100n, "alice balance");
    expectEqual(BigInt((await client.fetchBet(alice.bet)).data.updateCount), 0n, "alice updates");
  });

  it("4. Rejects a non-admin resolving the pool", async () => {
    setClock(END);
    await expectProgramError(
      send(
        client
          .resolvePool({ finalOutcome: 100n })
          .accounts({ admin: alice.signer.address, protocol, pool })
          .signers([alice.signer])
      ),
      UNAUTHORIZED
    );
  });

  it("5. Resolves the pool and rejects finalizing before scoring", async () => {
    await send(
      client.resolvePool({ finalOutcome: 100n }).accounts({ admin: payer.address, protocol, pool })
    ).catch(naclac.logError);
    expectEqual(
      BigInt((await client.fetchPool(pool)).data.resolutionResult),
      100n,
      "resolution result"
    );

    await expectProgramError(
      send(
        client.finalizeWeights().accounts({
          admin: payer.address,
          protocol,
          pool,
          tokenMint: mint,
          poolVault,
          treasuryTokenAccount: treasuryTokens,
          tokenProgram: naclac.TOKEN_PROGRAM_ID,
        })
      ),
      WEIGHTS_INCOMPLETE
    );
  });

  it("6. Scores every bet", async () => {
    await send(
      client
        .batchCalculateWeights()
        .accounts({
          admin: payer.address,
          pool,
          pairs: [alice.bet, alice.stake, bob.bet, bob.stake],
        })
    ).catch(naclac.logError);

    expectEqual(BigInt((await client.fetchBet(alice.bet)).data.calculatedWeight), 375n, "alice");
    expectEqual(BigInt((await client.fetchBet(bob.bet)).data.calculatedWeight), 187n, "bob");
    const state = (await client.fetchPool(pool)).data;
    expectEqual(BigInt(state.totalWeight), 562n, "total weight");
    expectEqual(BigInt(state.weightsCalculatedCount), 2n, "scored bets");
  });

  it("7. Finalizes and pays the protocol fee", async () => {
    setClock(END + SETTLE_WAIT);
    await send(
      client.finalizeWeights().accounts({
        admin: payer.address,
        protocol,
        pool,
        tokenMint: mint,
        poolVault,
        treasuryTokenAccount: treasuryTokens,
        tokenProgram: naclac.TOKEN_PROGRAM_ID,
      })
    ).catch(naclac.logError);

    expectEqual(await tokenBalance(treasuryTokens), 10n, "treasury fee");
    expectEqual(
      BigInt((await client.fetchPool(pool)).data.distributableAmount),
      190n,
      "distributable amount"
    );
  });

  it("8. Pays claims by weight and closes everything after the last one", async () => {
    for (const [bettor, payout] of [
      [alice, 126n],
      [bob, 63n],
    ] as const) {
      const claimed = client.waitForRewardClaimed({ timeoutMs: 10000 });
      await send(
        client
          .claimReward()
          .accounts({
            user: bettor.signer.address,
            sponsor: payer.address,
            protocol,
            pool,
            bet: bettor.bet,
            stake: bettor.stake,
            tokenMint: mint,
            poolVault,
            userTokenAccount: bettor.tokens,
            treasuryTokenAccount: treasuryTokens,
            tokenProgram: naclac.TOKEN_PROGRAM_ID,
          })
          .signers([bettor.signer])
      ).catch(naclac.logError);

      const event = await claimed;
      if (!event) throw new Error("RewardClaimed event was not captured");
      expectEqual(BigInt(event.amount), payout, "claimed amount");
      expectEqual(
        await tokenBalance(bettor.tokens),
        USER_TOKENS - 100n + payout,
        "bettor balance after claim"
      );
      await expectClosed(bettor.bet, "bet");
      await expectClosed(bettor.stake, "stake");
    }

    expectEqual(await tokenBalance(treasuryTokens), 11n, "treasury total");
    await expectClosed(poolVault, "pool vault");
    await expectClosed(pool, "pool");
  });
});
