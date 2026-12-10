import {
  address,
  AccountRole,
  appendTransactionMessageInstructions,
  createTransactionMessage,
  getBase64EncodedWireTransaction,
  getProgramDerivedAddress,
  pipe,
  sendAndConfirmTransactionFactory,
  setTransactionMessageComputeUnitLimit,
  setTransactionMessageLoadedAccountsDataSizeLimit,
  setTransactionMessagePriorityFeeLamports,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
} from "@solana/kit";
import { getBase58Codec } from "@solana/codecs";

import type {
  Address,
  AccountMeta,
  AccountSignerMeta,
  TransactionSigner,
  Instruction,
  Blockhash,
} from "@solana/kit";

import { type NaclacProvider, type TxVersion, normalizeTxVersion } from "./provider";
import {
  V1_DEFAULT_COMPUTE_UNIT_LIMIT,
  V1_DEFAULT_LOADED_ACCOUNTS_DATA_SIZE_LIMIT,
} from "../tx-config";
import type { NaclacIdl, IdlInstruction } from "../idl";
import { encodeInstructionData } from "../coder/instruction";
import { pinnedAddress, resolvePdas } from "../utils/pda";
import { translateRpcError } from "../utils/rpc";
import { toCamelCase } from "../utils/case";
import {
  parseEventsFromTransaction,
  resolveRpcInnerInstructions,
  type NaclacInnerInstruction,
  type NaclacRpcResult,
} from "../events";

/**
 * Inner instructions of a kit `getTransaction` result (fetched with
 * `maxSupportedTransactionVersion: 1` and the default `json` encoding), with
 * every account index resolved to an address — static keys first, then those
 * loaded through address lookup tables (writable, then readonly), so it also
 * serves a v0 transaction the caller sent themselves. `undefined` when the
 * node omitted them or the transaction failed (a failed transaction's inner
 * instructions were never committed, so none of them may vouch for an event).
 * Pass the result to a generated client's
 * `parseXxxEventsFromTransaction({ logs, innerInstructions })`.
 */
export function innerInstructionsFromKitTransaction(
  txResult: { transaction: { message: any }; meta?: any } | null | undefined,
): NaclacInnerInstruction[] | undefined {
  if (!txResult?.meta || txResult.meta.err) return undefined;
  const meta = txResult.meta;
  if (meta.naclacInnerInstructions) {
    // litesvm mode: the native binding already resolved account keys.
    return meta.naclacInnerInstructions;
  }
  const keys: string[] = [
    ...txResult.transaction.message.accountKeys,
    ...(meta.loadedAddresses?.writable ?? []),
    ...(meta.loadedAddresses?.readonly ?? []),
  ];
  return resolveRpcInnerInstructions(keys, meta.innerInstructions);
}

/**
 * An account passed after the declared ones. A bare address is writable and
 * not a signer; an object sets either flag explicitly (`isWritable` defaults to
 * `true`, `isSigner` to `false`).
 */
export type RemainingAccount =
  | Address
  | string
  | { address: Address | string; isWritable?: boolean; isSigner?: boolean };

interface ResolvedRemainingAccount {
  address: Address;
  isWritable: boolean;
  isSigner: boolean;
}

function resolveRemainingAccount(account: RemainingAccount): ResolvedRemainingAccount {
  if (typeof account === "string") {
    return { address: address(account), isWritable: true, isSigner: false };
  }
  return {
    address: address(account.address as string),
    isWritable: account.isWritable ?? true,
    isSigner: account.isSigner ?? false,
  };
}

/**
 * MethodsBuilder — the fluent instruction pipeline.
 */
export class MethodsBuilder {
  private readonly idl: NaclacIdl;
  private readonly ixDef: IdlInstruction;
  private readonly args: Record<string, unknown>;
  private readonly provider: NaclacProvider;
  private readonly isZeroCopy: boolean;
  private programId: Address;

