use pm_abi::sab_ext_cl9_cl12::{
    SabExtCl9Cl12Error, SabExtCl9Cl12Snapshot, SAB_CL13_WORD_BASE,
};
use pm_wgsl_jit::indirect_megakernel::{
    IndirectKernelTask, IndirectQueueError, IndirectWorkQueue, MegaKernelOpcode,
    INDIRECT_QUEUE_CAP, MAX_WORKGROUPS_PER_DIM,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GpuQueueFmeaError {
    Queue(IndirectQueueError),
    Sab(SabExtCl9Cl12Error),
    InvariantViolated,
}

impl From<IndirectQueueError> for GpuQueueFmeaError {
    fn from(e: IndirectQueueError) -> Self {
        Self::Queue(e)
    }
}

impl From<SabExtCl9Cl12Error> for GpuQueueFmeaError {
    fn from(e: SabExtCl9Cl12Error) -> Self {
        Self::Sab(e)
    }
}

pub fn run_scenario() -> Result<(), GpuQueueFmeaError> {
    let arena_len = 65_536u32;
    let mut queue = IndirectWorkQueue::new(arena_len);
    let base_task = IndirectKernelTask {
        opcode: MegaKernelOpcode::GemmRns4 as u32,
        flags: 0,
        workgroups_x: 8,
        workgroups_y: 1,
        workgroups_z: 1,
        src_a_offset_u32: 0,
        src_b_offset_u32: 4_096,
        dst_offset_u32: 8_192,
        dim_m: 32,
        dim_n: 32,
        dim_k: 32,
        stride_u32: 32,
        epoch_seq: 1,
        task_id: 0,
        param0: 0,
        param1: 0,
    };

    for i in 0..INDIRECT_QUEUE_CAP {
        let mut t = base_task;
        t.task_id = i as u32;
        let slot = queue.enqueue(t)?;
        if slot != i {
            return Err(GpuQueueFmeaError::InvariantViolated);
        }
    }

    if queue.enqueue(base_task) != Err(IndirectQueueError::QueueFull) {
        return Err(GpuQueueFmeaError::InvariantViolated);
    }
    if queue.telemetry().queue_full_drops != 1 {
        return Err(GpuQueueFmeaError::InvariantViolated);
    }

    let args = queue.prepare_dispatch_indirect_args();
    if args.workgroups_x != (INDIRECT_QUEUE_CAP as u32) || args.workgroups_y != 1 {
        return Err(GpuQueueFmeaError::InvariantViolated);
    }

    let mut oob = base_task;
    oob.dst_offset_u32 = arena_len - 16;
    if queue.enqueue(oob) != Err(IndirectQueueError::VramSliceOutOfBounds) {
        return Err(GpuQueueFmeaError::InvariantViolated);
    }

    let mut unaligned = base_task;
    unaligned.src_a_offset_u32 = 3;
    if queue.enqueue(unaligned) != Err(IndirectQueueError::UnalignedVramOffset) {
        return Err(GpuQueueFmeaError::InvariantViolated);
    }

    let mut huge_wg = base_task;
    huge_wg.workgroups_x = MAX_WORKGROUPS_PER_DIM + 1;
    if queue.enqueue(huge_wg) != Err(IndirectQueueError::WorkgroupsExceedWebGpuLimit) {
        return Err(GpuQueueFmeaError::InvariantViolated);
    }

    for i in 0..INDIRECT_QUEUE_CAP {
        let claimed = queue.gpu_claim_next()?;
        if claimed.task_id != i as u32 {
            return Err(GpuQueueFmeaError::InvariantViolated);
        }
        queue.gpu_retire_completed(1);
    }
    if queue.pending_len() != 0 || queue.telemetry().commands_completed != INDIRECT_QUEUE_CAP as u32
    {
        return Err(GpuQueueFmeaError::InvariantViolated);
    }

    let prefix = queue.telemetry().to_cl12_prefix_words();
    let mut cl12 = [0i32; 12];
    cl12[0..6].copy_from_slice(&prefix);
    let snap = SabExtCl9Cl12Snapshot {
        mpc_words: [1, 2, 3, 4, 0, 0, 2048, 0, 64],
        ivc_words: [4, 3, 1, 0, 3, 0, 25_624, 2],
        moe_words: [1, 64, 0, 1, 1, 1, 1, 2, 12_000],
        indirect_post_words: cl12,
    };
    let mut ctrl = [0i32; SAB_CL13_WORD_BASE + 16];
    snap.write_to_control_words(&mut ctrl)?;
    let read_back = SabExtCl9Cl12Snapshot::read_from_control_words(&ctrl)?;
    if read_back != snap {
        return Err(GpuQueueFmeaError::InvariantViolated);
    }
    Ok(())
}

#[test]
fn fmea_p7_gpu_indirect_queue_saturation() -> Result<(), GpuQueueFmeaError> {
    run_scenario()
}