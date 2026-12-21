import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { BuddyState, CharacterImages, Phase } from "./types";

const figure = document.querySelector<HTMLImageElement>("#figure");
const status = document.querySelector<HTMLElement>("#status");
const caption = document.querySelector<HTMLElement>("#caption");
const talk = document.querySelector<HTMLButtonElement>("#talk");
const settings = document.querySelector<HTMLButtonElement>("#settings");

const statusLabel: Record<Phase, string> = {
  idle: "待機",
  listening: "聞いています",
  thinking: "考えています",
  speaking: "話しています",
};

const talkLabel: Record<Phase, string> = {
  idle: "話す",
  listening: "送る",
  thinking: "止めて聞く",
  speaking: "止めて聞く",
};

let images: CharacterImages | null = null;
let seenSeq = -1;

function applyState(state: BuddyState, force = false): void {
  if (!force && state.seq <= seenSeq) {
    return;
  }
  seenSeq = Math.max(seenSeq, state.seq);
  if (figure && images) {
    figure.src = state.phase === "speaking" ? images.talk : images.idle;
  }
  if (status) {
    status.textContent = statusLabel[state.phase];
  }
  if (caption) {
    caption.textContent = state.caption;
  }
  if (talk) {
    talk.textContent = talkLabel[state.phase];
  }
}

async function loadImages(): Promise<void> {
  images = await invoke<CharacterImages>("character_images");
}

if (talk) {
  talk.addEventListener("click", () => {
    void invoke("toggle_talk");
  });
}

if (settings) {
  settings.addEventListener("click", () => {
    void invoke("open_settings");
  });
}

window.addEventListener("keydown", (event) => {
  if (event.key === " " && event.target === document.body && !event.repeat) {
    event.preventDefault();
    void invoke("toggle_talk");
  }
});

await listen<BuddyState>("buddy-state", (event) => {
  applyState(event.payload);
});
await listen("character-updated", async () => {
  await loadImages();
  applyState(await invoke<BuddyState>("buddy_state"), true);
});
await loadImages();
applyState(await invoke<BuddyState>("buddy_state"));
