import { assertEquals } from "@std/assert";
import { normalizeReactions, reactionOperation } from "../src/reactions.ts";

const A = "u" + "a".repeat(32);
const B = "u" + "b".repeat(32);
const C = "c" + "c".repeat(32);

Deno.test("keeps each person's latest standard reaction", () => {
  const out = normalizeReactions([
    {
      fromUserMid: A,
      atMillis: 1,
      reactionType: { predefinedReactionType: 2 },
    },
    {
      fromUserMid: A,
      atMillis: 5,
      reactionType: { predefinedReactionType: "LOVE" },
    },
    {
      fromUserMid: B,
      atMillis: 3,
      reactionType: { predefinedReactionType: 7 },
    },
    { fromUserMid: B, atMillis: 9, reactionType: { paidReactionType: {} } },
  ]);
  assertEquals(out, [
    { kind: "OMG", from: B, at: 3 },
    { kind: "LOVE", from: A, at: 5 },
  ]);
});

Deno.test("reads reaction push operations", () => {
  assertEquals(
    reactionOperation({
      type: "NOTIFIED_SEND_REACTION",
      param1: "123",
      param2: JSON.stringify({
        chatMid: C,
        curr: { predefinedReactionType: 4 },
      }),
      param3: B,
    }, A),
    { chatMid: C, messageId: "123", from: B, kind: "FUN" },
  );
  assertEquals(
    reactionOperation({
      type: "SEND_REACTION",
      param1: "123",
      param2: JSON.stringify({ chatMid: C, curr: null }),
    }, A),
    { chatMid: C, messageId: "123", from: A, kind: null },
  );
});
