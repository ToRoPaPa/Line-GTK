type Json = Record<string, unknown>;

export type CachedMessages = { at: number; messages: Json[] };

/**
 * Per-chat message cache that counts invalidations. A history fetch that was
 * already on the wire when a message was sent or pushed returns a list
 * without it; comparing generations lets the fetch skip caching that list.
 */
export class MessageCache extends Map<string, CachedMessages> {
  #generations = new Map<string, number>();

  generation(chatMid: string): number {
    return this.#generations.get(chatMid) ?? 0;
  }

  override delete(chatMid: string): boolean {
    this.#generations.set(chatMid, this.generation(chatMid) + 1);
    return super.delete(chatMid);
  }
}
