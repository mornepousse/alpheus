// The docs shown are those of TAG; at each release change VERSION and list the pages that exist at the tag (docs/releasing.md).
export const VERSION = "0.4.11";
export const TAG = "v" + VERSION;

export const GROUPS = [
  {
    title: "Start",
    pages: [
      { path: "install.md", title: "Install" },
      { path: "configuration.md", title: "Configuration" },
      { path: "cli.md", title: "Command line" },
      { path: "compositors.md", title: "Compositors" },
    ],
  },
  {
    title: "In the bar",
    pages: [
      { path: "features/bar.md", title: "Bar" },
      { path: "features/tray.md", title: "System tray" },
      { path: "features/calendar.md", title: "Calendar" },
      { path: "features/media.md", title: "Media module" },
      { path: "features/resources.md", title: "Resources popup" },
      { path: "features/timer.md", title: "Focus timer" },
      { path: "features/privacy.md", title: "Privacy indicators" },
      { path: "features/failed.md", title: "Failed-units count" },
      { path: "features/keyboard.md", title: "Keyboard module" },
      { path: "features/power.md", title: "Power menu" },
    ],
  },
  {
    title: "Panels and overlays",
    pages: [
      { path: "features/launcher.md", title: "Launcher" },
      { path: "features/notes.md", title: "Quick notepad" },
      { path: "features/voice.md", title: "Voice" },
      { path: "features/clipboard.md", title: "Clipboard history" },
      { path: "features/quick-settings.md", title: "Quick settings panel" },
      { path: "features/notifications.md", title: "Notifications" },
      { path: "features/osd.md", title: "On-screen display" },
      { path: "features/tools-menu.md", title: "Tools menu" },
      { path: "features/captures.md", title: "Captures" },
      { path: "features/wallpaper.md", title: "Wallpaper" },
      { path: "features/lock.md", title: "Lock screen" },
    ],
  },
  {
    title: "Behind the scenes",
    pages: [
      { path: "features/polkit.md", title: "Polkit agent" },
      { path: "features/keyring-prompt.md", title: "Keyring prompt and pinentry" },
      { path: "features/network.md", title: "Wi-Fi QR code" },
      { path: "features/themes.md", title: "Themes and bar styles" },
      { path: "features/hooks.md", title: "Event hooks" },
      { path: "features/shield.md", title: "Shield mode" },
      { path: "features/auto.md", title: "Automatic behaviours" },
      { path: "features/displays.md", title: "Displays" },
    ],
  },
  {
    title: "The control center",
    pages: [
      { path: "features/control-center.md", title: "Control center" },
      { path: "features/settings.md", title: "Settings" },
    ],
  },
  {
    title: "Cost",
    pages: [
      { path: "measurements.md", title: "Measurements" },
      { path: "comparison.md", title: "Comparison" },
    ],
  },
];
