/**
 * LINE's six standard message reactions: reading them from messages and
 * push operations, and sending them. Paid LINE emoji reactions are ignored.
 *
 * Reduced from protocol/src/reactions.ts in
 * TangerineNightmare/line-gtk-super (WindyWin/Line-GTK reaction support).
 */

type Json = Record<string, unknown>;

export const PREDEFINED = [
  "NICE",
  "LOVE",
  "FUN",
  "AMAZING",
  "SAD",
  "OMG",
] as const;
export type Predefined = typeof PREDEFINED[number];
export type Reaction = { kind: Predefined; from: string; at: number };

const MAX_REACTIONS = 500;
const user = (mid: unknown): mid is string =>
  typeof mid === "string" && /^u[a-zA-Z0-9_-]{1,128}$/.test(mid);
const chat = (mid: unknown): mid is string =>
  typeof mid === "string" && /^[ucr][a-zA-Z0-9_-]{1,128}$/.test(mid);
const object = (value: unknown): value is Json =>
  !!value && typeof value === "object" && !Array.isArray(value);

/** Thrift enum value (2..7) or name to a predefined reaction. */
export function predefined(value: unknown): Predefined | null {
  if (typeof value === "string" && /^[0-9]+$/.test(value)) {
    value = Number(value);
  }
  if (typeof value === "number") return PREDEFINED[value - 2] ?? null;
  return PREDEFINED.find((name) => name === value) ?? null;
}

function kindOf(reactionType: unknown): Predefined | null {
  if (!object(reactionType)) return null;
  return predefined(reactionType.predefinedReactionType ?? reactionType["1"]);
}

function time(value: unknown): number {
  const n = Number(value);
  return Number.isFinite(n) && n > 0 ? n : 0;
}

/** One reaction per person (their latest), oldest first. */
export function normalizeReactions(raw: unknown): Reaction[] {
  if (!Array.isArray(raw)) return [];
  const byUser = new Map<string, Reaction>();
  for (const item of raw.slice(0, MAX_REACTIONS * 2)) {
    if (!object(item)) continue;
    const from = item.fromUserMid ?? item.from;
    const kind = object(item.reactionType)
      ? kindOf(item.reactionType)
      : predefined(item.kind);
    if (!user(from) || !kind) continue;
    const reaction = { kind, from, at: time(item.atMillis ?? item.at) };
    const known = byUser.get(from);
    if (!known || known.at <= reaction.at) byUser.set(from, reaction);
  }
  return [...byUser.values()].sort((a, b) => a.at - b.at);
}

export type ReactionOperation = {
  chatMid: string;
  messageId: string;
  from: string;
  /** null: the reaction was removed. */
  kind: Predefined | null;
};

/**
 * SEND_REACTION (139) and NOTIFIED_SEND_REACTION (140): param1 is the message
 * id, param2 is JSON `{chatMid, curr}` where `curr` is null when the reaction
 * was removed, and param3 is the person who reacted (140 only).
 */
export function reactionOperation(
  op: { type?: unknown; param1?: unknown; param2?: unknown; param3?: unknown },
  selfMid: string,
): ReactionOperation | null {
  const type = String(op.type);
  const own = type === "139" || type === "SEND_REACTION";
  if (!own && type !== "140" && type !== "NOTIFIED_SEND_REACTION") return null;
  const messageId = String(op.param1 ?? "");
  if (!/^\d+$/.test(messageId)) return null;
  let payload: unknown;
  try {
    payload = JSON.parse(String(op.param2 ?? ""));
  } catch {
    return null;
  }
  if (!object(payload) || !("curr" in payload)) return null;
  const chatMid = payload.chatMid;
  const from = own ? selfMid : op.param3;
  if (!chat(chatMid) || !user(from)) return null;
  if (payload.curr === null || payload.curr === undefined) {
    return { chatMid, messageId, from, kind: null };
  }
  const curr = payload.curr as Json;
  const kind = kindOf(object(curr.reactionType) ? curr.reactionType : curr);
  return kind ? { chatMid, messageId, from, kind } : null;
}
