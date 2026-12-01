/**
 * LINE emoji (sticon) segments and URL link previews.
 *
 * Sticons: LINE text messages carry emoji as private-use code points
 * (U+100000–U+10FFFF) plus `contentMetadata.REPLACE`, a JSON document whose
 * `sticon.resources[]` entries map UTF-16 ranges [S, E) of the text to a
 * `productId` / `sticonId` image on the sticon CDN.
 *
 * Link previews: Open Graph tags (or YouTube oEmbed) fetched directly from
 * the linked site — never through LINE servers, so this adds no LINE API load.
 */
import { join } from "@std/path";
import {
  boundedDownload,
  IMAGE_MAX_BYTES,
  METADATA_MAX_BYTES,
} from "./safe_download.ts";
import { atomicWriteTextFile, ensurePrivateDir } from "./storage.ts";

type Json = Record<string, unknown>;

export type Sticon = { productId: string; sticonId: string };

export type TextSegment =
  | { kind: "text"; text: string }
  | {
    kind: "sticon";
    productId: string;
    sticonId: string;
    /** Readable fallback like "(disbelief)". */
    alt: string;
    path: string | null;
  };

const PUA_RE = /[\u{100000}-\u{10FFFF}]/gu;

/** Strip LINE private-use emoji code points, keeping the keyword. */
export function stripPua(text: string): string {
  return text.replace(PUA_RE, "");
}

function altFor(raw: string): string {
  const word = stripPua(raw).trim();
  return word ? `(${word})` : "(emoji)";
}

function parseReplace(meta: Record<string, string>): Array<
  { s: number; e: number; productId: string; sticonId: string }
> {
  const raw = meta.REPLACE;
  if (!raw) return [];
  try {
    const doc = JSON.parse(raw) as {
      sticon?: { resources?: Array<Record<string, unknown>> };
    };
    const out: Array<
      { s: number; e: number; productId: string; sticonId: string }
    > = [];
    for (const r of doc.sticon?.resources ?? []) {
      const s = Number(r.S);
      const e = Number(r.E);
      const productId = String(r.productId ?? "");
      const sticonId = String(r.sticonId ?? "");
      if (
        Number.isFinite(s) && Number.isFinite(e) && e > s && productId &&
        sticonId
      ) {
        out.push({ s, e, productId, sticonId });
      }
    }
    return out.sort((a, b) => a.s - b.s);
  } catch {
    return [];
  }
}