  private _userAccounts: Record<string, Address> = {};
  private _extraSigners: TransactionSigner[] = [];
  private _remainingAccounts: ResolvedRemainingAccount[] = [];
  private _preInstructions: Instruction<string>[] = [];
  private _postInstructions: Instruction<string>[] = [];
  private _txVersion?: TxVersion;
  private _computeUnitLimit?: number;
  private _loadedAccountsDataSizeLimit?: number;
  private _priorityFee?: bigint | number;

  constructor(
    idl: NaclacIdl,
    ixDef: IdlInstruction,
    args: Record<string, unknown>,
    provider: NaclacProvider,
    isZeroCopy = false,
  ) {
    this.idl = idl;
    this.ixDef = ixDef;
    this.args = args;
    this.provider = provider;
    this.isZeroCopy = isZeroCopy;
    this.programId = address(idl.address);
  }

  /**
   * Sets the instruction's accounts by name. `null` leaves an optional account
   * out: its slot is filled with the program's own address, the value the
   * program reads as "not provided". `null` for an account that is not
   * optional throws.
   */
  accounts(accounts: Record<string, Address | string | null>): this {
    const camelToRaw: Record<string, string> = {};
    for (const acct of this.ixDef.accounts) {
      camelToRaw[toCamelCase(acct.name)] = acct.name;
    }
    const normalized: Record<string, Address> = {};
    for (const [key, val] of Object.entries(accounts)) {
      const name = camelToRaw[key] ?? key;
      if (val === null) {
        const def = this.ixDef.accounts.find((acct) => acct.name === name);
        if (!def?.optional) {
          throw new Error(
            `[Naclac] Account "${key}" is not optional, so it cannot be null. Pass its address.`,
          );
        }
        normalized[name] = this.programId;
        continue;
      }
      normalized[name] = address(val as string);
    }
    this._userAccounts = { ...this._userAccounts, ...normalized };
    return this;
  }

  signers(signers: TransactionSigner[]): this {
    this._extraSigners.push(...signers);
    return this;
  }

  remainingAccounts(accounts: RemainingAccount[]): this {
    this._remainingAccounts.push(...accounts.map(resolveRemainingAccount));
    return this;
  }

  preInstructions(ixs: Instruction<string>[]): this {
    this._preInstructions.push(...ixs);
    return this;
  }

  postInstructions(ixs: Instruction<string>[]): this {
    this._postInstructions.push(...ixs);
    return this;
  }

  v1(): this {
    this._txVersion = "v1";
    return this;
  }

  v0(): this {
    this._txVersion = "v0";
    return this;
  }

  legacy(): this {
    this._txVersion = "legacy";
    return this;
  }

  version(version: TxVersion): this {
    this._txVersion = version;
    return this;
  }

  computeUnitLimit(units: number): this {
    this._computeUnitLimit = units;
    return this;
  }

  loadedAccountsDataSizeLimit(bytes: number): this {
    this._loadedAccountsDataSizeLimit = bytes;
    return this;
  }

  priorityFee(lamports: bigint | number): this {
    this._priorityFee = lamports;
    return this;
  }

