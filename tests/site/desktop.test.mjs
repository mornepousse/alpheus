// The demo desktop's pure helpers: which half of a preset shows, the theme.toml line, the clock.
import { readFileSync } from "node:fs";
import { test } from "node:test";
import assert from "node:assert/strict";
import { variant, themeLine, clockText } from "../../site/desktop.js";
import { PRESETS } from "../../site/desktop-data.js";

const preset = (name) => PRESETS.find((p) => p.name === name);

test("a light system gets the light half when the preset has one", () => {
  assert.equal(variant(preset("ink"), true), preset("ink").light);
  assert.equal(variant(preset("ink"), false), preset("ink").dark);
});

test("a dark-only preset stays dark on a light system", () => {
  for (const name of ["nord", "dracula", "phosphor"]) {
    assert.equal(preset(name).light, null);
    assert.equal(variant(preset(name), true), preset(name).dark, name);
  }
});

test("the theme.toml line shows the two keys", () => {
  assert.equal(themeLine("ember", "islands"), 'theme = "ember"\nstyle = "islands"');
});

test("the clock is HH:MM:SS, zero padded", () => {
  assert.equal(clockText(new Date(2026, 0, 1, 9, 5, 7)), "09:05:07");
  assert.equal(clockText(new Date(2026, 0, 1, 23, 59, 0)), "23:59:00");
});

test("importing the module without a document does not throw", () => {
  assert.equal(typeof document, "undefined");
});

// Without JS the pickers would be empty: their block starts hidden, and the
// script shows it once it has filled them.
test("the pickers and their sentence start hidden and desktop.js reveals them", () => {
  const html = readFileSync(new URL("../../site/index.html", import.meta.url), "utf8");
  const block = html.match(/<div id="desk-controls"[^>]*>([\s\S]*?)<\/div>\s*(?=<h2>)/);
  assert.ok(block, "a #desk-controls block");
  assert.match(html, /<div id="desk-controls"[^>]* hidden/);
  for (const id of ["desk-themes", "desk-styles", "desk-line"]) assert.ok(block[0].includes(`id="${id}"`), id);
  assert.match(block[0], /Pick a theme/);
  const js = readFileSync(new URL("../../site/desktop.js", import.meta.url), "utf8");
  assert.match(js, /getElementById\("desk-controls"\)/);
  assert.match(js, /\.hidden = false/);
});
