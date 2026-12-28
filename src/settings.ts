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

type Field = Exclude<keyof Settings, "character_dir">;

const edits: Record<Field, number> = { volume: 0, scale: 0, always_on_top: 0, first_person: 0, address: 0 };

function showError(error: unknown): void {
  if (message) {
    message.textContent = error instanceof Error ? error.message : String(error);
  }
}

function clearError(): void {
  if (message) {
    message.textContent = "";
  }
}

let saveChain = Promise.resolve();

function enqueue(task: () => Promise<void>): Promise<void> {
  const run = saveChain.then(task);
  saveChain = run.catch(() => undefined);
  return run;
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
      remove.disabled = true;
      void enqueue(async () => {
        renderFacts(await invoke<string[]>("delete_memory", { index, fact: item }));
      }).catch((error) => {
        remove.disabled = false;
        showError(error);
      });
    });
    row.append(text, remove);
    facts.append(row);
  }
}

function fillPercent(input: HTMLInputElement | null, label: HTMLElement | null, value: number): void {
  const percent = String(Math.round(value * 100));
  if (input) {
    input.value = percent;
  }
  if (label) {
    label.textContent = percent;
  }
}

function fillText(input: HTMLInputElement | null, value: string): void {
  if (input) {
    input.value = value;
  }
}

const fillers: Record<Field, (settings: Settings) => void> = {
  volume: (settings) => fillPercent(volume, volumeValue, settings.volume),
  scale: (settings) => fillPercent(scale, scaleValue, settings.scale),
  always_on_top: (settings) => {
    if (alwaysOnTop) {
      alwaysOnTop.checked = settings.always_on_top;
    }
  },
  first_person: (settings) => fillText(firstPerson, settings.first_person),
  address: (settings) => fillText(address, settings.address),
};

async function showCharacterDir(dir: string | null): Promise<void> {
  if (!characterDir) {
    return;
  }
  if (!dir) {
    characterDir.textContent = "同梱の立ち絵";
    return;
  }
  const error = await invoke<string | null>("character_dir_error").catch(() => null);
  characterDir.textContent = error ? `${dir}（${error}。同梱の立ち絵を表示しています）` : dir;
}

function save(partial: Partial<Settings>): Promise<void> {
  const fields = (Object.keys(partial) as (keyof Settings)[]).filter(
    (key): key is Field => key !== "character_dir",
  );
  const snapshot = { ...edits };
  const restore = (settings: Settings) => {
    for (const field of fields) {
      if (edits[field] === snapshot[field]) {
        fillers[field](settings);
      }
    }
  };
  return enqueue(async () => {
    const current = await invoke<Settings>("get_settings");
    const next = await invoke<Settings>("save_settings", { settings: { ...current, ...partial } }).catch(
      (error) => {
        restore(current);
        throw error;
      },
    );
    restore(next);
    if ("character_dir" in partial) {
      await showCharacterDir(next.character_dir);
    }
    clearError();
  });
}

function bind<K extends Field>(
  input: HTMLInputElement | null,
  key: K,
  read: (input: HTMLInputElement) => Settings[K],
): void {
  if (!input) {
    return;
  }
  input.addEventListener("input", () => {
    edits[key] += 1;
  });
  input.addEventListener("change", () => {
    void save({ [key]: read(input) }).catch(showError);
  });
}

function bindPercent(input: HTMLInputElement | null, label: HTMLElement | null, key: "volume" | "scale"): void {
  bind(input, key, (input) => Number(input.value) / 100);
  input?.addEventListener("input", () => {
    if (label) {
      label.textContent = input.value;
    }
  });
}

bindPercent(volume, volumeValue, "volume");
bindPercent(scale, scaleValue, "scale");
bind(firstPerson, "first_person", (input) => input.value);
bind(address, "address", (input) => input.value);
bind(alwaysOnTop, "always_on_top", (input) => input.checked);

document.querySelector("#pick-character")?.addEventListener("click", () => {
  void enqueue(async () => {
    const settings = await invoke<Settings | null>("pick_character_dir");
    if (settings?.character_dir && characterDir) {
      characterDir.textContent = settings.character_dir;
    }
    clearError();
  }).catch(showError);
});

document.querySelector("#reset-character")?.addEventListener("click", () => {
  void save({ character_dir: null }).catch(showError);
});

function addFact(): void {
  const text = fact?.value.trim();
  if (!fact || !text) {
    return;
  }
  fact.value = "";
  void enqueue(async () => {
    try {
      renderFacts(await invoke<string[]>("add_memory", { fact: text }));
      clearError();
    } catch (error) {
      if (!fact.value) {
        fact.value = text;
      }
      showError(error);
    }
  });
}

document.querySelector("#close-settings")?.addEventListener("click", () => {
  void getCurrentWindow().destroy();
});

document.querySelector("#add-fact")?.addEventListener("click", addFact);
fact?.addEventListener("keydown", (event) => {
  if (event.key === "Enter" && !event.isComposing && event.keyCode !== 229) {
    event.preventDefault();
    addFact();
  }
});

const initial = await invoke<Settings>("get_settings");
for (const fill of Object.values(fillers)) {
  fill(initial);
}
void enqueue(() => showCharacterDir(initial.character_dir));
renderFacts(await invoke<string[]>("list_memory"));
