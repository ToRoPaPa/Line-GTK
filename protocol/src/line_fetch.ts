/**
 * The HTTP transport for LINE requests, with a connection pool we can throw
 * away. A pooled HTTP/2 connection can die without anyone noticing (suspend,
 * a network change, a NAT entry that expired while idle); every request on it
 * then hangs until linejs's 30 s timeout. So the pool is replaced:
 * - on resume and network changes (`resetLineConnections`, from reconnect),
 * - as soon as any request on it times out or fails at the network level,
 * and idle connections are not kept for long.
 */

let client: Deno.HttpClient | null = null;

function current(): Deno.HttpClient {
  client ??= Deno.createHttpClient({ poolIdleTimeout: 60_000 });
  return client;
}

/** Drop every pooled connection (in-flight requests on them fail fast). */
export function resetLineConnections() {
  const old = client;
  client = null;
  try {
    old?.close();
  } catch { /* already closed */ }
}

/** A timeout or network failure, not a deliberate abort or an HTTP error. */
export function isConnectionFailure(error: unknown): boolean {
  const name = (error as { name?: string })?.name ?? "";
  const text = `${error instanceof Error ? error.message : String(error)} ${
    String((error as { cause?: unknown })?.cause ?? "")
  }`;
  return name === "TimeoutError" ||
    /aborted due to timeout|fetch failed|error sending request|connection (reset|refused|closed)|broken pipe|dns error|timed? ?out/i
      .test(text);
}

function dropIfStale(used: Deno.HttpClient, error: unknown) {
  if (client === used && isConnectionFailure(error)) {
    console.error("[net] request failed on a pooled connection; reconnecting");
    resetLineConnections();
  }
}

/** linejs `fetch` option: fetch through the resettable pool. */
export async function lineFetch(
  input: RequestInfo | URL,
  init?: RequestInit,
): Promise<Response> {
  const used = current();
  let res: Response;
  try {
    res = await fetch(input, { ...init, client: used } as RequestInit);
  } catch (error) {
    dropIfStale(used, error);
    throw error;
  }
  if (!res.body) return res;
  // A timeout can also hit while the body streams in; watch that too.
  const reader = res.body.getReader();
  const body = new ReadableStream<Uint8Array>({
    async pull(controller) {
      try {
        const { done, value } = await reader.read();
        if (done) controller.close();
        else controller.enqueue(value);
      } catch (error) {
        dropIfStale(used, error);
        controller.error(error);
      }
    },
    cancel(reason) {
      return reader.cancel(reason);
    },
  });
  return new Response(body, {
    status: res.status,
    statusText: res.statusText,
    headers: res.headers,
  });
}