  private async _buildInstructionMetasAndData() {
    const pdaAccounts = await resolvePdas(
      this.programId,
      this.ixDef,
      this.args,
      this._userAccounts,
      undefined,
      this.idl.definedTypes,
      this.isZeroCopy,
    );

    const allAccounts: Record<string, Address> = {
      ...this._userAccounts,
      ...pdaAccounts,
    };

    const data = encodeInstructionData(this.ixDef, this.args, this.idl.definedTypes, this.isZeroCopy);

    type AnyAccountMeta =
      | AccountMeta<Address>
      | AccountSignerMeta<Address, TransactionSigner<Address>>;

    const accountMetas: AnyAccountMeta[] = this.ixDef.accounts.map(
      (acctDef) => {
        let addr = allAccounts[acctDef.name];

        if (!addr) {
          const pinned = pinnedAddress(acctDef);
          if (pinned) addr = address(pinned);
        }

        if (!addr) {
          throw new Error(
            `[Naclac] Account "${acctDef.name}" was not provided and could not be auto-resolved.` +
              (acctDef.optional ? ` To leave it out, pass null for "${toCamelCase(acctDef.name)}".` : ""),
          );
        }

        if (acctDef.optional && addr === this.programId) {
          return { address: addr, role: AccountRole.READONLY } as AccountMeta<Address>;
        }

        const isWritable =
          (acctDef as any).writable ?? (acctDef as any).isMut ?? false;
        const isSigner =
          (acctDef as any).signer ?? (acctDef as any).isSigner ?? false;

        let role: AccountRole;
        if (isSigner && isWritable) role = AccountRole.WRITABLE_SIGNER;
        else if (isSigner) role = AccountRole.READONLY_SIGNER;
        else if (isWritable) role = AccountRole.WRITABLE;
        else role = AccountRole.READONLY;

        const extraSigner = this._extraSigners.find((s) => s.address === addr);
        if (
          extraSigner &&
          (role === AccountRole.WRITABLE_SIGNER ||
            role === AccountRole.READONLY_SIGNER)
        ) {
          return {
            address: extraSigner.address,
            signer: extraSigner,
            role,
          } as unknown as AccountSignerMeta<
            Address,
            TransactionSigner<Address>
          >;
        }

        return { address: addr, role } as AccountMeta<Address>;
      },
    );

    for (const remaining of this._remainingAccounts) {
      let role: AccountRole;
      if (remaining.isSigner && remaining.isWritable) role = AccountRole.WRITABLE_SIGNER;
      else if (remaining.isSigner) role = AccountRole.READONLY_SIGNER;
      else if (remaining.isWritable) role = AccountRole.WRITABLE;
      else role = AccountRole.READONLY;

      if (!remaining.isSigner) {
        accountMetas.push({ address: remaining.address, role } as AccountMeta<Address>);
        continue;
      }

      const signer = this._extraSigners.find((s) => s.address === remaining.address);
      if (!signer) {
        throw new Error(
          `[Naclac] Remaining account "${remaining.address}" is marked as a signer, but no signer ` +
            `for it was passed to .signers([...]).`,
        );
      }
      accountMetas.push({
        address: signer.address,
        signer,
        role,
      } as unknown as AccountSignerMeta<Address, TransactionSigner<Address>>);
    }

    return { data, accountMetas };
  }

  async transaction(): Promise<any> {
    const commitment = this.provider.commitment;

    const { data, accountMetas } = await this._buildInstructionMetasAndData();

    const instruction: Instruction<string> = {
      programAddress: this.programId,
      accounts: accountMetas as any,
      data,
    };

    const allInstructions = [
      ...this._preInstructions,
      instruction,
      ...this._postInstructions,
    ];

    const rpc = this.provider.rpc as any;

    const { value: latestBlockhash } = await rpc
      .getLatestBlockhash({ commitment })
      .send();

    const targetVersion = normalizeTxVersion(this._txVersion ?? this.provider.defaultTxVersion);

    let baseMsg: any;
    if (targetVersion === 1) {
      baseMsg = pipe(
        createTransactionMessage({ version: 1 }),
        (msg) => setTransactionMessageComputeUnitLimit(this._computeUnitLimit ?? V1_DEFAULT_COMPUTE_UNIT_LIMIT, msg),
        (msg) => setTransactionMessageLoadedAccountsDataSizeLimit(this._loadedAccountsDataSizeLimit ?? V1_DEFAULT_LOADED_ACCOUNTS_DATA_SIZE_LIMIT, msg),
        (msg) => this._priorityFee !== undefined
          ? setTransactionMessagePriorityFeeLamports(BigInt(this._priorityFee), msg)
          : msg,
      );
    } else if (targetVersion === 0) {
      baseMsg = createTransactionMessage({ version: 0 });
    } else {
      baseMsg = createTransactionMessage({ version: "legacy" });
    }

    const txMessage = pipe(
      baseMsg,
      (msg: any) => setTransactionMessageFeePayerSigner(this.provider.signer, msg),
      (msg: any) =>
        setTransactionMessageLifetimeUsingBlockhash(
          {
            ...latestBlockhash,
            blockhash: latestBlockhash.blockhash as unknown as Blockhash,
          },
          msg,
        ),
      (msg: any) => appendTransactionMessageInstructions(allInstructions, msg),
    );

    return txMessage;
  }

