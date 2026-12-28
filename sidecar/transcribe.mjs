import { pipeline, env } from "@huggingface/transformers";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

console.log = (...args) => console.error(...args);

if (process.env.BUDDY_MODEL_CACHE) {
  env.cacheDir = process.env.BUDDY_MODEL_CACHE;
}

function send(message) {
  process.stderr.write(`BUDDY ${JSON.stringify(message)}\n`);
}

export function readPcm(path) {
  const bytes = readFileSync(path);
  if (bytes.length < 44 || bytes.toString("ascii", 0, 4) !== "RIFF" || bytes.toString("ascii", 8, 12) !== "WAVE") {
    throw new Error("WAV を読めません");
  }
  let offset = 12;
  let channels = 0;
  let sampleRate = 0;
  let bits = 0;
  let data = null;
  while (offset + 8 <= bytes.length) {
    const id = bytes.toString("ascii", offset, offset + 4);
    const size = bytes.readUInt32LE(offset + 4);
    const start = offset + 8;
    if (start + size > bytes.length) {
      break;
    }
    if (id === "fmt ") {
      if (bytes.readUInt16LE(start) !== 1) {
        throw new Error("PCM 以外の WAV は読めません");
      }
      channels = bytes.readUInt16LE(start + 2);
      sampleRate = bytes.readUInt32LE(start + 4);
      bits = bytes.readUInt16LE(start + 14);
    } else if (id === "data") {
      data = bytes.subarray(start, start + size);
      break;
    }
    offset = start + size + (size % 2);
  }
  if (!data || channels !== 1 || bits !== 16 || sampleRate !== 16000) {
    throw new Error("16kHz モノラル 16bit の WAV だけ読み取れます");
  }
  const samples = new Float32Array(data.length / 2);
  for (let index = 0; index < samples.length; index += 1) {
    samples[index] = data.readInt16LE(index * 2) / 32768;
  }
  return samples;
}

let chain = Promise.resolve();

function enqueue(task) {
  chain = chain.then(task, task);
  return chain;
}

const invokedDirectly = Boolean(process.argv[1]) && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;

if (invokedDirectly) {
  await serve();
}

async function serve() {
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
          const result = await transcriber(readPcm(request.wav), {
            language: "japanese",
            task: "transcribe",
            chunk_length_s: 30,
            stride_length_s: 5,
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
}
