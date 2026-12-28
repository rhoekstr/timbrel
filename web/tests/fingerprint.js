// Renders one golden piece on a thread of its own, so that several can go at once.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { parentPort, workerData } from "node:worker_threads";

import { renderGolden } from "../checks.js";

const { golden, blocks } = workerData;
const bytes = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));
const hash = createHash("sha256");
for (const block of renderGolden(bytes, golden, blocks)) hash.update(block);
parentPort.postMessage(hash.digest("hex"));