  async simulate() {
    const txMessage = await this.transaction();
    const signedTx = await signTransactionMessageWithSigners(txMessage as any);
    const base64Tx = getBase64EncodedWireTransaction(signedTx as any);

    try {
      const response = await (this.provider.rpc as any)
        .simulateTransaction(base64Tx, { encoding: "base64" })
        .send();

      if (response.value.err) {
        const simError = new Error("Transaction simulation failed");
        (simError as any).context = { logs: response.value.logs };
        throw simError;
      }

      return response.value;
    } catch (err: any) {
      translateRpcError(err, this.idl.errors, this.ixDef.accounts);
    }
  }

  async instruction(): Promise<Instruction<string>> {
    return this.buildInstruction();
  }

  async pubkeys(): Promise<Record<string, Address>> {
    const { accountMetas } = await this._buildInstructionMetasAndData();
    const result: Record<string, Address> = {};
    this.ixDef.accounts.forEach((acct, i) => {
      result[toCamelCase(acct.name)] = accountMetas[i].address;
    });
    return result;
  }

  async encoded(): Promise<string> {
    const txMessage = await this.transaction();
    const signedTx = await signTransactionMessageWithSigners(txMessage as any);
    return getBase64EncodedWireTransaction(signedTx as any);
  }

  async send(options: { skipPreflight?: boolean } = {}): Promise<string> {
    const commitment = this.provider.commitment;
    const txMessage = await this.transaction();
    const signedTx = await signTransactionMessageWithSigners(txMessage as any);

    const rpc = this.provider.rpc as any;
    const base64Tx = getBase64EncodedWireTransaction(signedTx as any);

    try {
      const response = await rpc
        .sendTransaction(base64Tx, {
          encoding: "base64",
          preflightCommitment: commitment,
          skipPreflight: options.skipPreflight ?? false,
        })
        .send();
      return response;
    } catch (err: any) {
      translateRpcError(err, this.idl.errors, this.ixDef.accounts);
      throw err;
    }
  }

