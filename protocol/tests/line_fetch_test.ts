import { assertEquals } from "@std/assert";
import { isConnectionFailure } from "../src/line_fetch.ts";

Deno.test("timeouts and network errors count as connection failures", () => {
  assertEquals(
    isConnectionFailure(new DOMException("x", "TimeoutError")),
    true,
  );
  assertEquals(
    isConnectionFailure(new Error("The operation was aborted due to timeout")),
    true,
  );
  assertEquals(isConnectionFailure(new TypeError("fetch failed")), true);
});

Deno.test("server rejections and deliberate aborts do not", () => {
  assertEquals(isConnectionFailure(new Error("Not support E2EE")), false);
  assertEquals(
    isConnectionFailure(new DOMException("stopped", "AbortError")),
    false,
  );
});