export function createRichText(opts: { cacheDir: string }) {
  const sticonDir = join(opts.cacheDir, "sticons");
  const linkDir = join(opts.cacheDir, "link-previews");
  let dirsReady: Promise<void> | null = null;
  const ensureDirs = () =>
    dirsReady ??= (async () => {
      await ensurePrivateDir(sticonDir);
      await ensurePrivateDir(linkDir);
    })();

  // ---------------------------------------------------------------- sticons

  const sticonInflight = new Map<string, Promise<string | null>>();
  const sticonMissing = new Set<string>();

  function sticonUrls(s: Sticon): string[] {
    const base =
      `https://stickershop.line-scdn.net/sticonshop/v1/sticon/${s.productId}`;
    return [
      `${base}/android/${s.sticonId}.png`,
      `${base}/iPhone/${s.sticonId}.png`,
      `${base}/iPhone/${s.sticonId}@2x.png`,
    ];
  }

  function ensureSticon(s: Sticon): Promise<string | null> {
    const safe = (v: string) => v.replace(/[^A-Za-z0-9_-]/g, "");
    const key = `${safe(s.productId)}_${safe(s.sticonId)}`;
    if (!key || sticonMissing.has(key)) return Promise.resolve(null);
    const existing = sticonInflight.get(key);
    if (existing) return existing;
    const job = (async () => {
      await ensureDirs();
      const path = join(sticonDir, `${key}.png`);
      try {
        const st = await Deno.stat(path);
        if (st.isFile && st.size > 0) return path;
      } catch { /* not cached */ }
      for (const url of sticonUrls(s)) {
        try {
          const download = await boundedDownload(url, IMAGE_MAX_BYTES, 8000);
          if (!download) continue;
          const bytes = download.bytes;
          if (bytes.length < 8) continue;
          await Deno.writeFile(path, bytes, { mode: 0o600 });
          return path;
        } catch { /* try next */ }
      }
      sticonMissing.add(key);
      return null;
    })();
    sticonInflight.set(key, job);
    job.finally(() => sticonInflight.delete(key));
    return job;
  }

  /**
   * Split a text message into text / sticon segments. Returns null when the
   * message has no sticon metadata (plain text path stays unchanged).
   * `plain` is the text with sticons rendered as "(keyword)" for previews.
   */
  async function segment(
    text: string,
    meta: Record<string, string>,
  ): Promise<{ plain: string; segments: TextSegment[] } | null> {
    const ranges = parseReplace(meta);
    if (!ranges.length) {
      if (!PUA_RE.test(text)) return null;
      PUA_RE.lastIndex = 0;
      // Emoji without metadata: keep the keyword readable.
      return { plain: stripPua(text), segments: [] };
    }
    const segments: TextSegment[] = [];
    let cursor = 0;
    const paths = await Promise.all(ranges.map((r) => ensureSticon(r)));
    ranges.forEach((r, i) => {
      if (r.s < cursor || r.e > text.length) return;
      if (r.s > cursor) {
        segments.push({
          kind: "text",
          text: stripPua(text.slice(cursor, r.s)),
        });
      }
      segments.push({
        kind: "sticon",
        productId: r.productId,
        sticonId: r.sticonId,
        alt: altFor(text.slice(r.s, r.e)),
        path: paths[i],
      });
      cursor = r.e;
    });
    if (cursor < text.length) {
      segments.push({ kind: "text", text: stripPua(text.slice(cursor)) });
    }
    const merged = segments.filter((s) => s.kind !== "text" || s.text !== "");
    const plain = merged
      .map((s) => s.kind === "text" ? s.text : s.alt)
      .join("");
    return { plain, segments: merged };
  }

  // ----------------------------------------------------------- link preview

  const UA = "Mozilla/5.0 (compatible; line-gtk-link-preview/0.1)";
  const MAX_HTML = 768 * 1024;
  const MAX_IMAGE = 4 * 1024 * 1024;
  const previewMem = new Map<string, Json>();
  const previewInflight = new Map<string, Promise<Json>>();
  let active = 0;
  const waiters: Array<() => void> = [];

  async function withSlot<T>(fn: () => Promise<T>): Promise<T> {
    if (active >= 3) await new Promise<void>((r) => waiters.push(r));
    active++;
    try {
      return await fn();
    } finally {
      active--;
      // LIFO: the UI builds rows oldest -> newest, so the most recent request
      // is the newest message (bottom of the chat, what the user sees first).
      waiters.pop()?.();
    }
  }

  async function hashKey(url: string): Promise<string> {
    const digest = await crypto.subtle.digest(
      "SHA-256",
      new TextEncoder().encode(url),
    );
    return Array.from(new Uint8Array(digest).slice(0, 16))
      .map((b) => b.toString(16).padStart(2, "0"))
      .join("");
  }

  /** Refuse obviously local / private targets (a message could point at them). */
  function allowedUrl(raw: string): URL | null {
    let u: URL;
    try {
      u = new URL(raw);
    } catch {
      return null;
    }
    if (u.protocol !== "https:" && u.protocol !== "http:") return null;
    const h = u.hostname.toLowerCase().replace(/^\[|\]$/g, "");
    if (
      h === "localhost" || h.endsWith(".localhost") || h.endsWith(".local") ||
      h.endsWith(".internal") || !h.includes(".") && !h.includes(":")
    ) return null;
    if (/^\d+\.\d+\.\d+\.\d+$/.test(h)) {
      const [a, b] = h.split(".").map(Number);
      if (
        a === 0 || a === 10 || a === 127 || (a === 169 && b === 254) ||
        (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168) ||
        (a === 100 && b >= 64 && b <= 127) || a >= 224
      ) return null;
    }
    if (h.includes(":")) {
      if (
        h === "::1" || h === "::" || h.startsWith("fc") || h.startsWith("fd") ||
        h.startsWith("fe80") || h.startsWith("::ffff:")
      ) return null;
    }
    return u;
  }

  async function readCapped(r: Response, cap: number): Promise<Uint8Array> {
    const reader = r.body?.getReader();
    if (!reader) return new Uint8Array();
    const chunks: Uint8Array[] = [];
    let size = 0;
    while (size < cap) {
      const { done, value } = await reader.read();
      if (done || !value) break;
      chunks.push(value);
      size += value.length;
    }
    await reader.cancel().catch(() => {});
    const out = new Uint8Array(Math.min(size, cap));
    let off = 0;
    for (const c of chunks) {
      const take = Math.min(c.length, out.length - off);
      out.set(c.subarray(0, take), off);
      off += take;
      if (off >= out.length) break;
    }
    return out;
  }

  function decodeEntities(s: string): string {
    return s
      .replace(/&#x([0-9a-f]+);/gi, (_, h) => safeCp(parseInt(h, 16)))
      .replace(/&#(\d+);/g, (_, d) => safeCp(parseInt(d, 10)))
      .replace(/&quot;/g, '"')
      .replace(/&apos;|&#39;/g, "'")
      .replace(/&lt;/g, "<")
      .replace(/&gt;/g, ">")
      .replace(/&nbsp;/g, " ")
      .replace(/&amp;/g, "&");
  }
  function safeCp(cp: number): string {
    try {
      return String.fromCodePoint(cp);
    } catch {
      return "";
    }
  }

  function decodeHtml(bytes: Uint8Array, contentType: string): string {
    let charset = /charset=([\w-]+)/i.exec(contentType)?.[1];
    if (!charset) {
      const head = new TextDecoder("latin1").decode(bytes.subarray(0, 4096));
      charset = /<meta[^>]+charset=["']?([\w-]+)/i.exec(head)?.[1];
    }
    try {
      return new TextDecoder(charset || "utf-8").decode(bytes);
    } catch {
      return new TextDecoder("utf-8").decode(bytes);
    }
  }

  function metaTags(html: string): Map<string, string> {
    const out = new Map<string, string>();
    const headEnd = html.search(/<\/head>/i);
    const head = headEnd > 0 ? html.slice(0, headEnd) : html.slice(0, 200_000);
    for (const m of head.matchAll(/<meta\b[^>]*>/gi)) {
      const tag = m[0];
      const key = /\b(?:property|name)\s*=\s*["']([^"']+)["']/i.exec(tag)?.[1];
      const content = /\bcontent\s*=\s*(?:"([^"]*)"|'([^']*)')/i.exec(tag);
      if (!key || !content) continue;
      const k = key.toLowerCase();
      if (!out.has(k)) {
        out.set(k, decodeEntities(content[1] ?? content[2] ?? ""));
      }
    }
    const title = /<title[^>]*>([^<]*)<\/title>/i.exec(head)?.[1];
    if (title && !out.has("title")) out.set("title", decodeEntities(title));
    return out;
  }

  function clip(s: string | undefined, n: number): string {
    const t = (s ?? "").replace(/\s+/g, " ").trim();
    return t.length > n ? `${t.slice(0, n - 1)}…` : t;
  }

  function youtubeId(u: URL): string | null {
    const h = u.hostname.replace(/^www\.|^m\./, "");
    if (h === "youtu.be") return u.pathname.slice(1).split("/")[0] || null;
    if (h === "youtube.com" || h === "music.youtube.com") {
      if (u.pathname === "/watch") return u.searchParams.get("v");
      const m = /^\/(?:shorts|live|embed)\/([\w-]+)/.exec(u.pathname);
      if (m) return m[1];
    }
    return null;
  }

  async function saveImage(
    imageUrl: string | undefined,
    base: URL,
    key: string,
  ): Promise<string | null> {
    if (!imageUrl) return null;
    let abs: URL | null;
    try {
      abs = allowedUrl(new URL(imageUrl, base).toString());
    } catch {
      abs = null;
    }
    if (!abs) return null;
    try {
      const r = await fetch(abs, {
        headers: { "user-agent": UA },
        signal: AbortSignal.timeout(10_000),
      });
      const ct = r.headers.get("content-type") ?? "";
      if (!r.ok || !/^image\/(png|jpe?g|gif|webp)/i.test(ct)) {
        await r.body?.cancel();
        return null;
      }
      const bytes = await readCapped(r, MAX_IMAGE + 1);
      if (bytes.length > MAX_IMAGE || bytes.length < 64) return null;
      const ext = /png/i.test(ct)
        ? "png"
        : /gif/i.test(ct)
        ? "gif"
        : /webp/i.test(ct)
        ? "webp"
        : "jpg";
      const path = join(linkDir, `${key}.${ext}`);
      await Deno.writeFile(path, bytes, { mode: 0o600 });
      return path;
    } catch {
      return null;
    }
  }

  async function fetchPreview(rawUrl: string, key: string): Promise<Json> {
    const u = allowedUrl(rawUrl);
    if (!u) return { url: rawUrl, failed: true };

    const yt = youtubeId(u);
    if (yt) {
      try {
        const download = await boundedDownload(
          `https://www.youtube.com/oembed?format=json&url=${
            encodeURIComponent(`https://www.youtube.com/watch?v=${yt}`)
          }`,
          METADATA_MAX_BYTES,
          8000,
        );
        if (download) {
          const j = JSON.parse(
            new TextDecoder().decode(download.bytes),
          ) as Record<string, string>;
          const imagePath = await saveImage(
            `https://i.ytimg.com/vi/${encodeURIComponent(yt)}/hqdefault.jpg`,
            u,
            key,
          );
          return {
            url: rawUrl,
            title: clip(j.title, 160),
            description: clip(j.author_name, 120),
            siteName: "YouTube",
            imagePath,
            video: true,
          };
        }
      } catch { /* fall back to OG */ }
    }

    const r = await fetch(u, {
      headers: {
        "user-agent": UA,
        "accept": "text/html,application/xhtml+xml;q=0.9,*/*;q=0.5",
        "accept-language": "zh-TW,zh;q=0.9,en;q=0.7",
      },
      redirect: "follow",
      signal: AbortSignal.timeout(10_000),
    });
    const finalUrl = allowedUrl(r.url || u.toString()) ?? u;
    const ct = r.headers.get("content-type") ?? "";
    if (!r.ok || !/html|xml/i.test(ct)) {
      await r.body?.cancel();
      return { url: rawUrl, failed: true };
    }
    const html = decodeHtml(await readCapped(r, MAX_HTML), ct);
    const tags = metaTags(html);
    const title = clip(
      tags.get("og:title") ?? tags.get("twitter:title") ?? tags.get("title"),
      160,
    );
    const description = clip(
      tags.get("og:description") ?? tags.get("twitter:description") ??
        tags.get("description"),
      200,
    );
    const siteName = clip(
      tags.get("og:site_name") ?? finalUrl.hostname.replace(/^www\./, ""),
      60,
    );
    if (!title && !description) return { url: rawUrl, failed: true };
    const imagePath = await saveImage(
      tags.get("og:image") ?? tags.get("og:image:url") ??
        tags.get("twitter:image"),
      finalUrl,
      key,
    );
    return { url: rawUrl, title, description, siteName, imagePath };
  }

  /** Cached (memory → disk → network) preview for one URL. */
  function linkPreview(url: string): Promise<Json> {
    const mem = previewMem.get(url);
    if (mem) return Promise.resolve(mem);
    const running = previewInflight.get(url);
    if (running) return running;
    const job = (async () => {
      await ensureDirs();
      const key = await hashKey(url);
      const jsonPath = join(linkDir, `${key}.json`);
      try {
        const cached = JSON.parse(await Deno.readTextFile(jsonPath)) as Json;
        const age = Date.now() - Number(cached.at ?? 0);
        // Failures retry after 6 h; successes are kept for 14 days.
        const ttl = cached.failed ? 6 * 3600_000 : 14 * 86400_000;
        const imgOk = !cached.imagePath ||
          await Deno.stat(String(cached.imagePath)).then(
            () => true,
            () => false,
          );
        if (age < ttl && imgOk) {
          previewMem.set(url, cached);
          return cached;
        }
      } catch { /* not cached */ }
      let result: Json;
      try {
        result = await withSlot(() => fetchPreview(url, key));
      } catch {
        result = { url, failed: true };
      }
      result.at = Date.now();
      previewMem.set(url, result);
      try {
        await atomicWriteTextFile(jsonPath, JSON.stringify(result));
      } catch { /* best effort */ }
      return result;
    })();
    previewInflight.set(url, job);
    job.finally(() => previewInflight.delete(url));
    return job;
  }

  return { segment, linkPreview, stripPua };
}
