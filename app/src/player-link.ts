// Opens the test player, which runs in a window of its own (src-tauri/src/player.rs): a course runs its own code, so it
// is kept where it can reach nothing of this page. This side only hands over the package; the player's page
// (player-main.ts) reads it again and does everything else, so nothing comes back.
// In the browser preview there is no Rust side, so the player opens in a tab of the preview and the package goes over a
// BroadcastChannel. That is for working on the window only: a tab of the preview is not kept apart.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { packFrame } from "./message.ts";

/** What the player is told with the package. */
export interface PlayHead {
  /** Random, and new each time: it makes the player's web address, so no two plays share one. */
  token: string;
  name: string;
  /** Which part to start at. */
  part: number;
}

export const PREVIEW_CHANNEL = "package-doctor-preview";

function newToken(): string {
  return [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** Opens the test player on a package. Rejects, in words, when the window cannot be opened. */
export async function openPlayerWindow(bytes: Uint8Array, name: string, part: number): Promise<void> {
  const head: PlayHead = { token: newToken(), name, part };
  const message = packFrame(head, [bytes]);
  if (isTauri()) {
    await invoke("open_player", message);
    return;
  }
  const channel = new BroadcastChannel(PREVIEW_CHANNEL);
  channel.onmessage = (e: MessageEvent) => {
    if (e.data?.type !== "ready" || e.data.token !== head.token) return;
    channel.postMessage({ type: "package", token: head.token, message });
    channel.close();
  };
  window.open(`player.html#${head.token}`, "_blank", "noopener");
}
