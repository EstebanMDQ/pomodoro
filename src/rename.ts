import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

const input = document.querySelector<HTMLInputElement>("#task");
if (!input) {
  throw new Error("rename input missing from the document");
}
const field = input;

/**
 * Prefills from the current name and selects it, so typing replaces rather
 * than appends. Runs on every show, not only the first: the window is reused
 * rather than recreated, because creating a webview costs hundreds of
 * milliseconds on an action meant to take two seconds.
 */
async function prime(): Promise<void> {
  const current = await invoke<string | null>("get_name");
  field.value = current ?? "";
  field.focus();
  field.select();
}

async function submit(): Promise<void> {
  // An empty or whitespace-only value clears the name. The backend trims and
  // decides; the frontend does not second-guess it.
  await invoke("set_name", { name: field.value });
  await invoke("hide_rename");
}

async function cancel(): Promise<void> {
  await invoke("hide_rename");
}

field.addEventListener("keydown", (e: KeyboardEvent) => {
  if (e.key === "Enter") {
    e.preventDefault();
    void submit();
  } else if (e.key === "Escape") {
    e.preventDefault();
    void cancel();
  }
});

// Deliberately no hide-on-blur: it misfires on focus-follows-mouse window
// managers, and the macOS activation needed to take focus can itself produce a
// transient blur that would dismiss the window as it opens.

void getCurrentWindow().listen("rename:show", () => {
  void prime();
});

void prime();
