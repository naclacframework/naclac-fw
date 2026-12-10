/**
 * The WebSocket URL that goes with a custom RPC URL. It is the same URL with a
 * `ws`/`wss` scheme. An explicit port on `localhost` or `127.0.0.1` moves up
 * by one, the pubsub port convention of local validators (8899 and 8900, or
 * 7799 and 7800 for a local rollup).
 */
export function websocketUrlFor(httpUrl: string): string {
  const wsUrl = httpUrl.replace("https://", "wss://").replace("http://", "ws://");
  const parsed = new URL(wsUrl);
  const isLocal = parsed.hostname === "localhost" || parsed.hostname === "127.0.0.1";
  if (!isLocal || parsed.port === "") return wsUrl;
  parsed.port = String(Number(parsed.port) + 1);
  return parsed.toString();
}
