// Tells the mixer's offline.js which files to keep, and names the version after what is in them.
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const folder = process.argv[2];
// What the mixer shares with the console. A test fails if one is missing.
const shared = ["engine.js", "player.js", "sounds.js", "timbrel.js", "timbrel.wasm", "worklet.js"];
const own = readdirSync(folder).filter((name) => name !== "offline.js").sort();
const files = [...own, ...shared.map((name) => `../${name}`)];

const hash = createHash("sha256");
for (const file of files) hash.update(file).update(readFileSync(join(folder, file)));

const worker = join(folder, "offline.js");
const checksum = (file) => `sha256-${createHash("sha256").update(readFileSync(join(folder, file))).digest("base64")}`;
const kept = files.map((file) => [file === "index.html" ? "./" : file, checksum(file)]);
const filled = readFileSync(worker, "utf8")
  .replace('"unbuilt"', () => JSON.stringify(hash.digest("hex").slice(0, 16)))
  .replace("FILES = []", () => `FILES = ${JSON.stringify(kept)}`);
writeFileSync(worker, filled);
