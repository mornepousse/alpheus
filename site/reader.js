// The doc reader's pure rules: which pages exist, where a link goes, what a
// heading's id is, how Markdown becomes safe HTML. No DOM access here: the page
// glue is docs-page.js, and node --test imports this file directly.
import { GROUPS } from "./docs.js";
import { Marked } from "./vendor/marked.esm.js";

// With a trailing slash: check.sh reads a URL up to its closing quote and wants the repository's path after the host.
const REPO = "https://github.com/mornepousse/alpheus/";
const RAW = "https://raw.githubusercontent.com/mornepousse/alpheus/";

export const rawUrl = (tag, repoPath) => `${RAW}${tag}/${repoPath}`;
export const blobUrl = (tag, repoPath) => `${REPO}blob/${tag}/${repoPath}`;

// The manifest entry of a page path, or null: an exact match, nothing else.
export function pageEntry(p) {
  if (typeof p !== "string" || p === "") return null;
  for (const group of GROUPS) {
    for (const page of group.pages) {
      if (page.path === p) return { path: page.path, title: page.title, group: group.title };
    }
  }
  return null;
}

// The repo-relative path `href` names from the file `fromPath`; null when it
// climbs above the repository root.
export function resolve(fromPath, href) {
  const parts = fromPath.split("/");
  parts.pop();
  for (const seg of href.split("/")) {
    if (seg === "" || seg === ".") continue;
    if (seg === "..") {
      if (parts.length === 0) return null;
      parts.pop();
    } else {
      parts.push(seg);
    }
  }
  return parts.join("/");
}

const SCHEME = /^[a-z][a-z0-9+.-]*:/i;
const SAFE_LINK = /^(https?|mailto):/i;
// Browsers ignore spaces and control characters inside a scheme (java\tscript:).
const bare = (u) => u.replace(/[\x00-\x20]/g, "");

export function rewriteHref(fromPath, href, tag) {
  if (href.startsWith("#")) return href;
  if (SCHEME.test(bare(href))) return SAFE_LINK.test(bare(href)) ? href : "#";
  const hash = href.indexOf("#");
  const target = hash < 0 ? href : href.slice(0, hash);
  const fragment = hash < 0 ? "" : href.slice(hash);
  const path = resolve(fromPath, target.split("?")[0]);
  if (path === null) return `${REPO}tree/${tag}`;
  if (path === "docs/README.md" || path === "docs/features/README.md") return "docs.html";
  if (path.startsWith("docs/") && path.endsWith(".md")) {
    const page = path.slice("docs/".length);
    if (pageEntry(page)) return `docs.html?p=${page}${fragment}`;
  }
  return blobUrl(tag, path) + fragment;
}

// The prefix is tested on the URL as the browser resolves it, so dot segments cannot climb out.
function pinnedRaw(src, tag) {
  try {
    return new URL(src).href.startsWith(`${RAW}${tag}/`);
  } catch {
    return false;
  }
}

export function rewriteSrc(fromPath, src, tag) {
  // Only the pinned raw files load; any other absolute image is dropped (its alt text shows).
  if (SCHEME.test(bare(src))) return pinnedRaw(bare(src), tag) ? src : "";
  const path = resolve(fromPath, src);
  return path === null ? `${REPO}tree/${tag}` : rawUrl(tag, path);
}

// A GitHub-style slug maker: one per page, so repeated headings get -1, -2.
export function slugger() {
  const seen = new Map();
  return (text) => {
    const base = text
      .toLowerCase()
      .replace(/[^\p{L}\p{N} _-]/gu, "")
      .replace(/ /g, "-");
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    return n === 0 ? base : `${base}-${n}`;
  };
}

const escapeHtml = (s) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

const marked = new Marked({
  gfm: true,
  renderer: {
    // Raw HTML in the docs is shown as text, but <br> (tables use it).
    html({ text }) {
      // A token of only <br> tags and whitespace (a block of them) keeps its breaks.
      return /^(\s*<br\s*\/?>)+\s*$/i.test(text) ? text.replace(/<br\s*\/?>/gi, "<br>") : escapeHtml(text);
    },
  },
});

export const render = (md) => marked.parse(md);

// A page's text, or a rejection: a bad status, or no answer within the timeout
// (a hanging network must end in the failure line, not in "Loading…").
export const FETCH_TIMEOUT_MS = 15000;
export async function fetchText(url, fetchFn = fetch, timeoutMs = FETCH_TIMEOUT_MS) {
  const res = await fetchFn(url, { signal: AbortSignal.timeout(timeoutMs) });
  if (!res.ok) throw new Error("status");
  return res.text();
}

export function failureHtml(path, tag) {
  const url = blobUrl(tag, "docs/" + path);
  return `This page could not be loaded. Read it on <a href="${url}">GitHub at ${tag}</a>.`;
}
