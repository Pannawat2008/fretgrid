/**
 * FRETGRID Optional CORS Proxy (Cloudflare Worker)
 *
 * Bridges browser POST requests from static GitHub Pages sites (like
 * https://pannawat2008.github.io/fretgrid/) to AI providers whose POST
 * endpoints omit Access-Control-Allow-Origin headers (e.g. CheaperInference).
 *
 * Deploy free on Cloudflare Workers:
 *   npm i -g wrangler
 *   wrangler deploy workers/cors-proxy.js --name fretgrid-cors-proxy --compatibility-date 2025-01-01
 *
 * Then paste your worker URL into FRETGRID -> 06 SONG AI -> CORS Proxy URL:
 *   https://fretgrid-cors-proxy.<your-subdomain>.workers.dev/?url=
 */

const ALLOWED_HOSTS = new Set([
  "api.cheaperinference.com",
  "api.openai.com",
  "openrouter.ai",
  "generativelanguage.googleapis.com",
  "api.anthropic.com",
  "api.replicate.com",
  "replicate.delivery",
  "pbxt.replicate.delivery",
]);

const CORS_HEADERS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
  "Access-Control-Allow-Headers":
    "Authorization, X-Api-Key, X-Goog-Api-Key, Content-Type, HTTP-Referer, X-Title, Prefer",
  "Access-Control-Max-Age": "86400",
};

export default {
  async fetch(request) {
    if (request.method === "OPTIONS") {
      return new Response(null, { status: 204, headers: CORS_HEADERS });
    }

    const reqUrl = new URL(request.url);
    const targetRaw = reqUrl.searchParams.get("url");
    if (!targetRaw) {
      return new Response(
        JSON.stringify({ error: "Missing ?url=<encoded-target-url> query param" }),
        { status: 400, headers: { ...CORS_HEADERS, "Content-Type": "application/json" } }
      );
    }

    let target;
    try {
      target = new URL(targetRaw);
    } catch {
      return new Response(JSON.stringify({ error: "Invalid target URL" }), {
        status: 400,
        headers: { ...CORS_HEADERS, "Content-Type": "application/json" },
      });
    }

    if (target.protocol !== "https:" || !ALLOWED_HOSTS.has(target.hostname)) {
      return new Response(
        JSON.stringify({ error: `Host not in allowlist: ${target.hostname}` }),
        { status: 403, headers: { ...CORS_HEADERS, "Content-Type": "application/json" } }
      );
    }

    const forwardHeaders = new Headers();
    for (const h of [
      "authorization",
      "x-api-key",
      "x-goog-api-key",
      "content-type",
      "http-referer",
      "x-title",
      "prefer",
    ]) {
      const val = request.headers.get(h);
      if (val) forwardHeaders.set(h, val);
    }

    const upstream = await fetch(target.toString(), {
      method: request.method,
      headers: forwardHeaders,
      body: request.method === "GET" || request.method === "HEAD" ? undefined : request.body,
    });

    const respHeaders = new Headers(upstream.headers);
    for (const [k, v] of Object.entries(CORS_HEADERS)) {
      respHeaders.set(k, v);
    }
    return new Response(upstream.body, {
      status: upstream.status,
      statusText: upstream.statusText,
      headers: respHeaders,
    });
  },
};
