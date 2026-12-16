export interface NonExtractableIdentity {
  readonly algorithm: "ECDSA-P256" | "Ed25519";
  readonly keyPair: CryptoKeyPair;
  readonly publicKeySpki: Uint8Array;
}

export function fillSecureRandomBytes(dst: Uint8Array): Uint8Array {
  if (typeof crypto === "undefined" || typeof crypto.getRandomValues !== "function") {
    throw new Error("WebCrypto CSPRNG unavailable");
  }
  const chunkLimit = 65536;
  for (let off = 0; off < dst.length; off += chunkLimit) {
    const end = Math.min(off + chunkLimit, dst.length);
    const tmp = new Uint8Array(end - off);
    crypto.getRandomValues(tmp);
    dst.set(tmp, off);
  }
  return dst;
}

export async function generateNonExtractableIdentity(): Promise<NonExtractableIdentity> {
  if (typeof crypto === "undefined" || crypto.subtle === undefined) {
    throw new Error("WebCrypto SubtleCrypto unavailable");
  }

  try {
    const edPair = (await crypto.subtle.generateKey(
      { name: "Ed25519" },
      false,
      ["sign", "verify"],
    )) as CryptoKeyPair;
    const spki = new Uint8Array(await crypto.subtle.exportKey("spki", edPair.publicKey));
    return {
      algorithm: "Ed25519",
      keyPair: edPair,
      publicKeySpki: spki,
    };
  } catch {
    const ecdsaPair = await crypto.subtle.generateKey(
      { name: "ECDSA", namedCurve: "P-256" },
      false,
      ["sign", "verify"],
    );
    const spki = new Uint8Array(await crypto.subtle.exportKey("spki", ecdsaPair.publicKey));
    return {
      algorithm: "ECDSA-P256",
      keyPair: ecdsaPair,
      publicKeySpki: spki,
    };
  }
}

export async function signWithNonExtractableKey(
  identity: NonExtractableIdentity,
  message: Uint8Array,
): Promise<Uint8Array> {
  const buf = message.buffer.slice(
    message.byteOffset,
    message.byteOffset + message.byteLength,
  ) as ArrayBuffer;
  const alg: AlgorithmIdentifier | EcdsaParams =
    identity.algorithm === "Ed25519"
      ? { name: "Ed25519" }
      : { name: "ECDSA", hash: "SHA-256" };
  const sig = await crypto.subtle.sign(alg, identity.keyPair.privateKey, buf);
  return new Uint8Array(sig);
}

export async function verifyWithIdentityPublicKey(
  identity: NonExtractableIdentity,
  message: Uint8Array,
  signature: Uint8Array,
): Promise<boolean> {
  const msgBuf = message.buffer.slice(
    message.byteOffset,
    message.byteOffset + message.byteLength,
  ) as ArrayBuffer;
  const sigBuf = signature.buffer.slice(
    signature.byteOffset,
    signature.byteOffset + signature.byteLength,
  ) as ArrayBuffer;
  const alg: AlgorithmIdentifier | EcdsaParams =
    identity.algorithm === "Ed25519"
      ? { name: "Ed25519" }
      : { name: "ECDSA", hash: "SHA-256" };
  return crypto.subtle.verify(alg, identity.keyPair.publicKey, sigBuf, msgBuf);
}