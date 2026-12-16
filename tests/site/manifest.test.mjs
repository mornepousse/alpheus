// The docs manifest: its groups, its paths, and its coverage of docs/features.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync } from "node:fs";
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
  const dir = new URL("../../docs/features/", import.meta.url);
  for (const f of readdirSync(dir)) {
    if (f === "README.md" || !f.endsWith(".md")) continue;
    assert.equal(all.filter((p) => p === `features/${f}`).length, 1, f);
  }
});

test("no path escapes the docs folder", () => {
  for (const p of all) {
    assert.ok(!p.includes(".."), p);
    assert.ok(!p.startsWith("/"), p);
  }
});

test("the tag follows the version", () => {
  assert.equal(TAG, "v" + VERSION);
});
