// The doc reader's pure rules: page lookup, links, slugs, rendering, failure line.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  pageEntry,
  resolve,
  rewriteHref,
  rewriteSrc,
  slugger,
  render,
  rawUrl,
  blobUrl,
  failureHtml,
  fetchText,
} from "../../site/reader.js";

const TAG = "v0.4.8";
const f = "docs/features/bar.md";
const GH = "https://github.com/mornepousse/alpheus";

test("pageEntry matches the manifest exactly", () => {
  assert.equal(pageEntry("features/bar.md").title, "Bar");
  for (const p of ["../../etc/passwd", "https://x/y.md", "features/nope.md", "", null, undefined, "decisions.md"]) {
    assert.equal(pageEntry(p), null, String(p));
  }
});

test("resolve collapses dots and refuses to climb out", () => {
  assert.equal(resolve(f, "../configuration.md"), "docs/configuration.md");
  assert.equal(resolve(f, "./x.md"), "docs/features/x.md");
  assert.equal(resolve(f, "../../crates/a/b.rs"), "crates/a/b.rs");
  assert.equal(resolve(f, "../../../x"), null);
});

test("rewriteHref sends each link to the right place", () => {
  assert.equal(rewriteHref(f, "../configuration.md#style", TAG), "docs.html?p=configuration.md#style");
  assert.equal(rewriteHref(f, "launcher.md", TAG), "docs.html?p=features/launcher.md");
  assert.equal(rewriteHref(f, "README.md", TAG), "docs.html");
  assert.equal(rewriteHref("docs/cli.md", "features/README.md#in-the-bar", TAG), "docs.html");
  assert.equal(rewriteHref(f, "../decisions.md#x", TAG), `${GH}/blob/v0.4.8/docs/decisions.md#x`);
  assert.equal(
    rewriteHref(f, "../../crates/shell/alpheus-daemon/src/features/bar/mod.rs", TAG),
    `${GH}/blob/v0.4.8/crates/shell/alpheus-daemon/src/features/bar/mod.rs`,
  );
  assert.equal(rewriteHref(f, "#configuration", TAG), "#configuration");
  assert.equal(rewriteHref(f, "https://example.org/a", TAG), "https://example.org/a");
  assert.equal(rewriteHref(f, "mailto:a@b", TAG), "mailto:a@b");
  assert.equal(rewriteHref(f, "../../../../etc", TAG), `${GH}/tree/v0.4.8`);
});

test("rewriteSrc points images at the tag", () => {
  assert.equal(
    rewriteSrc(f, "../images/bar.png", TAG),
    "https://raw.githubusercontent.com/mornepousse/alpheus/v0.4.8/docs/images/bar.png",
  );
  const own = "https://raw.githubusercontent.com/mornepousse/alpheus/v0.4.8/docs/images/bar.png";
  assert.equal(rewriteSrc(f, own, TAG), own);
});

test("an image from any other host or tag loads nothing (the alt text shows)", () => {
  for (const u of [
    "https://example.org/i.png",
    "http://example.org/i.png",
    "https://raw.githubusercontent.com/mornepousse/alpheus/main/docs/images/bar.png",
    "https://raw.githubusercontent.com/someone/alpheus/v0.4.8/a.png",
    "https://raw.githubusercontent.com/mornepousse/alpheus/v0.4.80/a.png",
    "https://raw.githubusercontent.com/mornepousse/alpheus/v0.4.8/../../../other/repo/x.png",
    "https://raw.githubusercontent.com/mornepousse/alpheus/v0.4.8/%2e%2e/main/x.png",
  ]) {
    assert.equal(rewriteSrc(f, u, TAG), "", u);
  }
});

test("urls", () => {
  assert.equal(rawUrl(TAG, "docs/a.md"), "https://raw.githubusercontent.com/mornepousse/alpheus/v0.4.8/docs/a.md");
  assert.equal(blobUrl(TAG, "docs/a.md"), `${GH}/blob/v0.4.8/docs/a.md`);
});

test("slugs follow GitHub, duplicates get a counter", () => {
  const s = slugger();
  assert.equal(s("Presets"), "presets");
  assert.equal(s("theme.toml"), "themetoml");
  assert.equal(s("Where the files are and when they are read"), "where-the-files-are-and-when-they-are-read");
  assert.equal(s("[bindings.<module>]"), "bindingsmodule");
  assert.equal(s("Tools, [[tools.category]]"), "tools-toolscategory");
  assert.equal(s("Presets"), "presets-1");
  assert.equal(s("Presets"), "presets-2");
});

test("render escapes raw HTML except br", () => {
  assert.ok(render("a<br>b").includes("<br>"));
  assert.ok(render("a<BR/>b").includes("<br>"));
  const x = render("x <script>alert(1)</script>");
  assert.ok(x.includes("&lt;script&gt;"));
  assert.ok(!x.includes("<script"));
  assert.ok(!render("<img src=x onerror=y>").includes("<img"));
  assert.ok(render("| a |\n|---|\n| b<br>c |").includes("<td>b<br>c</td>"));
});

test("failureHtml names the file on GitHub", () => {
  const h = failureHtml("features/bar.md", TAG);
  assert.ok(h.includes("blob/v0.4.8/docs/features/bar.md"));
  assert.ok(h.includes("could not be loaded"));
});

test("only http, https and mailto links pass; other schemes become #", () => {
  for (const h of ["javascript:alert(1)", "JavaScript:x", "data:text/html,x", "vbscript:x", " javascript:x"]) {
    assert.equal(rewriteHref(f, h, TAG), "#", h);
  }
  assert.equal(rewriteHref(f, "HTTPS://example.org/a", TAG), "HTTPS://example.org/a");
});

test("only the pinned raw images pass; every other scheme is dropped", () => {
  for (const h of ["javascript:x", "data:image/png;base64,AA", "JavaScript:x"]) {
    assert.equal(rewriteSrc(f, h, TAG), "", h);
  }
});

test("fetchText gives up on a hanging fetch, with the signal it passes", async () => {
  const hang = (_url, opts = {}) =>
    new Promise((_, reject) => opts.signal?.addEventListener("abort", () => reject(opts.signal.reason)));
  // AbortSignal.timeout's timer does not hold the event loop (Node 22): without
  // this one the loop empties before the abort and the runner cancels the file.
  const hold = setTimeout(() => {}, 5000);
  try {
    await assert.rejects(fetchText("https://x/y", hang, 20), { name: "TimeoutError" });
  } finally {
    clearTimeout(hold);
  }
});

test("fetchText returns the body and refuses a bad status", async () => {
  const ok = async () => ({ ok: true, text: async () => "body" });
  assert.equal(await fetchText("u", ok), "body");
  await assert.rejects(fetchText("u", async () => ({ ok: false })));
});

test("a block of only br tags keeps its line breaks; anything else beside them is escaped", () => {
  const out = render("<br>\n<br>\n");
  assert.equal((out.match(/<br>/g) || []).length, 2, out);
  assert.ok(!out.includes("&lt;br"), out);
  const mixed = render("<br>\n<script>x</script>\n");
  assert.ok(!mixed.includes("<script"), mixed);
});
