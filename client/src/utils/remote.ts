/**
 * Sending an already-signed transaction to an RPC URL other than the provider's,
 * such as a rollup endpoint, shared by the Kit and legacy builders' `sendTo`.
 */

export interface SendToOptions {
  confirm?: boolean;
  timeoutMs?: number;
  skipPreflight?: boolean;
}

async function remoteRpc(url: string, method: string, params: unknown[]): Promise<any> {
  const response = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
  });
  return response.json();
}

async function transactionLogs(url: string, signature: string): Promise<string[]> {
  try {
    const response = await remoteRpc(url, "getTransaction", [
      signature,
      { encoding: "json", commitment: "confirmed", maxSupportedTransactionVersion: 1 },
    ]);
    return response?.result?.meta?.logMessages ?? [];
  } catch {
    return [];
  }
}

function failure(message: string, logs: string[]): Error {
  const error = new Error(logs.length === 0 ? message : `${message}\nLogs:\n${logs.join("\n")}`);
  (error as any).context = { logs };
  return error;
}

/**
 * Sends `base64Tx` to `url`. Preflight is skipped unless `opts.skipPreflight`
 * is `false`. With `opts.confirm`, polls until the transaction is confirmed or
 * `opts.timeoutMs` passes. A failure goes through `translate`, which names the
 * program error, and carries the transaction's logs when the node has them.
 */
export async function sendToRemote(
  url: string,
  base64Tx: string,
  opts: SendToOptions,
  translate: (error: Error) => never,
): Promise<string> {
  const sent = await remoteRpc(url, "sendTransaction", [
    base64Tx,
    { encoding: "base64", skipPreflight: opts.skipPreflight ?? true },
  ]);
  if (sent.error) {
    const logs: string[] = Array.isArray(sent.error?.data?.logs) ? sent.error.data.logs : [];
    return translate(failure(`[Naclac] Remote RPC error: ${JSON.stringify(sent.error)}`, logs));
  }

  const signature = sent.result as string;
  if (!opts.confirm) return signature;

  const timeoutMs = opts.timeoutMs ?? 30000;
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, 1000));
    const statuses = await remoteRpc(url, "getSignatureStatuses", [
      [signature],
      { searchTransactionHistory: true },
    ]);
    const status = statuses?.result?.value?.[0];

    if (status?.err) {
      const logs = await transactionLogs(url, signature);
      return translate(
        failure(
          `[Naclac] tx failed on-chain: ${JSON.stringify(status.err)} | sig: ${signature}`,
          logs,
        ),
      );
    }
    if (status?.confirmationStatus === "confirmed" || status?.confirmationStatus === "finalized") {
      return signature;
    }
  }
  throw new Error(`[Naclac] Transaction confirmation timed out after ${timeoutMs}ms`);
}
