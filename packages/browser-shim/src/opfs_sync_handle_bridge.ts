export const OPFS_PAGE_BYTES = 4096;
export const OPFS_LEAF_PAGES = 70;
export const OPFS_LEAF_BYTES = 286720;
export const SAFARI_ITP_TTL_MS = 7 * 24 * 3600 * 1000;

export interface SyncAccessHandleLike {
  getSize(): number;
  read(buffer: ArrayBufferView, options?: { at?: number }): number;
  write(buffer: ArrayBufferView, options?: { at?: number }): number;
  flush(): void;
  truncate(newSize: number): void;
  close(): void;
}

interface FileHandleWithSync {
  createSyncAccessHandle(): Promise<SyncAccessHandleLike>;
}

interface StorageDirectoryLike {
  getFileHandle(name: string, options?: { create?: boolean }): Promise<FileHandleWithSync>;
}

export class OpfsSyncHandleBridge {
  private handle: SyncAccessHandleLike | null = null;
  private lastTouchMs = Date.now();
  private readonly fileName: string;
  private openGen = 0;

  public constructor(fileName = "planetarymesh_dag_store.bin") {
    this.fileName = fileName;
  }

  public isOpen(): boolean {
    return this.handle !== null;
  }

  public async open(): Promise<void> {
    if (this.handle !== null) {
      return;
    }
    const gen = ++this.openGen;
    const nav = navigator as unknown as {
      storage?: { getDirectory?: () => Promise<StorageDirectoryLike> };
    };
    if (typeof nav.storage?.getDirectory !== "function") {
      throw new Error("OPFS StorageManager.getDirectory unavailable");
    }
    const root = await nav.storage.getDirectory();
    if (gen !== this.openGen || this.handle !== null) {
      return;
    }
    const fileHandle = await root.getFileHandle(this.fileName, { create: true });
    if (gen !== this.openGen || this.handle !== null) {
      return;
    }
    if (typeof fileHandle.createSyncAccessHandle !== "function") {
      throw new Error("OPFS FileSystemSyncAccessHandle requires dedicated Worker context");
    }
    const opened = await fileHandle.createSyncAccessHandle();
    if (gen !== this.openGen || this.handle !== null) {
      opened.close();
      return;
    }
    this.handle = opened;
    this.lastTouchMs = Date.now();
  }

  public attachInjectedHandle(handle: SyncAccessHandleLike): void {
    this.openGen += 1;
    if (this.handle !== null && this.handle !== handle) {
      this.handle.close();
    }
    this.handle = handle;
    this.lastTouchMs = Date.now();
  }

  public readPage4KiB(pageIndex: number, dst: Uint8Array): number {
    if (!Number.isSafeInteger(pageIndex) || pageIndex < 0) {
      throw new RangeError(`Invalid OPFS pageIndex: ${pageIndex}`);
    }
    if (dst.byteLength !== OPFS_PAGE_BYTES) {
      throw new RangeError(`Expected exact 4096-byte page buffer, got ${dst.byteLength}`);
    }
    const h = this.requireHandle();
    const read = h.read(dst, { at: pageIndex * OPFS_PAGE_BYTES });
    this.lastTouchMs = Date.now();
    return read;
  }

  public writePage4KiB(pageIndex: number, src: Uint8Array): number {
    if (!Number.isSafeInteger(pageIndex) || pageIndex < 0) {
      throw new RangeError(`Invalid OPFS pageIndex: ${pageIndex}`);
    }
    if (src.byteLength !== OPFS_PAGE_BYTES) {
      throw new RangeError(`Expected exact 4096-byte page buffer, got ${src.byteLength}`);
    }
    const h = this.requireHandle();
    const written = h.write(src, { at: pageIndex * OPFS_PAGE_BYTES });
    this.lastTouchMs = Date.now();
    return written;
  }

  public writeLeaf280KiB(leafIndex: number, leafBytes: Uint8Array, firstDataPage = 2): void {
    if (!Number.isSafeInteger(leafIndex) || leafIndex < 0 || !Number.isSafeInteger(firstDataPage) || firstDataPage < 0) {
      throw new RangeError(`Invalid OPFS leaf offset: leaf=${leafIndex} first=${firstDataPage}`);
    }
    if (leafBytes.byteLength !== OPFS_LEAF_BYTES) {
      throw new RangeError(`Expected exact 286720-byte leaf, got ${leafBytes.byteLength}`);
    }
    const h = this.requireHandle();
    const byteOffset = (firstDataPage + leafIndex * OPFS_LEAF_PAGES) * OPFS_PAGE_BYTES;
    const written = h.write(leafBytes, { at: byteOffset });
    if (written !== OPFS_LEAF_BYTES) {
      throw new Error(`Short OPFS leaf write: ${written} != ${OPFS_LEAF_BYTES}`);
    }
    this.lastTouchMs = Date.now();
  }

  public readLeaf280KiB(leafIndex: number, dst: Uint8Array, firstDataPage = 2): void {
    if (!Number.isSafeInteger(leafIndex) || leafIndex < 0 || !Number.isSafeInteger(firstDataPage) || firstDataPage < 0) {
      throw new RangeError(`Invalid OPFS leaf offset: leaf=${leafIndex} first=${firstDataPage}`);
    }
    if (dst.byteLength !== OPFS_LEAF_BYTES) {
      throw new RangeError(`Expected exact 286720-byte leaf buffer, got ${dst.byteLength}`);
    }
    const h = this.requireHandle();
    const byteOffset = (firstDataPage + leafIndex * OPFS_LEAF_PAGES) * OPFS_PAGE_BYTES;
    const read = h.read(dst, { at: byteOffset });
    if (read !== OPFS_LEAF_BYTES) {
      throw new Error(`Short OPFS leaf read: ${read} != ${OPFS_LEAF_BYTES}`);
    }
    this.lastTouchMs = Date.now();
  }

  public flush(): void {
    this.requireHandle().flush();
    this.lastTouchMs = Date.now();
  }

  public getSizeBytes(): number {
    return this.requireHandle().getSize();
  }

  public millisecondsUntilSafariItpExpiry(nowMs = Date.now()): number {
    const elapsed = Math.max(0, nowMs - this.lastTouchMs);
    return Math.max(0, SAFARI_ITP_TTL_MS - elapsed);
  }

  public close(): void {
    this.openGen += 1;
    if (this.handle !== null) {
      this.handle.close();
      this.handle = null;
    }
  }

  private requireHandle(): SyncAccessHandleLike {
    if (this.handle === null) {
      throw new Error("OPFS SyncAccessHandle is not open");
    }
    return this.handle;
  }
}