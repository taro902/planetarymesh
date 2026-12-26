import { isSharedArrayBufferAvailable } from "./sab_bootstrap_fallback.js";

export const WASM_INITIAL_PAGES = 64;
export const WASM_MAX_SHARED_PAGES = 32768;

export interface WasmInstantiationResult {
  readonly instance: WebAssembly.Instance;
  readonly exports: Record<string, unknown>;
  readonly memory: WebAssembly.Memory | null;
  readonly sharedMemory: boolean;
  readonly abiVersion: number;
  readonly sabTotalBytes: number;
  readonly exportFunctionCount: number;
}

function readMemoryFlag(memory: WebAssembly.Memory | null): boolean {
  if (memory === null) {
    return false;
  }
  return typeof SharedArrayBuffer === "function" && memory.buffer instanceof SharedArrayBuffer;
}

function buildImportObject(moduleName: string, fieldName: string, memory: WebAssembly.Memory): WebAssembly.Imports {
  const inner: Record<string, WebAssembly.ImportValue> = {};
  inner[fieldName] = memory;
  const imports: WebAssembly.Imports = {};
  imports[moduleName] = inner;
  return imports;
}

export async function instantiatePlanetaryWasm(
  wasmUrl: string,
  existingMemory?: WebAssembly.Memory,
): Promise<WasmInstantiationResult | null> {
  if (wasmUrl.length === 0) {
    return null;
  }
  const resp = await fetch(wasmUrl);
  if (!resp.ok) {
    return null;
  }
  const rawBytes = await resp.arrayBuffer();
  const compiled = await WebAssembly.compile(rawBytes);
  const importDescs = WebAssembly.Module.imports(compiled);
  const memImport = importDescs.find((imp) => imp.kind === "memory");

  let instance: WebAssembly.Instance;
  let activeMemory: WebAssembly.Memory | null = null;

  if (memImport !== undefined) {
    const modName = memImport.module;
    const fieldName = memImport.name;
    if (existingMemory !== undefined) {
      activeMemory = existingMemory;
      instance = await WebAssembly.instantiate(
        compiled,
        buildImportObject(modName, fieldName, existingMemory),
      );
    } else if (isSharedArrayBufferAvailable()) {
      const tryShared = async (initial: number): Promise<{ instance: WebAssembly.Instance; memory: WebAssembly.Memory } | null> => {
        try {
          const sharedMem = new WebAssembly.Memory({
            initial,
            maximum: WASM_MAX_SHARED_PAGES,
            shared: true,
          });
          const inst = await WebAssembly.instantiate(
            compiled,
            buildImportObject(modName, fieldName, sharedMem),
          );
          return { instance: inst, memory: sharedMem };
        } catch {
          return null;
        }
      };
      const sharedRes = (await tryShared(WASM_INITIAL_PAGES)) ?? (await tryShared(128));
      if (sharedRes !== null) {
        instance = sharedRes.instance;
        activeMemory = sharedRes.memory;
      } else {
        const plainMem = new WebAssembly.Memory({
          initial: WASM_INITIAL_PAGES,
          maximum: WASM_MAX_SHARED_PAGES,
        });
        instance = await WebAssembly.instantiate(
          compiled,
          buildImportObject(modName, fieldName, plainMem),
        );
        activeMemory = plainMem;
      }
    } else {
      const plainMem = new WebAssembly.Memory({
        initial: WASM_INITIAL_PAGES,
        maximum: WASM_MAX_SHARED_PAGES,
      });
      instance = await WebAssembly.instantiate(
        compiled,
        buildImportObject(modName, fieldName, plainMem),
      );
      activeMemory = plainMem;
    }
  } else {
    instance = await WebAssembly.instantiate(compiled, {});
    const expMem = (instance.exports as Record<string, unknown>)["memory"];
    if (expMem instanceof WebAssembly.Memory) {
      activeMemory = expMem;
    }
  }

  const exportsMap = instance.exports as Record<string, unknown>;
  let exportFunctionCount = 0;
  for (const key of Object.keys(exportsMap)) {
    if (typeof exportsMap[key] === "function") {
      exportFunctionCount += 1;
    }
  }

  const abiFn = exportsMap["pm_abi_version"];
  const sabLenFn = exportsMap["pm_sab_total_bytes"];
  const abiVersion = typeof abiFn === "function" ? Number((abiFn as () => number)()) >>> 0 : 0;
  const sabTotalBytes = typeof sabLenFn === "function" ? Number((sabLenFn as () => number)()) >>> 0 : 0;

  return {
    instance,
    exports: exportsMap,
    memory: activeMemory,
    sharedMemory: readMemoryFlag(activeMemory),
    abiVersion,
    sabTotalBytes,
    exportFunctionCount,
  };
}

export interface ZkSumcheckSelfVerifyResult {
  readonly soundnessBits: number;
  readonly runVars: number;
  readonly rounds: number;
  readonly claimHLo: number;
}

export interface LatticeFold16BatchVerifyResult {
  readonly levels: number;
  readonly maxResetNorm: number;
  readonly overflowRejected: boolean;
  readonly depth5Leaves: number;
}

export interface PqRatchetStepVerifyResult {
  readonly statusCode: number;
  readonly tampered: boolean;
  readonly ok: boolean;
  readonly digestHex: string;
}

export interface RlnSlashReceiptVerifyResult {
  readonly byteLength: number;
  readonly magicHex: string;
  readonly receiptHex: string;
}

