// Tests of site/check.sh: each one mutates a copy of the site and runs the
// real script on it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { appendFileSync, cpSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const repo = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

// Copies site/ to a temporary folder, applies `mutate(dir)`, runs check.sh on
// the copy against the repository's docs (SITE_DOCS_DIR) unless `env` says else.
function runCheck(mutate, slash = false, env = { SITE_DOCS_DIR: join(repo, "docs") }) {
  const dir = mkdtempSync(join(tmpdir(), "site-check-"));
  try {
    cpSync(join(repo, "site"), dir, { recursive: true });
    mutate(dir);
    const r = spawnSync("sh", [join(repo, "site", "check.sh"), slash ? dir + "/" : dir], {
      cwd: repo,
      env: { ...process.env, SITE_DOCS_DIR: "", ...env },
      encoding: "utf8",
    });
    return { code: r.status, out: r.stdout + r.stderr };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

// Inserts `tag` before </head> of index.html.
function addToHead(dir, tag) {
  const p = join(dir, "index.html");
  writeFileSync(p, readFileSync(p, "utf8").replace("</head>", `${tag}\n</head>`));
}

test("the real site passes", () => {
  const r = runCheck(() => {});
  assert.equal(r.code, 0, r.out);
});

test("without an override the docs are read at the release tag", () => {
  const r = runCheck(() => {}, false, {});
  assert.equal(r.code, 0, r.out);
});

test("a missing release tag fails with one line", () => {
  const r = runCheck(
    (dir) => {
      const p = join(dir, "docs.js");
      writeFileSync(p, readFileSync(p, "utf8").replace(/VERSION = "[^"]*"/, 'VERSION = "9.9.9"'));
    },
    false,
    {},
  );
  assert.equal(r.code, 1);
  assert.match(r.out, /no tag v9\.9\.9/);
});

test("a local module script passes", () => {
  const r = runCheck((dir) => {
    writeFileSync(join(dir, "x.js"), "export {};\n");
    addToHead(dir, '<script type="module" src="x.js"></script>');
  });
  assert.equal(r.code, 0, r.out);
});

test("an inline script fails", () => {
  const r = runCheck((dir) => addToHead(dir, "<script>1</script>"));
  assert.equal(r.code, 1);
  assert.match(r.out, /inline script/);
});

test("a script from another host fails", () => {
  const r = runCheck((dir) =>
    addToHead(dir, '<script type="module" src="https://cdn.example/x.js"></script>'),
  );
  assert.equal(r.code, 1);
  assert.match(r.out, /external resource/);
});

test("a JS file naming another host fails", () => {
  const r = runCheck((dir) => writeFileSync(join(dir, "y.js"), 'fetch("https://example.com/a");\n'));
  assert.equal(r.code, 1);
  assert.match(r.out, /other host/);
});

test("a JS file naming the repository's hosts passes", () => {
  const r = runCheck((dir) =>
    writeFileSync(
      join(dir, "y.js"),
      'export const a = "https://raw.githubusercontent.com/mornepousse/alpheus/";\n' +
        'export const b = "https://github.com/mornepousse/alpheus/blob/";\n',
    ),
  );
  assert.equal(r.code, 0, r.out);
});

test("a manifest path missing from docs fails", () => {
  const r = runCheck((dir) => {
    const p = join(dir, "docs.js");
    writeFileSync(
      p,
      readFileSync(p, "utf8").replace(
        /(pages: \[)/,
        '$1 { path: "features/nope.md", title: "x" },',
      ),
    );
  });
  assert.equal(r.code, 1);
  assert.match(r.out, /manifest: missing: features\/nope.md/);
});

test("scripts are refused whatever their case, spacing or form", () => {
  const r = runCheck((dir) =>
    addToHead(
      dir,
      '<SCRIPT>1</SCRIPT>\n<script\tsrc="nope.js"></script>\n<p onclick="x">a</p>',
    ),
  );
  assert.equal(r.code, 1);
  assert.equal(r.out.match(/inline script/g)?.length, 2, r.out);
  assert.match(r.out, /missing: nope\.js/);
});

test("JS files name no host but the repository's, in any spelling", () => {
  const r = runCheck((dir) => {
    writeFileSync(join(dir, "a.mjs"), 'fetch("https://example.com/a");\n');
    writeFileSync(join(dir, "b.js"), 'fetch("HTTPS://evil.example/a");\n');
    writeFileSync(join(dir, "c.js"), 'fetch("//evil.example/a");\n');
    writeFileSync(join(dir, "d.js"), 'fetch("https://github.com/mornepousse/alpheus-evil/a");\n');
  });
  assert.equal(r.code, 1);
  for (const f of ["a.mjs", "b.js", "c.js", "d.js"]) {
    assert.match(r.out, new RegExp(`${f}: other host`), f);
  }
});

test("a trailing slash on the folder changes nothing", () => {
  const r = runCheck(() => {}, true);
  assert.equal(r.code, 0, r.out);
});

// Adds `<a href="docs.html?p=...">` links to the copy's index.html.
function addDocLinks(dir, ...refs) {
  const p = join(dir, "index.html");
  const links = refs.map((r) => `<a href="docs.html?p=${r}">x</a>`).join("\n");
  writeFileSync(p, readFileSync(p, "utf8").replace("</main>", `${links}\n</main>`));
}

test("links into the reader that name a page and a heading of the docs pass", () => {
  const r = runCheck((dir) =>
    addDocLinks(dir, "configuration.md#style", "features/bar.md", "configuration.md#themetoml"),
  );
  assert.equal(r.code, 0, r.out);
});

test("a link into the reader to a page outside the manifest fails", () => {
  const r = runCheck((dir) => addDocLinks(dir, "decisions.md"));
  assert.equal(r.code, 1);
  assert.match(r.out, /not in the manifest/);
});

test("a link into the reader to a heading the page lacks fails", () => {
  const r = runCheck((dir) => addDocLinks(dir, "configuration.md#no-such-heading"));
  assert.equal(r.code, 1);
  assert.match(r.out, /no heading/);
});

// A copy of the docs whose configuration.md ends with `body`, for the anchors.
function withConfiguration(body, run) {
  const docs = mkdtempSync(join(tmpdir(), "site-docs-"));
  try {
    cpSync(join(repo, "docs"), docs, { recursive: true, filter: (s) => !s.includes("/docs/images") && !s.includes("/docs/superpowers") && !s.includes("/docs/history") });
    appendFileSync(join(docs, "configuration.md"), body);
    return run(docs);
  } finally {
    rmSync(docs, { recursive: true, force: true });
  }
}

test("a repeated heading's anchors are exact: zebra, zebra-1, not zebra-7", () => {
  const body = "\n## Zebra\n\n## Zebra\n\n## Okapi\n";
  const check = (ref) =>
    withConfiguration(body, (docs) =>
      runCheck((dir) => addDocLinks(dir, `configuration.md#${ref}`), false, { SITE_DOCS_DIR: docs }),
    );
  const ok = check("zebra");
  assert.equal(ok.code, 0, ok.out);
  assert.equal(check("zebra-1").code, 0);
  const r = check("zebra-7");
  assert.equal(r.code, 1);
  assert.match(r.out, /no heading/);
  assert.equal(check("zebra-2").code, 1);
  assert.equal(check("okapi-1").code, 1);
});

const siteDir = join(repo, "site");
const pages = readdirSync(siteDir).filter((f) => f.endsWith(".html"));

test("every page has the menu", () => {
  const want = [
    ["index.html", "alpheus"],
    ["features.html", "Features"],
    ["docs.html", "Docs"],
    ["https://github.com/mornepousse/alpheus", "Source"],
  ];
  for (const f of pages) {
    const html = readFileSync(join(siteDir, f), "utf8");
    const nav = html.match(/<nav aria-label="Topics">([\s\S]*?)<\/nav>/);
    assert.ok(nav, `${f}: no Topics menu`);
    const links = [...nav[1].matchAll(/<a\b[^>]*href="([^"]*)"[^>]*>([^<]*)<\/a>/g)].map((m) => [m[1], m[2]]);
    assert.deepEqual(links, want, f);
    const own = nav[1].match(/<a\b[^>]*aria-current="page"[^>]*>/g) || [];
    if (["index.html", "features.html", "docs.html"].includes(f)) {
      assert.equal(own.length, 1, `${f}: aria-current`);
      assert.ok(own[0].includes(`href="${f}"`), `${f}: aria-current on its own entry`);
    }
  }
});

test("install.html is gone and no page links it", () => {
  assert.ok(!existsSync(join(siteDir, "install.html")));
  for (const f of pages) {
    assert.ok(!/href="install\.html/.test(readFileSync(join(siteDir, f), "utf8")), f);
  }
});

const { GROUPS } = await import(join(siteDir, "docs.js"));
const manifestPaths = GROUPS.flatMap((g) => g.pages.map((p) => p.path));

test("no page links a shown doc on GitHub", () => {
  for (const f of pages) {
    const html = readFileSync(join(siteDir, f), "utf8");
    for (const m of html.matchAll(/href="([^"]*)"/g)) {
      const hit = m[1].match(/github\.com\/mornepousse\/alpheus\/blob\/[^/]*\/docs\/([^#?]*)/);
      assert.ok(!hit || !manifestPaths.includes(hit[1]), `${f}: ${m[1]}`);
    }
  }
});

test("every Features card leads to a doc page", () => {
  const html = readFileSync(join(siteDir, "features.html"), "utf8");
  const cards = [...html.matchAll(/<li class="card">.*?<a href="([^"]*)"/g)].map((m) => m[1]);
  assert.ok(cards.length > 0);
  for (const href of cards) {
    const m = href.match(/^docs\.html\?p=([^#]*)$/);
    assert.ok(m && manifestPaths.includes(m[1]), href);
  }
});

test("a footer with another version fails", () => {
  const r = runCheck((dir) => {
    const p = join(dir, "index.html");
    writeFileSync(p, readFileSync(p, "utf8").replace(/releases\/tag\/v[\d.]+">[\d.]+</, 'releases/tag/v0.0.1">0.0.1<'));
  });
  assert.equal(r.code, 1);
  assert.match(r.out, /footer version/);
});

test("a docs.html noscript link to another tag fails", () => {
  const r = runCheck((dir) => {
    const p = join(dir, "docs.html");
    writeFileSync(p, readFileSync(p, "utf8").replace(/tree\/v[\d.]+\/docs">docs at v[\d.]+/, 'tree/v0.0.1/docs">docs at v0.0.1'));
  });
  assert.equal(r.code, 1);
  assert.match(r.out, /noscript version/);
});

test("a stale release link in the footer fails though a correct one is elsewhere", () => {
  const r = runCheck((dir) => {
    const p = join(dir, "index.html");
    let h = readFileSync(p, "utf8");
    h = h.replace(/(<footer>[\s\S]*?)releases\/tag\/v[\d.]+">[\d.]+</, '$1releases/tag/v0.4.7">0.4.7<');
    h = h.replace("</main>", '<a href="https://github.com/mornepousse/alpheus/releases/tag/v0.4.8">0.4.8</a>\n</main>');
    writeFileSync(p, h);
  });
  assert.equal(r.code, 1);
  assert.match(r.out, /footer version/);
});

test("a footer with a second release link fails though the right one is there", () => {
  const r = runCheck((dir) => {
    const p = join(dir, "index.html");
    writeFileSync(
      p,
      readFileSync(p, "utf8").replace(
        "</footer>",
        '<a href="https://github.com/mornepousse/alpheus/releases/tag/v0.4.7">0.4.7</a>\n</footer>',
      ),
    );
  });
  assert.equal(r.code, 1);
  assert.match(r.out, /footer version/);
});
