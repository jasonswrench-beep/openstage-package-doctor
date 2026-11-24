// The test player's own page (web/player.html), in a window of its own. It asks for the package once, reads it, and
// opens the player (player.ts). The course runs in a frame on this page, and SCORM needs it to reach this page, so this
// page must stay one that a course can do no harm with: it can call no command of the program, it holds nothing but the
// course's own package, and what it may ask of the Rust side is listed in src-tauri/src/player.rs.

import { isTauri } from "@tauri-apps/api/core";
import { openPackageSession } from "../../core/src/open.ts";
import { PlaySession, playables } from "../../core/src/play/session.ts";
import { h } from "./dom.ts";
import { unpackFrame } from "./message.ts";
import { PREVIEW_CHANNEL, type PlayHead } from "./player-link.ts";
import { openPlayer } from "./player.ts";
import type { PackageCheck } from "./a11y.ts";

const main = document.getElementById("main")!;
const status = document.getElementById("status")!;

function say(message: string): void {
  // Emptied first, so the same words said twice are still read out.
  status.textContent = "";
  window.setTimeout(() => (status.textContent = message), 50);
}

async function thePackage(): Promise<Uint8Array> {
  if (isTauri()) {
    const answer = await fetch("/package");
    if (!answer.ok) throw new Error("This window has already used its package. Close it, and play the package again from its report.");
    return new Uint8Array(await answer.arrayBuffer());
  }
  return new Promise((resolve) => {
    const token = location.hash.slice(1);
    const channel = new BroadcastChannel(PREVIEW_CHANNEL);
    channel.onmessage = (e: MessageEvent) => {
      if (e.data?.type === "package" && e.data.token === token) resolve(e.data.message);
    };
    channel.postMessage({ type: "ready", token });
  });
}

/** Runs the accessibility check through the window's own address: this window may call no command. */
async function check(message: Uint8Array): Promise<PackageCheck> {
  const answer = await fetch("/check", { method: "POST", body: message as BodyInit });
  if (!answer.ok) throw new Error(await answer.text());
  return (await answer.json()) as PackageCheck;
}

function close(): void {
  if (isTauri()) void fetch("/close", { method: "POST" });
  else window.close();
}

async function begin(): Promise<void> {
  try {
    const { head, rest } = unpackFrame(await thePackage());
    const { name, part } = head as PlayHead;
    const { report, archive } = openPackageSession(rest, name);
    const play = playables(report);
    if (!archive || !play.playable.length) throw new Error("There is nothing to play in this package.");
    document.getElementById("shell-doc")!.textContent = name;
    document.title = `Test player - ${name} - OpenStage Package Doctor`;
    await openPlayer(new PlaySession(report, archive, location.origin), { main, archive, say, close, check: isTauri() ? check : undefined }, Math.min(Math.max(0, part), play.playable.length - 1));
  } catch (e) {
    const title = h("h1", { tabindex: "-1" }, "The test player could not start");
    main.replaceChildren(h("section", { class: "welcome" }, title, h("p", {}, e instanceof Error ? e.message : String(e))));
    title.focus();
  }
}

void begin();
