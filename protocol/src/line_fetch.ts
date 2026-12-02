/**
 * The HTTP transport for LINE requests, with a connection pool we can throw
 * away. After suspend or a network change the pooled HTTP/2 connections are
 * dead, but nothing notices until each request runs into its 30 s timeout;
 * `resetLineConnections` closes them so the next request dials afresh.
 */

let client: Deno.HttpClient | null = null;

function current(): Deno.HttpClient {
  client ??= Deno.createHttpClient({});
  return client;
}

/** linejs `fetch` option: plain fetch through the resettable pool. */
export const lineFetch = (
  input: RequestInfo | URL,
  init?: RequestInit,
): Promise<Response> =>
  fetch(input, { ...init, client: current() } as RequestInit);

/** Drop every pooled connection (in-flight requests on them fail fast). */
export function resetLineConnections() {
  const old = client;
  client = null;
  try {
    old?.close();
  } catch { /* already closed */ }
}
