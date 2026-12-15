struct QueueControl {
    head: atomic<u32>,
    tail: atomic<u32>,
    completed: atomic<u32>,
    errors: atomic<u32>,
    vram_len_u32: u32,
    max_iters: u32,
    pad0: u32,
    pad1: u32,
}

struct IndirectTask {
    opcode: u32,
    flags: u32,
    workgroups_x: u32,
    workgroups_y: u32,
    workgroups_z: u32,
    src_a_offset: u32,
    src_b_offset: u32,
    dst_offset: u32,
    dim_m: u32,
    dim_n: u32,
    dim_k: u32,
    stride: u32,
    epoch_seq: u32,
    task_id: u32,
    param0: u32,
    param1: u32,
}

struct DispatchIndirectArgs {
    workgroups_x: u32,
    workgroups_y: u32,
    workgroups_z: u32,
}

@group(0) @binding(0) var<storage, read_write> queue_ctrl: QueueControl;
@group(0) @binding(1) var<storage, read> task_ring: array<IndirectTask, 256>;
@group(0) @binding(2) var<storage, read_write> indirect_args: DispatchIndirectArgs;
@group(0) @binding(3) var<storage, read_write> vram_arena: array<u32>;

const QUEUE_MASK: u32 = 255u;
const MAX_WG_X: u32 = 65535u;
const MAX_PERSISTENT_ITERS: u32 = 16u;
const WG_SIZE: u32 = 64u;

var<workgroup> wg_task: IndirectTask;
var<workgroup> wg_valid: u32;

@compute @workgroup_size(1, 1, 1)
fn prepare_indirect_dispatch() {
    let h = atomicLoad(&queue_ctrl.head);
    let t = atomicLoad(&queue_ctrl.tail);
    let pending = t - h;
    let clamped = min(pending, MAX_WG_X);
    indirect_args.workgroups_x = clamped;
    if (clamped == 0u) {
        indirect_args.workgroups_y = 0u;
        indirect_args.workgroups_z = 0u;
    } else {
        indirect_args.workgroups_y = 1u;
        indirect_args.workgroups_z = 1u;
    }
}

@compute @workgroup_size(64, 1, 1)
fn persistent_megakernel_step(
    @builtin(local_invocation_id) local_id: vec3<u32>,
) {
    let lid = local_id.x;
    let arena_len = arrayLength(&vram_arena);

    for (var step: u32 = 0u; step < MAX_PERSISTENT_ITERS; step = step + 1u) {
        if (lid == 0u) {
            wg_valid = 0u;
            let cur_tail = atomicLoad(&queue_ctrl.tail);
            let cur_head = atomicLoad(&queue_ctrl.head);
            if (cur_head != cur_tail) {
                let res = atomicCompareExchangeWeak(&queue_ctrl.head, cur_head, cur_head + 1u);
                if (res.exchanged) {
                    wg_task = task_ring[cur_head & QUEUE_MASK];
                    wg_valid = 1u;
                }
            }
        }
        workgroupBarrier();

        if (wg_valid == 1u) {
            let op = wg_task.opcode;
            let count = min(wg_task.dim_m * wg_task.dim_n, 4096u);
            if (op == 1u || op == 5u) {
                var idx: u32 = lid;
                loop {
                    if (idx >= count) {
                        break;
                    }
                    let ia = wg_task.src_a_offset + idx;
                    let ib = wg_task.src_b_offset + idx;
                    let id = wg_task.dst_offset + idx;
                    if (ia < arena_len && ib < arena_len && id < arena_len) {
                        let a_val = vram_arena[ia];
                        let b_val = vram_arena[ib];
                        if (op == 1u) {
                            vram_arena[id] = (a_val * b_val) % 251u;
                        } else {
                            vram_arena[id] = a_val + b_val;
                        }
                    }
                    idx = idx + WG_SIZE;
                }
            }
        }
        workgroupBarrier();

        if (lid == 0u && wg_valid == 1u) {
            atomicAdd(&queue_ctrl.completed, 1u);
        }
        workgroupBarrier();
    }
}