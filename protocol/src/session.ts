/**
 * Keeping the LINE session alive across restarts and short outages.
 * Ported from TangerineNightmare/line-gtk-super@c1daf19 (based on
 * yu88569/Line-yux@8fa90bf and @62e844e), adapted to this sidecar.
 */

/** Waits between boot restore attempts: about a minute in total. */
export const RESTORE_BACKOFF_MS = [1_000, 2_000, 4_000, 10_000, 20_000, 30_000];

/**
 * Only failures that say nothing about the token are worth retrying: no
 * network yet (Wi-Fi rejoining after resume), DNS, timeouts, 5xx. A rejected
 * or logged-out token fails at once so the login screen appears.
 */
export function isTransientFailure(error: unknown): boolean {
  const text = `${(error as { type?: string })?.type ?? ""} ${
    error instanceof Error
      ? `${error.message} ${String((error as { cause?: unknown }).cause ?? "")}`
      : String(error)
  }`;
  if (/AUTHENTICATION|LOGGED_OUT|INVALID_|NOT_AUTHORIZED|BANNED/i.test(text)) {
    return false;
  }
  return /fetch failed|dns error|name resolution|Connect|connection (reset|refused|closed)|timed? ?out|ECONN|network|status=5\d\d|LINE_HTTP_5\d\d|\b50[234]\b/i
    .test(text);
}

/** Retry session restoration on transient failures, with a bounded backoff. */
export async function restoreWithRetry<T>(
  restore: () => Promise<T>,
  retrying: (attempt: number, waitMs: number, error: unknown) => void,
): Promise<T> {
  for (let attempt = 0;; attempt++) {
    try {
      return await restore();
    } catch (error) {
      if (attempt >= RESTORE_BACKOFF_MS.length || !isTransientFailure(error)) {
        throw error;
      }
      const wait = RESTORE_BACKOFF_MS[attempt];
      retrying(attempt + 1, wait, error);
      await new Promise((r) => setTimeout(r, wait));
    }
  }
}

type TokenSource = {
  authToken?: string;
  base: {
    on(event: "update:authtoken", listener: (token: string) => void): unknown;
  };
};

/**
 * linejs refreshes V3 access tokens while running and announces them with
 * `update:authtoken`. Save each new token so the next start restores with the
 * current one instead of an expired one.
 */
export function persistRefreshedTokens(
  client: TokenSource,
  isActive: () => boolean,
  save: (token: string) => Promise<void>,
): void {
  let last = client.authToken?.trim() ?? "";
  let queue = Promise.resolve();
  client.base.on("update:authtoken", (raw) => {
    const token = typeof raw === "string" ? raw.trim() : "";
    if (!token || token === last || !isActive()) return;
    last = token;
    queue = queue.then(() => isActive() ? save(token) : undefined).catch(
      (error) => console.error("[auth] could not save refreshed token", error),
    );
  });
}
