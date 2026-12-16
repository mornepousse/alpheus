// The DOM glue of docs.html: read the address, fetch the page at the release
// tag, render it, and fill the navigation column and the table of contents.
// The rules (what a link becomes, what an id is) live in reader.js.
import { GROUPS, TAG, VERSION } from "./docs.js";
import { pageEntry, rawUrl, blobUrl, rewriteHref, rewriteSrc, slugger, render, failureHtml } from "./reader.js";

const main = document.getElementById("main");
const status = document.getElementById("status");
const docnav = document.querySelector(".docnav");
const toc = document.querySelector(".toc ol");

const el = (tag, text, attrs = {}) => {
  const e = document.createElement(tag);
  if (text) e.textContent = text;
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  return e;
};
const pageLink = (page, current) => {
  const a = el("a", page.title, { href: `docs.html?p=${page.path}` });
  if (page.path === current) a.setAttribute("aria-current", "page");
  return a;
};

function drawNav(current) {
  for (const group of GROUPS) {
    docnav.append(el("h2", group.title));
    const ul = el("ul");
    for (const page of group.pages) {
      const li = el("li");
      li.append(pageLink(page, current));
      ul.append(li);
    }
    docnav.append(ul);
  }
}

function drawIndex() {
  document.title = "Documentation · alpheus";
  status.textContent = `The documentation of v${VERSION}, read from GitHub at that tag.`;
  for (const group of GROUPS) {
    main.append(el("h2", group.title));
    const ul = el("ul");
    for (const page of group.pages) {
      const li = el("li");
      li.append(pageLink(page, null));
      ul.append(li);
    }
    main.append(ul);
  }
}

function drawMissing() {
  document.title = "No such page · alpheus docs";
  main.replaceChildren(el("h1", "No such page"));
  const p = el("p", "This page is not in the documentation. ");
  p.append(el("a", "Back to the index", { href: "docs.html" }), ".");
  main.append(p);
}

function drawToc() {
  let sub = null;
  for (const h of main.querySelectorAll("h2[id], h3[id]")) {
    const li = el("li");
    li.append(el("a", h.textContent, { href: "#" + h.id }));
    if (h.tagName === "H2") {
      toc.append(li);
      sub = null;
    } else {
      if (!sub) {
        sub = el("ol");
        (toc.lastElementChild ?? toc.appendChild(el("li"))).append(sub);
      }
      sub.append(li);
    }
  }
}

function drawPage(entry, md) {
  const fromPath = "docs/" + entry.path;
  main.innerHTML = render(md);
  const slug = slugger();
  for (const h of main.querySelectorAll("h1, h2, h3, h4")) h.id = slug(h.textContent);
  for (const a of main.querySelectorAll("a[href]")) a.setAttribute("href", rewriteHref(fromPath, a.getAttribute("href"), TAG));
  for (const img of main.querySelectorAll("img[src]")) img.setAttribute("src", rewriteSrc(fromPath, img.getAttribute("src"), TAG));
  drawToc();
  const h1 = main.querySelector("h1");
  document.title = (h1 ? h1.textContent : entry.title) + " · alpheus docs";
  const line = el("p", `Docs of v${VERSION} · `);
  line.append(el("a", "edit on GitHub", { href: blobUrl(TAG, fromPath) }));
  (h1 ?? main.firstChild).after(line);
  if (location.hash.length > 1) {
    const target = document.getElementById(decodeURIComponent(location.hash.slice(1)));
    if (target) target.scrollIntoView();
  }
}

async function load(entry) {
  status.textContent = "Loading…";
  try {
    const res = await fetch(rawUrl(TAG, "docs/" + entry.path));
    if (!res.ok) throw new Error("status");
    drawPage(entry, await res.text());
  } catch {
    status.innerHTML = failureHtml(entry.path, TAG);
  }
}

const p = new URLSearchParams(location.search).get("p");
if (p === null) {
  drawNav(null);
  drawIndex();
} else {
  const entry = pageEntry(p);
  drawNav(entry ? entry.path : null);
  if (entry) load(entry);
  else drawMissing();
}
