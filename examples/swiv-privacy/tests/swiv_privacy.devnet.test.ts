// End-to-end settlement of a swiv_privacy pool on devnet, with bets placed and scored privately in the
// MagicBlock TEE. Needs the program deployed at its Naclac.toml address and a funded devnet wallet at
// ~/.config/solana/id.json, which is also the protocol admin and sponsor. The devnet RPC URL comes from
// DEVNET_RPC_URL, set in the environment or in examples/swiv-privacy/.env.

import * as naclac from "@naclac-fw/client/kit";
import * as sdk from "@magicblock-labs/ephemeral-rollups-kit";
import { existsSync } from "fs";
import { join } from "path";
import { SwivPrivacyClient } from "../artifacts/clients/typescript/src/generated/swiv_privacy/client-kit";

const ENV_FILE = join(__dirname, "..", ".env");
if (existsSync(ENV_FILE)) process.loadEnvFile(ENV_FILE);
const DEVNET_RPC_URL = process.env.DEVNET_RPC_URL;
if (!DEVNET_RPC_URL) {
  throw new Error(
    "DEVNET_RPC_URL is not set. Add DEVNET_RPC_URL=https://devnet.helius-rpc.com/?api-key=<key> " +
      `to ${ENV_FILE}, or set it in the environment.`
  );
}

const TEE_URL = "https://devnet-tee.magicblock.app";
const TEE_VALIDATOR = "MTEWGuqxUpYZGFJQcp8tLN7x5v9BSeoFHYWQQ3n3xzo";

const BETTOR_LAMPORTS = 50_000_000n;
const USER_TOKENS = 10_000n;
const FEE_BPS = 500n;
const OUTCOME = 100n;
const PRECISION = 1_000_000n;
const BETTOR_COUNT = Number(process.env.BETTORS ?? 2);
if (!Number.isInteger(BETTOR_COUNT) || BETTOR_COUNT < 2) {
  throw new Error("BETTORS must be a whole number of at least 2.");
}
const BETTING_SECONDS = 60 + 10 * BETTOR_COUNT;
const POOL_OPENED_SECONDS_AGO = 60;

interface Tee {
  url: string;
  client: SwivPrivacyClient;
}

interface Bettor {
  name: string;
  signer: naclac.KeyPairSigner;
  tokens: naclac.Address;
  bet: naclac.Address;
  stake: naclac.Address;
  permission: naclac.Address;
  deposit: bigint;
  prediction: bigint;
  idle?: boolean;
  stranded?: boolean;
  tee?: Tee;
}

const passive = (bettor: Bettor) => bettor.idle === true || bettor.stranded === true;

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const log = (message: string) => console.log(`      ${message}`);
const addr = (value: unknown) => value as naclac.Address;

function describeError(error: unknown): string {
  if (error instanceof Error) {
    const cause = (error as { cause?: unknown }).cause;
    return cause === undefined ? error.message : `${error.message}\n${describeError(cause)}`;
  }
  return String(error);
}

function expectEqual(actual: unknown, expected: unknown, what: string) {
  if (actual !== expected) {
    throw new Error(`${what}: expected ${String(expected)}, got ${String(actual)}`);
  }
}

async function waitFor<T>(
  what: string,
  attempt: () => Promise<T | null>,
  timeoutMs = 120_000,
  intervalMs = 2_000
): Promise<T> {
  const deadline = Date.now() + timeoutMs;
  let lastFailure = "";
  while (Date.now() < deadline) {
    try {
      const value = await attempt();
      if (value !== null) return value;
    } catch (error) {
      lastFailure = describeError(error);
    }
    await sleep(intervalMs);
  }
  throw new Error(`Timed out waiting for ${what}${lastFailure ? `: ${lastFailure}` : ""}`);
}

async function jsonRpc(url: string, method: string, params: unknown[]) {
  const response = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
  });
  return (await response.json()) as { result?: any; error?: unknown };
}

function accuracyScore(prediction: bigint, result: bigint, buffer: bigint): bigint {
  if (result === 0n) return 0n;
  const diff = prediction > result ? prediction - result : result - prediction;
  if (buffer > 0n && diff >= buffer) return 0n;
  const errorScaled = (diff * PRECISION) / result;
  return (PRECISION * PRECISION) / (PRECISION + errorScaled * 10n);
}

