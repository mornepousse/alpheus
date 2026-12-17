// The home page's demo desktop: pure helpers (tested under node) and, when the
// page has #desk, the glue that recolours it, restyles it and keeps it alive.
// One timer for the clock, one for the notification; both stop while the tab
// is hidden. Nothing moves: content is replaced in place.
import { PRESETS, STYLES, NOTIFICATIONS } from "./desktop-data.js";

// The half of `preset` to show: the light one only when asked and it exists.
export function variant(preset, light) {
  return light && preset.light ? preset.light : preset.dark;
}

export function themeLine(name, style) {
  return `theme = "${name}"\nstyle = "${style}"`;
}

export function clockText(date) {
  const two = (n) => String(n).padStart(2, "0");
  return `${two(date.getHours())}:${two(date.getMinutes())}:${two(date.getSeconds())}`;
}

// variant key -> custom property of #desk
const VARS = {
  bar_bg: "--d-bar",
  pill_bg: "--d-pill",
  popup_bg: "--d-popup",
  fg: "--d-fg",
  fg_dim: "--d-dim",
  accent: "--d-accent",
  on_accent: "--d-on-accent",
  red: "--d-red",
  orange: "--d-orange",
  yellow: "--d-yellow",
  green: "--d-green",
  cyan: "--d-cyan",
  blue: "--d-blue",
  purple: "--d-purple",
};

function wire(desk) {
  const light = matchMedia("(prefers-color-scheme: light)");
  const themes = document.getElementById("desk-themes");
  const styles = document.getElementById("desk-styles");
  const line = document.getElementById("desk-line");
  const clock = desk.querySelector(".clock");
  const cells = desk.querySelectorAll(".ws");
  const title = desk.querySelector(".notif-title");
  const body = desk.querySelector(".notif-body");
  let preset = PRESETS.find((p) => p.name === "ink") || PRESETS[0];
  let style = "flat";
  const swatches = [];
  const styleButtons = [];

  const paint = () => {
    const v = variant(preset, light.matches);
    for (const [key, prop] of Object.entries(VARS)) desk.style.setProperty(prop, v[key]);
    swatches.forEach((b, i) => {
      b.style.background = variant(PRESETS[i], light.matches).accent;
    });
  };
  const show = () => {
    desk.dataset.style = style;
    if (line) line.textContent = themeLine(preset.name, style);
    swatches.forEach((b, i) => b.setAttribute("aria-pressed", String(PRESETS[i] === preset)));
    styleButtons.forEach((b, i) => b.setAttribute("aria-pressed", String(STYLES[i] === style)));
  };

  const button = (parent, label, onClick) => {
    const b = document.createElement("button");
    b.type = "button";
    if (label) b.textContent = label;
    b.addEventListener("click", onClick);
    parent.appendChild(b);
    return b;
  };
  if (themes) {
    for (const p of PRESETS) {
      const b = button(themes, "", () => {
        preset = p;
        paint();
        show();
      });
      b.title = p.name;
      b.setAttribute("aria-label", p.name);
      swatches.push(b);
    }
  }
  if (styles) {
    for (const s of STYLES) {
      styleButtons.push(
        button(styles, s, () => {
          style = s;
          show();
        }),
      );
    }
  }

  // The pickers are filled: show them (hidden in the page, empty without JS).
  const controls = document.getElementById("desk-controls");
  if (controls) controls.hidden = false;

  let note = 0;
  let tick = 0;
  const drawClock = () => {
    if (clock) clock.textContent = clockText(new Date());
  };
  const drawNote = () => {
    const n = NOTIFICATIONS[note % NOTIFICATIONS.length];
    if (title) title.textContent = n.title;
    if (body) body.textContent = n.body;
    note += 1;
    tick += 1;
    if (tick % 2 === 0 && cells.length) {
      const at = Math.floor(tick / 2) % Math.min(3, cells.length);
      cells.forEach((c, i) => c.classList.toggle("on", i === at));
    }
  };
  let clockTimer = null;
  let noteTimer = null;
  const begin = () => {
    clockTimer = setInterval(drawClock, 1000);
    noteTimer = setInterval(drawNote, 6000);
  };
  const stop = () => {
    clearInterval(clockTimer);
    clearInterval(noteTimer);
    clockTimer = noteTimer = null;
  };
  document.addEventListener("visibilitychange", () => {
    stop();
    if (!document.hidden) {
      drawClock();
      begin();
    }
  });

  light.addEventListener("change", paint);
  paint();
  show();
  if (!document.hidden) {
    drawClock();
    drawNote();
    begin();
  }
}

if (typeof document !== "undefined") {
  const desk = document.getElementById("desk");
  if (desk) wire(desk);
}
