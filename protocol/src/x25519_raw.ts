/**
 * X25519 exactly as the LINE apps compute it for Letter Sealing group keys.
 *
 * RFC 7748 X25519 "clamps" the private scalar (clears the low 3 bits, clears
 * bit 255, sets bit 254) before the Montgomery ladder. The LINE apps do not:
 * they run the ladder over all 256 bits of the raw scalar. Keys the LINE apps
 * generate are already clamped, so both give the same result for them. A
 * group key generated from raw random bytes (linejs `tryRegisterE2EEGroupKey`,
 * see linejs#301) is not, and then linejs (which clamps) and every LINE app
 * derive different message keys from the same group key.
 */

const P = (1n << 255n) - 19n;
const A24 = 121665n;

function mod(a: bigint): bigint {
  const r = a % P;
  return r < 0n ? r + P : r;
}

function pow(base: bigint, exp: bigint): bigint {
  let result = 1n;
  let b = mod(base);
  let e = exp;
  while (e > 0n) {
    if (e & 1n) result = result * b % P;
    b = b * b % P;
    e >>= 1n;
  }
  return result;
}

function fromLittleEndian(bytes: Uint8Array): bigint {
  let x = 0n;
  for (let i = bytes.length - 1; i >= 0; i--) {
    x = (x << 8n) | BigInt(bytes[i]);
  }
  return x;
}

function toLittleEndian(x: bigint): Uint8Array {
  const out = new Uint8Array(32);
  let v = x;
  for (let i = 0; i < 32; i++) {
    out[i] = Number(v & 0xffn);
    v >>= 8n;
  }
  return out;
}

/** True when the scalar already has the RFC 7748 clamp bits. */
export function isClampedScalar(scalar: Uint8Array): boolean {
  return scalar.length === 32 && (scalar[0] & 7) === 0 &&
    (scalar[31] & 0x80) === 0 && (scalar[31] & 0x40) !== 0;
}

/** Montgomery ladder over all 256 bits of `scalar`, without clamping. */
export function x25519Unclamped(
  scalar: Uint8Array,
  publicKey: Uint8Array,
): Uint8Array {
  if (scalar.length !== 32 || publicKey.length !== 32) {
    throw new Error("x25519: keys must be 32 bytes");
  }
  const k = fromLittleEndian(scalar);
  const x1 = fromLittleEndian(publicKey) & ((1n << 255n) - 1n);
  let x2 = 1n, z2 = 0n, x3 = x1, z3 = 1n, swap = 0n;
  for (let t = 255; t >= 0; t--) {
    const kt = (k >> BigInt(t)) & 1n;
    swap ^= kt;
    if (swap) {
      [x2, x3] = [x3, x2];
      [z2, z3] = [z3, z2];
    }
    swap = kt;
    const a = mod(x2 + z2);
    const aa = a * a % P;
    const b = mod(x2 - z2);
    const bb = b * b % P;
    const e = mod(aa - bb);
    const c = mod(x3 + z3);
    const d = mod(x3 - z3);
    const da = d * a % P;
    const cb = c * b % P;
    x3 = mod((da + cb) * (da + cb));
    z3 = mod(x1 * mod((da - cb) * (da - cb)));
    x2 = aa * bb % P;
    z2 = mod(e * (aa + A24 * e));
  }
  if (swap) {
    [x2, x3] = [x3, x2];
    [z2, z3] = [z3, z2];
  }
  return toLittleEndian(x2 * pow(z2, P - 2n) % P);
}
