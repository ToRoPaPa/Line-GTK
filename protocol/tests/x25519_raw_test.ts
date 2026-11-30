import { assertEquals, assertNotEquals } from "@std/assert";
import { sharedKey } from "npm:curve25519-js@^0.0.4";
import { isClampedScalar, x25519Unclamped } from "../src/x25519_raw.ts";

const hex = (s: string) =>
  Uint8Array.from(s.match(/../g)!.map((b) => parseInt(b, 16)));
const toHex = (b: Uint8Array) =>
  Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");

// Random vector (not real key material). `raw` is a full 256-bit ladder with
// no clamping, `std` is RFC 7748 X25519 of the same inputs.
const SCALAR =
  "ff55052e5285dc37cc92225cb725291e5c8a95677f280c2289f8d86bd1cbefcf";
const U = "d591d884ce78464e245ee5a83aabf64002193e15909fa016b9d21fe2ec68ad15";
const RAW = "1049356d651091b4a86dc59ea5349ed5447e123f30e05cd9322c7398b4a88a76";
const STD = "77a72b598dc1a7b6d882acd2b79fdb6e04e3476a380b6ca6ee5a72ef6040a724";

Deno.test("unclamped X25519 uses every scalar bit", () => {
  assertEquals(isClampedScalar(hex(SCALAR)), false);
  assertEquals(toHex(x25519Unclamped(hex(SCALAR), hex(U))), RAW);
  assertEquals(toHex(sharedKey(hex(SCALAR), hex(U))), STD);
  assertNotEquals(RAW, STD);
});

Deno.test("unclamped X25519 equals RFC X25519 for clamped scalars", () => {
  for (let i = 0; i < 8; i++) {
    const k = crypto.getRandomValues(new Uint8Array(32));
    k[0] &= 248;
    k[31] = (k[31] & 127) | 64;
    const u = sharedKey(
      crypto.getRandomValues(new Uint8Array(32)),
      hex("09".padEnd(64, "0")),
    );
    assertEquals(isClampedScalar(k), true);
    assertEquals(toHex(x25519Unclamped(k, u)), toHex(sharedKey(k, u)));
  }
});
