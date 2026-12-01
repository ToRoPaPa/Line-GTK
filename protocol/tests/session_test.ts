import { assertEquals } from "@std/assert";
import { isTransientFailure, restoreWithRetry } from "../src/session.ts";

Deno.test("network and server failures are transient", () => {
  assertEquals(isTransientFailure(new TypeError("fetch failed")), true);
  assertEquals(
    isTransientFailure(new Error("dns error: failed to lookup address")),
    true,
  );
  assertEquals(isTransientFailure(new Error("LINE_HTTP_503")), true);
});

Deno.test("token failures are not retried", () => {
  assertEquals(isTransientFailure(new Error("AUTHENTICATION_FAILED")), false);
  assertEquals(
    isTransientFailure(new Error("V3_TOKEN_CLIENT_LOGGED_OUT fetch failed")),
    false,
  );
  assertEquals(isTransientFailure(new Error("something else")), false);
});

Deno.test("restoreWithRetry stops on a non-transient failure", async () => {
  let calls = 0;
  const err = await restoreWithRetry(() => {
    calls++;
    return Promise.reject(new Error("AUTHENTICATION_FAILED"));
  }, () => {}).catch((e) => e);
  assertEquals(calls, 1);
  assertEquals((err as Error).message, "AUTHENTICATION_FAILED");
});
