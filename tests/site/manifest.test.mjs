// The docs manifest: its groups, its paths, and its coverage of docs/features.
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { GROUPS, TAG, VERSION } from "../../site/docs.js";

const paths = (title) => GROUPS.find((g) => g.title === title).pages.map((p) => p.path);
const all = GROUPS.flatMap((g) => g.pages.map((p) => p.path));

test("the groups come in order", () => {
  assert.deepEqual(GROUPS.map((g) => g.title), [
    "Start",
    "In the bar",
    "Panels and overlays",
    "Behind the scenes",
    "The control center",
    "Cost",
  ]);
});

test("Start and Cost list their pages", () => {
  assert.deepEqual(paths("Start"), ["install.md", "configuration.md", "cli.md", "compositors.md"]);
  assert.deepEqual(paths("Cost"), ["measurements.md", "comparison.md"]);
});

test("every feature page is listed exactly once", () => {
  // The docs at the release tag (what the reader fetches), or SITE_DOCS_DIR.
  let root = process.env.SITE_DOCS_DIR;
  let tmp;
  if (!root) {
    tmp = mkdtempSync(join(tmpdir(), "site-docs-"));
    const repo = new URL("../..", import.meta.url).pathname;
    try {
      const tar = execFileSync("git", ["-C", repo, "archive", TAG, "docs/features"], {
        stdio: ["ignore", "pipe", "pipe"],
        maxBuffer: 1 << 26,
      });
      execFileSync("tar", ["-x", "-C", tmp], { input: tar });
    } catch {
      rmSync(tmp, { recursive: true, force: true });
      assert.fail(`no tag ${TAG} in this checkout: fetch the tags (git fetch --tags)`);
    }
    root = join(tmp, "docs");
  }
  try {
    listed(join(root, "features"));
  } finally {
    if (tmp) rmSync(tmp, { recursive: true, force: true });
  }
});

function listed(dir) {
  for (const f of readdirSync(dir)) {
    if (f === "README.md" || !f.endsWith(".md")) continue;
    assert.equal(all.filter((p) => p === `features/${f}`).length, 1, f);
  }
}

test("no path escapes the docs folder", () => {
  for (const p of all) {
    assert.ok(!p.includes(".."), p);
    assert.ok(!p.startsWith("/"), p);
  }
});

test("the tag follows the version", () => {
  assert.equal(TAG, "v" + VERSION);
});
