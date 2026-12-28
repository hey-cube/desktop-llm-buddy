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
let latest: BuddyState | null = null;
let imageLoad = 0;

function paint(): void {
  if (!latest) {
    return;
  }
  if (figure && images) {
    figure.src = latest.phase === "speaking" ? images.talk : images.idle;
  }
  if (status) {
    status.textContent = statusLabel[latest.phase];
  }
  if (caption) {
    caption.textContent = latest.caption;
  }
  if (talk) {
    talk.textContent = talkLabel[latest.phase];
  }
}

function remember(state: BuddyState): void {
  if (latest && state.seq < latest.seq) {
    return;
  }
  latest = state;
  paint();
}

async function loadImages(): Promise<void> {
  const load = ++imageLoad;
  const next = await invoke<CharacterImages>("character_images");
  if (load !== imageLoad) {
    return;
  }
  images = next;
  paint();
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
  remember(event.payload);
});
await listen("character-updated", async () => {
  await loadImages();
  remember(await invoke<BuddyState>("buddy_state"));
});
await loadImages();
remember(await invoke<BuddyState>("buddy_state"));
