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
