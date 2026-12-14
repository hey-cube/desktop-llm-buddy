import { pipeline, env } from "@huggingface/transformers";
import { pathToFileURL } from "node:url";

console.log = (...args) => console.error(...args);

if (process.env.BUDDY_MODEL_CACHE) {
  env.cacheDir = process.env.BUDDY_MODEL_CACHE;
}

function send(message) {
  process.stderr.write(`BUDDY ${JSON.stringify(message)}\n`);
}

let chain = Promise.resolve();

function enqueue(task) {
  chain = chain.then(task, task);
  return chain;
}

const transcriber = await pipeline("automatic-speech-recognition", "Xenova/whisper-small", {
  dtype: "q8",
  device: "cpu",
});
send({ type: "ready" });

let buffer = "";
process.stdin.setEncoding("utf8");
process.stdin.on("data", (chunk) => {
  buffer += chunk;
  const lines = buffer.split("\n");
  buffer = lines.pop() ?? "";
  for (const line of lines) {
    const trimmed = line.trim();
    if (!trimmed) {
      continue;
    }
    enqueue(async () => {
      let request = { id: null, wav: "" };
      try {
        request = JSON.parse(trimmed);
        const result = await transcriber(pathToFileURL(request.wav).href, {
          language: "japanese",
          task: "transcribe",
        });
        const text = typeof result?.text === "string" ? result.text.trim() : "";
        send({ type: "result", id: request.id, text });
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        send({ type: "error", id: request.id, message });
      }
    });
  }
});
