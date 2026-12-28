import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Settings } from "./types";

const volume = document.querySelector<HTMLInputElement>("#volume");
const volumeValue = document.querySelector<HTMLElement>("#volume-value");
const scale = document.querySelector<HTMLInputElement>("#scale");
const scaleValue = document.querySelector<HTMLElement>("#scale-value");
const alwaysOnTop = document.querySelector<HTMLInputElement>("#always-on-top");
const firstPerson = document.querySelector<HTMLInputElement>("#first-person");
const address = document.querySelector<HTMLInputElement>("#address");
const characterDir = document.querySelector<HTMLElement>("#character-dir");
const fact = document.querySelector<HTMLInputElement>("#fact");
const facts = document.querySelector<HTMLUListElement>("#facts");
const message = document.querySelector<HTMLElement>("#message");

function showError(error: unknown): void {
  if (message) {
    message.textContent = error instanceof Error ? error.message : String(error);
  }
}

function renderFacts(items: string[]): void {
  if (!facts) {
    return;
  }
  facts.replaceChildren();
  for (const [index, item] of items.entries()) {
    const row = document.createElement("li");
    const text = document.createElement("span");
    text.textContent = item;
    const remove = document.createElement("button");
    remove.type = "button";
    remove.textContent = "削除";
    remove.addEventListener("click", () => {
      void enqueue(async () => {
        renderFacts(await invoke<string[]>("delete_memory", { index, fact: item }));
      }).catch(showError);
    });
    row.append(text, remove);
    facts.append(row);
  }
}

function fill(settings: Settings, keys?: (keyof Settings)[]): void {
  if (!volume || !volumeValue || !scale || !scaleValue || !alwaysOnTop || !firstPerson || !address || !characterDir) {
    return;
  }
  const wanted = (key: keyof Settings) => !keys || keys.includes(key);
  if (wanted("volume")) {
    const volumePercent = Math.round(settings.volume * 100);
    volume.value = String(volumePercent);
    volumeValue.textContent = String(volumePercent);
  }
  if (wanted("scale")) {
    const scalePercent = Math.round(settings.scale * 100);
    scale.value = String(scalePercent);
    scaleValue.textContent = String(scalePercent);
  }
  if (wanted("always_on_top")) {
    alwaysOnTop.checked = settings.always_on_top;
  }
  if (wanted("first_person")) {
    firstPerson.value = settings.first_person;
  }
  if (wanted("address")) {
    address.value = settings.address;
  }
  if (wanted("character_dir")) {
    characterDir.textContent = settings.character_dir ?? "同梱の立ち絵";
  }
}

let saveChain = Promise.resolve();

function enqueue(task: () => Promise<void>): Promise<void> {
  const run = saveChain.then(task);
  saveChain = run.catch(() => undefined);
  return run;
}

function save(partial: Partial<Settings>): Promise<void> {
  return enqueue(async () => {
    const current = await invoke<Settings>("get_settings");
    const next = await invoke<Settings>("save_settings", { settings: { ...current, ...partial } });
    fill(next, Object.keys(partial) as (keyof Settings)[]);
    if (message) {
      message.textContent = "";
    }
  });
}

function bindPercent(
  input: HTMLInputElement | null,
  label: HTMLElement | null,
  key: "volume" | "scale",
): void {
  if (!input) {
    return;
  }
  input.addEventListener("input", () => {
    if (label) {
      label.textContent = input.value;
    }
  });
  input.addEventListener("change", () => {
    void save({ [key]: Number(input.value) / 100 }).catch(showError);
  });
}

bindPercent(volume, volumeValue, "volume");
bindPercent(scale, scaleValue, "scale");

alwaysOnTop?.addEventListener("change", () => {
  if (!alwaysOnTop) {
    return;
  }
  void save({ always_on_top: alwaysOnTop.checked }).catch(showError);
});

for (const input of [firstPerson, address]) {
  input?.addEventListener("change", () => {
    if (!firstPerson || !address) {
      return;
    }
    void save({ first_person: firstPerson.value, address: address.value }).catch(showError);
  });
}

document.querySelector("#pick-character")?.addEventListener("click", () => {
  void enqueue(async () => {
    const settings = await invoke<Settings | null>("pick_character_dir");
    if (settings) {
      fill(settings);
    }
    if (message) {
      message.textContent = "";
    }
  }).catch(showError);
});

document.querySelector("#reset-character")?.addEventListener("click", () => {
  void save({ character_dir: null }).catch(showError);
});

function addFact(): Promise<void> {
  return enqueue(async () => {
    if (!fact) {
      return;
    }
    const text = fact.value.trim();
    if (!text) {
      return;
    }
    const items = await invoke<string[]>("add_memory", { fact: text });
    fact.value = "";
    renderFacts(items);
  });
}

document.querySelector("#close-settings")?.addEventListener("click", () => {
  void getCurrentWindow().destroy();
});

document.querySelector("#add-fact")?.addEventListener("click", () => {
  void addFact().catch(showError);
});
fact?.addEventListener("keydown", (event) => {
  if (event.key === "Enter") {
    event.preventDefault();
    void addFact().catch(showError);
  }
});

fill(await invoke<Settings>("get_settings"));
renderFacts(await invoke<string[]>("list_memory"));
