import { getCurrentWindow } from "@tauri-apps/api/window";

/**
 * The window shown when there is no usable tray, or when launched with
 * `--window`. Without it, an accessory-policy app with no tray icon would be
 * invisible and could only be killed from a terminal.
 */
const message = document.querySelector<HTMLParagraphElement>("#message");

void getCurrentWindow().listen<string>("info:message", (event) => {
  if (message) {
    message.textContent = event.payload;
  }
});
