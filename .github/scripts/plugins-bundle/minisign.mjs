// Checks a minisign signature as `tauri signer sign` writes it: the signature
// file and the public key are each a minisign text in base64. Node gives the
// primitives (Ed25519, BLAKE2b-512); the application checks the same
// signature with the `minisign-verify` crate.

import { createHash, createPublicKey, verify } from "node:crypto";

const TRUSTED = "trusted comment: ";

function lines(wrapped) {
  return Buffer.from(wrapped.trim(), "base64").toString("utf8").split(/\r?\n/);
}

function field(line, length, what) {
  const bytes = Buffer.from(line ?? "", "base64");
  if (bytes.length !== length) throw new Error(`the ${what} is not a minisign one`);
  return bytes;
}

/**
 * Throws unless `signature` (the content of a `.sig` file) signs `data` with
 * the key of `publicKey` (the content of a `.pub` file). Only the prehashed
 * form (`ED`), the one Tauri writes, is accepted.
 */
export function verifySignature(data, signature, publicKey) {
  const key = field(lines(publicKey)[1], 42, "public key");
  const [, signed, comment, global] = lines(signature);
  const box = field(signed, 74, "signature");
  if (box.subarray(0, 2).toString() !== "ED") throw new Error("the signature is not prehashed");
  if (!box.subarray(2, 10).equals(key.subarray(2, 10))) throw new Error("the signature is another key's");
  if (!comment?.startsWith(TRUSTED)) throw new Error("the signature has no trusted comment");
  const ed25519 = createPublicKey({
    key: { kty: "OKP", crv: "Ed25519", x: key.subarray(10).toString("base64url") },
    format: "jwk",
  });
  const digest = createHash("blake2b512").update(data).digest();
  const bound = Buffer.concat([box.subarray(10), Buffer.from(comment.slice(TRUSTED.length))]);
  if (!verify(null, digest, ed25519, box.subarray(10)) || !verify(null, bound, ed25519, field(global, 64, "signature"))) {
    throw new Error("the signature does not match");
  }
}