export interface RooflineTileSelectionResult {
  readonly bm: number;
  readonly bn: number;
  readonly bk: number;
  readonly microBatches: number;
  readonly perBatchUs: number;
}

export interface WasmVerifySuiteRpc {
  zkSumcheckSelfVerify(vVars: number, seed: bigint): ZkSumcheckSelfVerifyResult | null;
  latticeFold16BatchVerify(seed: bigint): LatticeFold16BatchVerifyResult | null;
  pqRatchetStepVerify(epoch: bigint, tamperCt: boolean): PqRatchetStepVerifyResult | null;
  rlnSlashExtractVerify(epoch: bigint): RlnSlashReceiptVerifyResult | null;
  fecGeAdaptStep(pGbBps: number, pBgBps: number): number;
  rooflineSelectTile(smemBytes: number, maxInvoc: number): RooflineTileSelectionResult | null;
}

function bytesToHex(bytes: Uint8Array): string {
  let out = "";
  for (let i = 0; i < bytes.length; i += 1) {
    out += (bytes[i] ?? 0).toString(16).padStart(2, "0");
  }
  return out;
}

export function createWasmVerifySuiteRpc(
  wasm: WasmInstantiationResult,
  scratchBasePtr?: number,
): WasmVerifySuiteRpc | null {
  const mem = wasm.memory;
  if (mem === null) {
    return null;
  }
  let base = scratchBasePtr ?? -1;
  const ensureBase = (): number => {
    if (base >= 0 && base + 256 <= mem.buffer.byteLength) {
      return base;
    }
    const prevPages = mem.grow(1);
    base = prevPages * 65536;
    return base;
  };
  const ex = wasm.exports;
  return {
    zkSumcheckSelfVerify(vVars: number, seed: bigint): ZkSumcheckSelfVerifyResult | null {
      const fn = ex["pm_wasm_zk_sumcheck_self_verify"];
      if (typeof fn !== "function") return null;
      const ptr = ensureBase();
      const rc = Number((fn as (v: number, s: bigint, p: number, l: number) => number)(vVars >>> 0, seed, ptr, 16));
      if (rc < 0) return null;
      const dv = new DataView(mem.buffer, ptr, 16);
      return {
        soundnessBits: dv.getUint32(0, true),
        runVars: dv.getUint32(4, true),
        rounds: dv.getUint32(8, true),
        claimHLo: dv.getUint32(12, true),
      };
    },
    latticeFold16BatchVerify(seed: bigint): LatticeFold16BatchVerifyResult | null {
      const fn = ex["pm_wasm_latticefold16_batch_verify"];
      if (typeof fn !== "function") return null;
      const ptr = ensureBase();
      const rc = Number((fn as (s: bigint, p: number, l: number) => number)(seed, ptr, 16));
      if (rc < 0) return null;
      const dv = new DataView(mem.buffer, ptr, 16);
      return {
        levels: dv.getUint32(0, true),
        maxResetNorm: dv.getUint32(4, true),
        overflowRejected: dv.getUint32(8, true) === 1,
        depth5Leaves: dv.getUint32(12, true),
      };
    },
    pqRatchetStepVerify(epoch: bigint, tamperCt: boolean): PqRatchetStepVerifyResult | null {
      const fn = ex["pm_wasm_pq_ratchet_step_verify"];
      if (typeof fn !== "function") return null;
      const ptr = ensureBase();
      const rc = Number((fn as (e: bigint, t: number, p: number, l: number) => number)(epoch, tamperCt ? 1 : 0, ptr, 32));
      if (rc < 0) return null;
      const slice = new Uint8Array(mem.buffer, ptr, 32);
      return {
        statusCode: rc,
        tampered: tamperCt,
        ok: tamperCt ? rc === 2 : rc === 1,
        digestHex: bytesToHex(slice),
      };
    },
    rlnSlashExtractVerify(epoch: bigint): RlnSlashReceiptVerifyResult | null {
      const fn = ex["pm_wasm_rln_slash_extract_verify"];
      if (typeof fn !== "function") return null;
      const ptr = ensureBase();
      const rc = Number((fn as (e: bigint, p: number, l: number) => number)(epoch, ptr, 128));
      if (rc !== 128) return null;
      const slice = new Uint8Array(mem.buffer, ptr, 128);
      return {
        byteLength: rc,
        magicHex: bytesToHex(slice.subarray(0, 4)).toUpperCase(),
        receiptHex: bytesToHex(slice),
      };
    },
    fecGeAdaptStep(pGbBps: number, pBgBps: number): number {
      const fn = ex["pm_wasm_fec_ge_adapt_step"];
      if (typeof fn !== "function") return -1;
      return Number((fn as (a: number, b: number) => number)(pGbBps >>> 0, pBgBps >>> 0));
    },
    rooflineSelectTile(smemBytes: number, maxInvoc: number): RooflineTileSelectionResult | null {
      const fn = ex["pm_wasm_roofline_select_tile"];
      if (typeof fn !== "function") return null;
      const packed = BigInt((fn as (s: number, m: number) => bigint)(smemBytes >>> 0, maxInvoc >>> 0));
      if (packed === 0n) return null;
      return {
        bm: Number((packed >> 48n) & 0xffffn),
        bn: Number((packed >> 32n) & 0xffffn),
        bk: Number((packed >> 24n) & 0xffn),
        microBatches: Number((packed >> 16n) & 0xffn),
        perBatchUs: Number(packed & 0xffffn),
      };
    },
  };
}

