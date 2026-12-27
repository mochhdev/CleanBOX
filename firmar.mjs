// Firma el instalador de una versión, en el formato de minisign: node firmar.mjs ARCHIVO
// La app solo se actualiza con archivos firmados con esta clave, que está fuera del proyecto y no se comparte.
// La primera vez: node firmar.mjs --crear (enseña la clave pública, que va en app/src-tauri/src/version.rs).
import { createHash, createPrivateKey, createPublicKey, generateKeyPairSync, sign } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename } from "node:path";

const RUTA = `${homedir()}/Library/Application Support/CleanBOX-firma/versiones.pem`;
if (process.argv[2] === "--crear") {
  if (existsSync(RUTA)) throw new Error("Ya hay una clave. Con otra, nadie podría actualizarse.");
  writeFileSync(RUTA, generateKeyPairSync("ed25519").privateKey.export({ type: "pkcs8", format: "pem" }), { mode: 0o600, flag: "wx" });
}
const clave = createPrivateKey(readFileSync(RUTA));
const publica = createPublicKey(clave).export({ type: "spki", format: "der" }).subarray(-32);
const id = createHash("sha256").update(publica).digest().subarray(0, 8);
if (process.argv[2] === "--crear" || process.argv[2] === "--publica") {
  console.log(Buffer.concat([Buffer.from("Ed"), id, publica]).toString("base64"));
} else {
  const archivo = process.argv[2];
  const firma = sign(null, createHash("blake2b512").update(readFileSync(archivo)).digest(), clave);
  const nota = `archivo:${basename(archivo)}`;
  const global = sign(null, Buffer.concat([firma, Buffer.from(nota)]), clave);
  console.log(`untrusted comment: CleanBOX\n${Buffer.concat([Buffer.from("ED"), id, firma]).toString("base64")}\ntrusted comment: ${nota}\n${global.toString("base64")}`);
}