function timeBonus(start: bigint, cutoff: bigint, entry: bigint): bigint {
  if (entry >= cutoff) return PRECISION;
  const scaled = ((cutoff - entry) * PRECISION) / (cutoff - start);
  return PRECISION + (((scaled * scaled) / PRECISION) * 15n) / 10n;
}

function convictionBonus(updateCount: bigint): bigint {
  return updateCount === 0n ? 1_500_000n : PRECISION;
}

function expectedWeight(stake: bigint, accuracy: bigint, time: bigint, conviction: bigint): bigint {
  return (stake * accuracy * time * conviction) / PRECISION / PRECISION / PRECISION;
}

async function expectRejected(what: string, action: () => Promise<unknown>, hints: string[]) {
  let rejection = "";
  try {
    await action();
  } catch (error) {
    rejection = describeError(error);
  }
  if (rejection === "") throw new Error(`${what} succeeded but must be refused`);
  if (hints.length > 0 && !hints.some((hint) => rejection.includes(hint))) {
    throw new Error(`${what} was refused for an unexpected reason: ${rejection}`);
  }
}

async function withRetries<T>(what: string, attempt: () => Promise<T>, tries = 8): Promise<T> {
  let last: unknown;
  for (let number = 1; number <= tries; number++) {
    try {
      return await attempt();
    } catch (error) {
      last = error;
      await sleep(2_000 * number);
    }
  }
  throw new Error(`${what} failed ${tries} times: ${describeError(last)}`);
}

