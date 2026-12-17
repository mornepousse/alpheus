// The vendored Markdown library: it loads, renders what the docs use, and
// stays small.
import { test } from "node:test";
import assert from "node:assert/strict";
import { statSync } from "node:fs";
import { Marked } from "../../site/vendor/marked.esm.js";

const lib = new URL("../../site/vendor/marked.esm.js", import.meta.url);

test("tables render", () => {
  assert.match(new Marked().parse("| a |\n|---|\n| b |"), /<table>/);
});

test("fenced code keeps its language", () => {
  assert.match(new Marked().parse("```toml\nx = 1\n```"), /<code class="language-toml">/);
});

test("the library is under 64 KB", () => {
  assert.ok(statSync(lib).size < 64 * 1024);
});