  async sendTo(
    url: string,
    opts: { confirm?: boolean; timeoutMs?: number } = {},
  ): Promise<string> {
    const base64Tx = await this.encoded();

    const response = await fetch(url, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        jsonrpc: "2.0",
        id: 1,
        method: "sendTransaction",
        params: [base64Tx, { encoding: "base64", skipPreflight: true }],
      }),
    });

    const data = (await response.json()) as any;
    if (data.error) {
      const err = new Error(
        `[Naclac] Remote RPC error: ${JSON.stringify(data.error)}`,
      );
      throw err;
    }

    const signature = data.result as string;

    if (opts.confirm) {
      const deadline = Date.now() + (opts.timeoutMs ?? 30000);
      while (Date.now() < deadline) {
        await new Promise((r) => setTimeout(r, 1000));
        const statusRes = await fetch(url, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            jsonrpc: "2.0",
            id: 1,
            method: "getSignatureStatuses",
            params: [[signature], { searchTransactionHistory: true }],
          }),
        });
        const statusData = (await statusRes.json()) as any;
        const status = statusData?.result?.value?.[0];

        if (status?.err) {
          const err = new Error(
            `[Naclac] tx failed on-chain: ${JSON.stringify(status.err)} | sig: ${signature}`,
          );
          translateRpcError(err, this.idl.errors, this.ixDef.accounts);
          throw err;
        }
        if (
          status?.confirmationStatus === "confirmed" ||
          status?.confirmationStatus === "finalized"
        ) {
          return signature;
        }
      }
      throw new Error(
        `[Naclac] Transaction confirmation timed out after ${opts.timeoutMs ?? 30000}ms`,
      );
    }

    return signature;
  }

  async rpc(): Promise<NaclacRpcResult> {
    const commitment = this.provider.commitment;
    const txMessage = await this.transaction();

    const signedTx = await signTransactionMessageWithSigners(txMessage as any);

    const rpc = this.provider.rpc as any;
    let signature: string;

    if (this.provider.litesvm) {
      // litesvm executes and finalizes `sendTransaction` synchronously —
      // there is no separate confirm step to wait for, and no real
      // websocket for `sendAndConfirmTransactionFactory` to use anyway.
      const base64Tx = getBase64EncodedWireTransaction(signedTx as any);
      try {
        signature = await rpc.sendTransaction(base64Tx, { encoding: "base64" }).send();
      } catch (err: any) {
        translateRpcError(err, this.idl.errors, this.ixDef.accounts);
        throw err;
      }
    } else {
      const rpcSubscriptions = this.provider.rpcSubscriptions as any;
      const sendAndConfirm = sendAndConfirmTransactionFactory({
        rpc,
        rpcSubscriptions,
      });

      try {
        await sendAndConfirm(signedTx as any, { commitment });
      } catch (err: any) {
        translateRpcError(err, this.idl.errors, this.ixDef.accounts);
        throw err;
      }

      const signatureMap = (
        signedTx as { signatures: Record<string, Uint8Array | null> }
      ).signatures;
      const signatures = Object.values(signatureMap).filter(
        (sig): sig is Uint8Array => sig !== null,
      );

      const sigBytes = signatures[0];
      if (!sigBytes) {
        throw new Error("[Naclac] The signed transaction carries no signature.");
      }
      signature = getBase58Codec().decode(sigBytes);
    }

    // Fetch the now-confirmed transaction's logs directly — no race, since
    // this transaction has already landed and its logs already exist (unlike
    // a live `logsSubscribe` subscription, which can miss events broadcast
    // before the subscription handshake finishes connecting).
    let logs: string[] = [];
    let innerInstructions: NaclacInnerInstruction[] | undefined;
    let logsError: Error | undefined;
    try {
      const txResult = await rpc
        .getTransaction(signature, {
          commitment: commitment === "finalized" ? "finalized" : "confirmed",
          maxSupportedTransactionVersion: 1,
        })
        .send();
      logs = (txResult?.meta?.logMessages as string[] | undefined) ?? [];
      innerInstructions = innerInstructionsFromKitTransaction(txResult as any);
    } catch (err) {
      logsError = err instanceof Error ? err : new Error(String(err));
    }

    const [eventAuthority] = await getProgramDerivedAddress({
      programAddress: this.programId,
      seeds: [new TextEncoder().encode("__event_authority")],
    });
    return {
      signature,
      logs,
      innerInstructions,
      logsError,
      parseEvents: <T = any>(eventName: string) => {
        if (logsError) {
          throw new Error(
            `[Naclac] Cannot parse events: fetching transaction ${signature} failed: ${logsError.message}`,
          );
        }
        return parseEventsFromTransaction<T>(
          this.idl,
          eventName,
          { logs, innerInstructions, eventAuthority },
          this.isZeroCopy,
        );
      },
    };
  }

  async buildInstruction(): Promise<Instruction<string>> {
    const { data, accountMetas } = await this._buildInstructionMetasAndData();
    return {
      programAddress: this.programId,
      accounts: accountMetas as any,
      data,
    };
  }
}
