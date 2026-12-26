export type BrowserEngineId =
    | "chromium-dawn"
    | "chrome-canary-subgroups"
    | "firefox-nightly-wgpu"
    | "webkit-metal";

export interface BrowserMatrixTarget {
    readonly id: BrowserEngineId;
    readonly requiresCoopCoepCorp: boolean;
    readonly expectSubgroups: boolean;
    readonly expectTimestampQuery: boolean;
    readonly maxUiFrameUs: number;
    readonly maxCoreBrotliBytes: number;
    readonly maxUiBrotliBytes: number;
    readonly expectedHeadlessUiBytes: number;
}

export interface BrowserRunTelemetry {
    readonly targetId: BrowserEngineId;
    readonly crossOriginIsolated: boolean;
    readonly sharedArrayBufferAvailable: boolean;
    readonly webgpuAdapterFound: boolean;
    readonly subgroupsActive: boolean;
    readonly timestampQueryActive: boolean;
    readonly measuredUiGpuUs: number;
    readonly activeAgentsAfterOverrun: number;
    readonly coreBrotliBytes: number;
    readonly uiBrotliBytes: number;
    readonly headlessUiBytes: number;
    readonly wasmExportCount: number;
    readonly forensicJsonFnv64Len: number;
    readonly forensicContainsPii: boolean;
}

export interface MatrixAssertionResult {
    readonly targetId: BrowserEngineId;
    readonly passed: boolean;
    readonly failures: readonly string[];
}

export const CANONICAL_WEBGPU_MATRIX: readonly BrowserMatrixTarget[] = [
    {
        id: "chromium-dawn",
        requiresCoopCoepCorp: true,
        expectSubgroups: false,
        expectTimestampQuery: true,
        maxUiFrameUs: 300,
        maxCoreBrotliBytes: 370688,
        maxUiBrotliBytes: 49152,
        expectedHeadlessUiBytes: 0,
    },
    {
        id: "chrome-canary-subgroups",
        requiresCoopCoepCorp: true,
        expectSubgroups: true,
        expectTimestampQuery: true,
        maxUiFrameUs: 300,
        maxCoreBrotliBytes: 370688,
        maxUiBrotliBytes: 49152,
        expectedHeadlessUiBytes: 0,
    },
    {
        id: "firefox-nightly-wgpu",
        requiresCoopCoepCorp: true,
        expectSubgroups: false,
        expectTimestampQuery: false,
        maxUiFrameUs: 300,
        maxCoreBrotliBytes: 370688,
        maxUiBrotliBytes: 49152,
        expectedHeadlessUiBytes: 0,
    },
    {
        id: "webkit-metal",
        requiresCoopCoepCorp: true,
        expectSubgroups: true,
        expectTimestampQuery: false,
        maxUiFrameUs: 300,
        maxCoreBrotliBytes: 370688,
        maxUiBrotliBytes: 49152,
        expectedHeadlessUiBytes: 0,
    },
];

export function evaluateBrowserMatrixRow(
    spec: BrowserMatrixTarget,
    run: BrowserRunTelemetry,
): MatrixAssertionResult {
    const failures: string[] = [];
    if (spec.id !== run.targetId) {
        failures.push("target_id_mismatch");
    }
    if (spec.requiresCoopCoepCorp && !run.crossOriginIsolated) {
        failures.push("missing_coop_coep_corp_isolation");
    }
    if (!run.sharedArrayBufferAvailable) {
        failures.push("sab_unavailable");
    }
    if (!run.webgpuAdapterFound) {
        failures.push("webgpu_adapter_missing");
    }
    if (spec.expectSubgroups && !run.subgroupsActive) {
        failures.push("expected_subgroups_inactive");
    }
    if (spec.expectTimestampQuery && !run.timestampQueryActive) {
        failures.push("expected_timestamp_query_inactive");
    }
    if (run.measuredUiGpuUs > spec.maxUiFrameUs) {
        failures.push("ui_gpu_budget_exceeded_300us");
    }
    if (run.activeAgentsAfterOverrun < 1024 || run.activeAgentsAfterOverrun > 16384) {
        failures.push("governor_agent_clamp_violated");
    }
    if (run.coreBrotliBytes > spec.maxCoreBrotliBytes) {
        failures.push("core_brotli_exceeded_370688b");
    }
    if (run.uiBrotliBytes > spec.maxUiBrotliBytes) {
        failures.push("ui_brotli_exceeded_49152b");
    }
    if (run.headlessUiBytes !== spec.expectedHeadlessUiBytes) {
        failures.push("headless_ui_not_zero_bytes");
    }
    if (run.wasmExportCount !== 73) {
        failures.push("wasm_export_count_not_73");
    }
    if (run.forensicJsonFnv64Len !== 16 || run.forensicContainsPii) {
        failures.push("forensic_export_integrity_failed");
    }
    return {
        targetId: spec.id,
        passed: failures.length === 0,
        failures,
    };
}

export function evaluateFullWebGpuMatrix(
    runs: readonly BrowserRunTelemetry[],
): { readonly allPassed: boolean; readonly results: readonly MatrixAssertionResult[] } {
    const results: MatrixAssertionResult[] = [];
    let allPassed = runs.length === CANONICAL_WEBGPU_MATRIX.length;
    for (let i = 0; i < CANONICAL_WEBGPU_MATRIX.length; i += 1) {
        const spec = CANONICAL_WEBGPU_MATRIX[i];
        const run = runs[i];
        if (spec === undefined || run === undefined) {
            allPassed = false;
            continue;
        }
        const res = evaluateBrowserMatrixRow(spec, run);
        results.push(res);
        if (!res.passed) {
            allPassed = false;
        }
    }
    return { allPassed, results };
}