describe("swiv_privacy on devnet: private bets through the MagicBlock TEE", () => {
  let failed = false;
  beforeEach(function () {
    if (failed) this.skip();
  });
  afterEach(function () {
    if (this.currentTest?.state === "failed") failed = true;
  });

  let payer: naclac.KeyPairSigner;
  let provider: naclac.NaclacProvider;
  let l1: SwivPrivacyClient;
  let adminTee: Tee;

  let protocol: naclac.Address;
  let pool: naclac.Address;
  let poolVault: naclac.Address;
  let poolId: bigint;
  let mint: naclac.Address;
  let treasuryTokens: naclac.Address;
  let feeBps: bigint;
  let settleWait: bigint;
  let startTime: bigint;
  let endTime: bigint;
  let alice: Bettor;
  let bob: Bettor;
  let bettors: Bettor[];

  const chainNow = () => withRetries("reading the devnet time", readChainTime);

  async function readChainTime(): Promise<bigint> {
    const slot = await provider.rpc.getSlot({ commitment: "confirmed" }).send();
    for (let back = 0n; back < 10n; back++) {
      try {
        return BigInt(await provider.rpc.getBlockTime(slot - back).send());
      } catch {
        continue;
      }
    }
    throw new Error("The devnet cluster returned no block time for any of the last 10 slots.");
  }

  async function waitForChainTime(target: bigint) {
    for (;;) {
      const now = await chainNow();
      if (now >= target) return;
      await sleep(Math.min(Number(target - now) * 1000, 5_000));
    }
  }

  async function tokenBalance(tokens: naclac.Address): Promise<bigint> {
    const result = await withRetries("reading a token balance", () =>
      provider.rpc.getTokenAccountBalance(naclac.address(tokens)).send()
    );
    return BigInt(result.value.amount);
  }

  async function ownerOf(account: naclac.Address): Promise<string | null> {
    const info = await withRetries("reading an account", () =>
      provider.rpc.getAccountInfo(naclac.address(account), { encoding: "base64" }).send()
    );
    return info.value === null ? null : String(info.value.owner);
  }

  const readPool = () => withRetries("reading the pool", () => l1.fetchPool(pool));
  const readBet = (bettor: Bettor) =>
    withRetries(`reading ${bettor.name}'s bet`, () => l1.fetchBet(bettor.bet));
  const readStake = (bettor: Bettor) =>
    withRetries(`reading ${bettor.name}'s stake`, () => l1.fetchStake(bettor.stake));

  async function expectClosed(account: naclac.Address, what: string) {
    if ((await ownerOf(account)) !== null) throw new Error(`${what} should have been closed`);
  }

  async function authenticate(signer: naclac.KeyPairSigner): Promise<Tee> {
    const { token } = await withRetries(`signing ${signer.address} in to the TEE`, () =>
      sdk.getAuthToken(TEE_URL, signer.address as never, async (message: Uint8Array) => {
        const [signatures] = await signer.signMessages([{ content: message, signatures: {} }]);
        const signature = signatures[signer.address];
        if (!signature) throw new Error("The signer returned no signature for the TEE challenge.");
        return signature as Uint8Array;
      })
    );
    const url = `${TEE_URL}?token=${token}`;
    return {
      url,
      client: new SwivPrivacyClient(naclac.createProvider(url, signer)),
    };
  }

  async function delegationAccounts(account: naclac.Address) {
    return {
      validator: TEE_VALIDATOR,
      buffer: addr(
        await sdk.delegateBufferPdaFromDelegatedAccountAndOwnerProgram(
          account as never,
          l1.programId as never
        )
      ),
      delegationRecord: addr(await sdk.delegationRecordPdaFromDelegatedAccount(account as never)),
      delegationMetadata: addr(
        await sdk.delegationMetadataPdaFromDelegatedAccount(account as never)
      ),
    };
  }

  async function newBettor(
    name: string,
    deposit: bigint,
    prediction: bigint,
    forPool: naclac.Address = pool
  ): Promise<Bettor> {
    const signer = await naclac.generateKeyPairSigner();
    await naclac.transferSol(provider, signer.address, BETTOR_LAMPORTS);
    const tokens = (await naclac.createAta(
      provider,
      mint,
      signer.address,
      naclac.TOKEN_PROGRAM_ID
    )) as naclac.Address;
    await naclac.mintTo(provider, mint, signer.address, USER_TOKENS, naclac.TOKEN_PROGRAM_ID);
    const [bet] = await l1.getBetPda({ pool: forPool, user: signer.address });
    const [stake] = await l1.getStakePda({ pool: forPool, user: signer.address });
    const permission = addr(await sdk.permissionPdaFromAccount(bet as never));
    return { name, signer, tokens, bet, stake, permission, deposit, prediction };
  }

  before(async () => {
    payer = await naclac.loadNodeWallet();
    provider = naclac.createProvider(DEVNET_RPC_URL, payer);
    l1 = new SwivPrivacyClient(provider);

    const identity = await withRetries("reading the TEE identity", () =>
      jsonRpc(TEE_URL, "getIdentity", [])
    );
    expectEqual(identity.result?.identity, TEE_VALIDATOR, "TEE validator identity");

    adminTee = await authenticate(payer);
  });

  it("1. sets up the protocol, a mint and two funded bettors on L1", async () => {
    [protocol] = await l1.getProtocolPda({});

    let treasuryWallet: naclac.Address;
    if ((await ownerOf(protocol)) === null) {
      treasuryWallet = (await naclac.generateKeyPairSigner()).address;
      await l1
        .initializeProtocol({ protocolFeeBps: FEE_BPS })
        .accounts({
          protocol,
          admin: payer.address,
          treasuryWallet,
          systemProgram: naclac.SYSTEM_PROGRAM_ID,
        })
        .rpc();
    }

    const state = (await l1.fetchProtocol(protocol)).data;
    expectEqual(String(state.admin), payer.address, "protocol admin");
    treasuryWallet = naclac.address(String(state.treasuryWallet));
    feeBps = BigInt(state.protocolFeeBps);
    settleWait = BigInt(state.batchSettleWaitDuration);
    poolId = BigInt(state.totalPools);

    const mintSigner = await naclac.generateKeyPairSigner();
    mint = (await naclac.createMint(
      provider,
      mintSigner,
      naclac.TOKEN_PROGRAM_ID,
      payer.address,
      0
    )) as naclac.Address;
    treasuryTokens = (await naclac.createAta(
      provider,
      mint,
      treasuryWallet,
      naclac.TOKEN_PROGRAM_ID
    )) as naclac.Address;

    [pool] = await l1.getCreatePoolPoolPda({
      createdBy: payer.address,
      protocolTotalPools: poolId,
    });
    [poolVault] = await l1.getPoolVaultPda({ pool });

    alice = await newBettor("alice", 100n, 100n);
    bob = await newBettor("bob", 100n, 110n);
    bettors = [alice, bob];
    for (let number = 3; number <= BETTOR_COUNT; number++) {
      bettors.push(await newBettor(`bettor${number}`, 100n, 100n + BigInt(number)));
    }
    const idle = await newBettor("idle", 100n, 0n);
    idle.idle = true;
    bettors.push(idle);
    const stranded = await newBettor("stranded", 100n, 0n);
    stranded.stranded = true;
    bettors.push(stranded);
    log(`${bettors.length} bettors, betting window ${BETTING_SECONDS}s`);
  });

  it("2. creates the pool", async () => {
    const now = await chainNow();
    startTime = now - BigInt(POOL_OPENED_SECONDS_AGO);
    endTime = now + BigInt(BETTING_SECONDS);

    await l1
      .createPool({
        title: "swiv devnet settlement",
        startTime: Number(startTime),
        endTime: Number(endTime),
        maxAccuracyBuffer: 0,
        convictionBonusBps: 0,
        validator: TEE_VALIDATOR,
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
      .rpc();

    expectEqual(BigInt((await l1.fetchPool(pool)).data.endTime), endTime, "pool end time");
    log(`pool ${pool} created, open until ${endTime} (${BETTING_SECONDS}s)`);
  });

  it("3. takes each deposit and delegates each bet to the TEE", async () => {
    for (const bettor of bettors) {
      await l1
        .initBet({ amount: bettor.deposit })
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
        .rpc();

      await l1
        .delegateBet()
        .accounts({
          user: bettor.signer.address,
          payer: payer.address,
          pool,
          bet: bettor.bet,
          ...(await delegationAccounts(bettor.bet)),
        })
        .signers([bettor.signer])
        .rpc();

      expectEqual(
        await ownerOf(bettor.bet),
        sdk.DELEGATION_PROGRAM_ID,
        `${bettor.name}'s bet owner after delegation`
      );
      log(`${bettor.name} deposited ${bettor.deposit}; bet ${bettor.bet} is delegated to the TEE`);
    }
  });

  it("4. adds stake on L1 while the bet is delegated", async () => {
    const extra = 50n;
    await l1
      .addStake({ amount: extra })
      .accounts({
        user: bob.signer.address,
        protocol,
        pool,
        stake: bob.stake,
        tokenMint: mint,
        poolVault,
        userTokenAccount: bob.tokens,
        tokenProgram: naclac.TOKEN_PROGRAM_ID,
      })
      .signers([bob.signer])
      .rpc();
    bob.deposit += extra;
    log(`bob added ${extra} on L1 while his bet is delegated; his stake is now ${bob.deposit}`);

    expectEqual(BigInt((await l1.fetchStake(bob.stake)).data.amount), bob.deposit, "bob's stake");
    expectEqual(
      BigInt((await l1.fetchPool(pool)).data.totalStaked),
      bettors.reduce((sum, bettor) => sum + bettor.deposit, 0n),
      "pool total staked"
    );
  });

  it("5. places and updates bets privately in the TEE", async () => {
    const placing = bettors.filter((bettor) => !passive(bettor));
    for (const bettor of placing) {
      bettor.tee = await authenticate(bettor.signer);
      const tee = bettor.tee;

      await waitFor(`${bettor.name}'s bet to appear in the TEE`, async () => {
        await tee.client.fetchBet(bettor.bet);
        return true;
      });

      const createPermission = await tee.client
        .createBetPermission()
        .accounts({
          user: bettor.signer.address,
          pool,
          bet: bettor.bet,
          permission: bettor.permission,
          magicProgram: sdk.MAGIC_PROGRAM_ID,
        })
        .instruction();

      await tee.client
        .placeBet({ prediction: bettor.prediction })
        .accounts({ user: bettor.signer.address, protocol, pool, bet: bettor.bet })
        .preInstructions([createPermission])
        .sendTo(tee.url, { confirm: true, timeoutMs: 90_000 });
      log(`${bettor.name} placed prediction ${bettor.prediction} privately in the TEE`);
    }

    const aliceTee = alice.tee as Tee;
    const placed = alice.prediction;
    alice.prediction = 105n;
    await aliceTee.client
      .updateBet({ newPrediction: alice.prediction })
      .accounts({ user: alice.signer.address, protocol, pool, bet: alice.bet })
      .sendTo(aliceTee.url, { confirm: true, timeoutMs: 90_000 });
    log(`alice changed her prediction from ${placed} to ${alice.prediction}`);

    for (const bettor of placing) {
      const tee = bettor.tee as Tee;
      const own = await waitFor(`${bettor.name} to read their own bet`, async () =>
        (await tee.client.fetchBet(bettor.bet)).data
      );
      expectEqual(BigInt(own.prediction), bettor.prediction, `${bettor.name}'s private prediction`);
      log(
        `${bettor.name} read their own bet in the TEE: prediction ${own.prediction}, ` +
          `${own.updateCount} update(s)`
      );
    }
  });

  it("6. keeps one bettor's bet unreadable to another", async () => {
    const aliceTee = alice.tee as Tee;
    const response = await withRetries("asking the TEE for bob's bet", () =>
      jsonRpc(aliceTee.url, "getAccountInfo", [bob.bet, { encoding: "base64" }])
    );
    if (response.error === undefined && response.result?.value !== null) {
      throw new Error(`Privacy breach: alice read bob's bet through the TEE: ${JSON.stringify(response.result)}`);
    }
    log(
      response.error === undefined
        ? "alice asked the TEE for bob's bet and got nothing back"
        : `alice asked the TEE for bob's bet and was refused: ${JSON.stringify(response.error)}`
    );

    const bobTee = bob.tee as Tee;
    await expectRejected(
      "bob creating a permission for alice's bet in his own name",
      () =>
        bobTee.client
          .createBetPermission()
          .accounts({
            user: bob.signer.address,
            pool,
            bet: alice.bet,
            permission: alice.permission,
            magicProgram: sdk.MAGIC_PROGRAM_ID,
          })
          .sendTo(bobTee.url, { confirm: true, timeoutMs: 90_000 }),
      []
    );
    log("bob tried to create a permission for alice's bet and was refused");

    await expectRejected(
      "alice closing her permission before the pool ends",
      () =>
        aliceTee.client
          .closeBetPermission()
          .accounts({
            pool,
            bet: alice.bet,
            permission: alice.permission,
            magicProgram: sdk.MAGIC_PROGRAM_ID,
          })
          .sendTo(aliceTee.url, { confirm: true, timeoutMs: 90_000 }),
      ["UndelegationTooEarly", "6016", "0x1780", "pool must end"]
    );
    log("alice tried to close her permission before the pool ended and was refused");
  });

  it("7. waits for the pool to end and delegates the pool", async () => {
    await waitForChainTime(endTime + 3n);

    await l1
      .delegatePool({ poolId })
      .accounts({
        admin: payer.address,
        protocol,
        pool,
        ...(await delegationAccounts(pool)),
      })
      .rpc();

    await waitFor("the pool to appear in the TEE", async () => {
      await adminTee.client.fetchPool(pool);
      return true;
    });
  });

  it("8. resolves and scores in the TEE, closes permissions and undelegates", async () => {
    log(`resolving the pool in the TEE with outcome ${OUTCOME}`);
    await adminTee.client
      .resolvePool({ finalOutcome: OUTCOME })
      .accounts({ admin: payer.address, protocol, pool })
      .sendTo(adminTee.url, { confirm: true, timeoutMs: 90_000 });

    const idleBet = (bettors.find((bettor) => bettor.idle) as Bettor).bet;
    const outsider = alice.tee as Tee;
    await expectRejected(
      "a non-admin undelegating an unscored bet",
      () =>
        outsider.client
          .undelegateBet()
          .accounts({ payer: alice.signer.address, protocol, pool, bet: idleBet })
          .sendTo(outsider.url, { confirm: true, timeoutMs: 90_000 }),
      ["UndelegationNotAllowed", "6032", "0x1790", "undelegated once scored"]
    );
    log("a non-admin asked to undelegate an unscored bet and was refused");

    const stranded = bettors.find((bettor) => bettor.stranded) as Bettor;
    await adminTee.client
      .undelegateBet()
      .accounts({ payer: payer.address, protocol, pool, bet: stranded.bet })
      .sendTo(adminTee.url, { confirm: true, timeoutMs: 90_000 });
    log("the admin undelegated an unscored bet in the TEE");

    const inTee = bettors.filter((bettor) => !bettor.stranded);
    await adminTee.client
      .batchCalculateWeights()
      .accounts({
        admin: payer.address,
        pool,
        pairs: inTee.flatMap((bettor) => [bettor.bet, { address: bettor.stake, isWritable: false }]),
      })
      .sendTo(adminTee.url, { confirm: true, timeoutMs: 90_000 });

    for (const bettor of bettors.filter((candidate) => !passive(candidate))) {
      await adminTee.client
        .closeBetPermission()
        .accounts({
          pool,
          bet: bettor.bet,
          permission: bettor.permission,
          magicProgram: sdk.MAGIC_PROGRAM_ID,
        })
        .sendTo(adminTee.url, { confirm: true, timeoutMs: 90_000 });
    }

    await adminTee.client
      .batchUndelegateBets()
      .accounts({
        payer: payer.address,
        protocol,
        pool,
        bets: inTee.map((bettor) => bettor.bet),
      })
      .sendTo(adminTee.url, { confirm: true, timeoutMs: 90_000 });

    await adminTee.client
      .undelegatePool()
      .accounts({ admin: payer.address, protocol, pool })
      .sendTo(adminTee.url, { confirm: true, timeoutMs: 90_000 });
  });

  it("9. lands the scored state back on L1 with the stake read from the L1 account", async () => {
    for (const account of [pool, ...bettors.map((bettor) => bettor.bet)]) {
      await waitFor(`${account} to return to the program on L1`, async () =>
        (await ownerOf(account)) === l1.programId ? true : null
      );
    }

    const inTeeCount = bettors.filter((bettor) => !bettor.stranded).length;
    expectEqual(
      BigInt((await readPool()).data.weightsCalculatedCount),
      BigInt(inTeeCount),
      "bets scored in the TEE"
    );

    const stranded = bettors.find((bettor) => bettor.stranded) as Bettor;
    await l1
      .batchCalculateWeights()
      .accounts({
        admin: payer.address,
        pool,
        pairs: [stranded.bet, { address: stranded.stake, isWritable: false }],
      })
      .rpc();
    log("the bet the admin undelegated before scoring was scored on L1 with weight 0");

    const state = (await readPool()).data;
    expectEqual(BigInt(state.weightsCalculatedCount), BigInt(bettors.length), "scored bets");
    const poolStart = BigInt(state.startTime);
    const poolCutoff = BigInt(state.cutoffTime);

    let total = 0n;
    for (const bettor of bettors) {
      const bet = (await readBet(bettor)).data;
      const stake = BigInt((await readStake(bettor)).data.amount);
      expectEqual(stake, bettor.deposit, `${bettor.name}'s stake`);
      const expected = passive(bettor)
        ? 0n
        : expectedWeight(
            stake,
            accuracyScore(BigInt(bet.prediction), OUTCOME, 0n),
            timeBonus(poolStart, poolCutoff, BigInt(bet.creationTs)),
            convictionBonus(BigInt(bet.updateCount))
          );
      expectEqual(BigInt(bet.calculatedWeight), expected, `${bettor.name}'s weight`);
      log(
        `${bettor.name} on L1: prediction ${bet.prediction}, stake ${stake}, ` +
          `${bet.updateCount} update(s), weight ${expected} (scored in the TEE)`
      );
      total += expected;
    }
    expectEqual(BigInt(state.totalWeight), total, "pool total weight");
  });

  it("10. finalizes the pool and pays each bettor their share", async () => {
    const resolvedAt = BigInt((await readPool()).data.resolutionTs);
    await waitForChainTime(resolvedAt + settleWait + 3n);

    const treasuryBefore = await tokenBalance(treasuryTokens);
    await l1
      .finalizeWeights()
      .accounts({
        admin: payer.address,
        protocol,
        pool,
        tokenMint: mint,
        poolVault,
        treasuryTokenAccount: treasuryTokens,
        tokenProgram: naclac.TOKEN_PROGRAM_ID,
      })
      .rpc();

    const state = (await readPool()).data;
    const totalStaked = BigInt(state.totalStaked);
    const distributable = BigInt(state.distributableAmount);
    const fee = (await tokenBalance(treasuryTokens)) - treasuryBefore;
    expectEqual(fee, (totalStaked * feeBps) / 10_000n, "protocol fee");
    expectEqual(distributable + fee, totalStaked, "distributable amount plus fee");
    log(
      `finalized: pot ${totalStaked}, protocol fee ${fee} (${feeBps} bps), ` +
        `distributable ${distributable}, total weight ${state.totalWeight}`
    );

    const totalWeight = BigInt(state.totalWeight);
    for (const bettor of bettors) {
      const weight = BigInt((await readBet(bettor)).data.calculatedWeight);
      const before = await tokenBalance(bettor.tokens);
      await l1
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
        .rpc();

      const payout = (await tokenBalance(bettor.tokens)) - before;
      expectEqual(payout, (weight * distributable) / totalWeight, `${bettor.name}'s payout`);
      log(
        `${bettor.name} claimed ${payout} of ${distributable} (weight ${weight} of ${totalWeight}); ` +
          `staked ${bettor.deposit}, net ${payout - bettor.deposit}`
      );
      await expectClosed(bettor.bet, `${bettor.name}'s bet`);
      await expectClosed(bettor.stake, `${bettor.name}'s stake`);
    }

    await expectClosed(poolVault, "the pool vault");
    await expectClosed(pool, "the pool");
  });

  it("11. cancels a second pool whose bet is still delegated and refunds it", async () => {
    const secondPoolId = BigInt((await l1.fetchProtocol(protocol)).data.totalPools);
    const [secondPool] = await l1.getCreatePoolPoolPda({
      createdBy: payer.address,
      protocolTotalPools: secondPoolId,
    });
    const [secondVault] = await l1.getPoolVaultPda({ pool: secondPool });

    const now = await chainNow();
    await l1
      .createPool({
        title: "swiv devnet cancellation",
        startTime: Number(now - 60n),
        endTime: Number(now + 600n),
        maxAccuracyBuffer: 0,
        convictionBonusBps: 0,
        validator: TEE_VALIDATOR,
      })
      .accounts({
        protocol,
        pool: secondPool,
        poolVault: secondVault,
        tokenMint: mint,
        createdBy: payer.address,
        tokenProgram: naclac.TOKEN_PROGRAM_ID,
        systemProgram: naclac.SYSTEM_PROGRAM_ID,
      })
      .rpc();

    const refunder = await newBettor("refunder", 100n, 0n, secondPool);
    await l1
      .initBet({ amount: refunder.deposit })
      .accounts({
        user: refunder.signer.address,
        sponsor: payer.address,
        protocol,
        pool: secondPool,
        tokenMint: mint,
        poolVault: secondVault,
        userTokenAccount: refunder.tokens,
        bet: refunder.bet,
        stake: refunder.stake,
        tokenProgram: naclac.TOKEN_PROGRAM_ID,
        systemProgram: naclac.SYSTEM_PROGRAM_ID,
      })
      .signers([refunder.signer])
      .rpc();
    await l1
      .delegateBet()
      .accounts({
        user: refunder.signer.address,
        payer: payer.address,
        pool: secondPool,
        bet: refunder.bet,
        ...(await delegationAccounts(refunder.bet)),
      })
      .signers([refunder.signer])
      .rpc();
    await l1.cancelPool().accounts({ admin: payer.address, protocol, pool: secondPool }).rpc();
    log("the second pool is cancelled while the refunder's bet is still delegated");

    const refund = () =>
      l1
        .emergencyRefund()
        .accounts({
          user: refunder.signer.address,
          sponsor: payer.address,
          protocol,
          pool: secondPool,
          bet: refunder.bet,
          stake: refunder.stake,
          tokenMint: mint,
          poolVault: secondVault,
          userTokenAccount: refunder.tokens,
          treasuryTokenAccount: treasuryTokens,
          tokenProgram: naclac.TOKEN_PROGRAM_ID,
        })
        .signers([refunder.signer])
        .rpc();
    await expectRejected("refunding a bet that is still delegated", refund, []);
    log("the refund is refused while the bet is delegated");

    await waitFor("the refunder's bet to appear in the TEE", async () => {
      await adminTee.client.fetchBet(refunder.bet);
      return true;
    });
    await adminTee.client
      .undelegateBet()
      .accounts({ payer: payer.address, protocol, pool: secondPool, bet: refunder.bet })
      .sendTo(adminTee.url, { confirm: true, timeoutMs: 90_000 });
    await waitFor("the refunder's bet to return to L1", async () =>
      (await ownerOf(refunder.bet)) === l1.programId ? true : null
    );

    const before = await tokenBalance(refunder.tokens);
    await refund();
    expectEqual(
      (await tokenBalance(refunder.tokens)) - before,
      refunder.deposit,
      "the refunded stake"
    );
    await expectClosed(refunder.bet, "the refunder's bet");
    await expectClosed(refunder.stake, "the refunder's stake");
    await expectClosed(secondVault, "the second pool's vault");
    await expectClosed(secondPool, "the second pool");
    log(`the refunder got ${refunder.deposit} back after the admin undelegated the bet`);
  });
});
