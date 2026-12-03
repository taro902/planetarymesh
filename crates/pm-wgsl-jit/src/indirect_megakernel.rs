pub const INDIRECT_QUEUE_CAP: usize = 256;
pub const INDIRECT_QUEUE_MASK: u32 = (INDIRECT_QUEUE_CAP as u32) - 1;
pub const INDIRECT_TASK_BYTES: usize = 64;
pub const DISPATCH_INDIRECT_ARGS_BYTES: usize = 12;
pub const MAX_WORKGROUPS_PER_DIM: u32 = 65_535;
pub const MAX_TOTAL_WORKGROUPS_PER_TASK: u32 = 262_144;
pub const PERSISTENT_WORKGROUP_THREADS: u32 = 64;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum MegaKernelOpcode {
    GemmRns4 = 1,
    FlashAttnQ824 = 2,
    E8Quantize = 3,
    MoeGatingTop2 = 4,
    ResidualAddNorm = 5,
    NoOpBarrier = 6,
}

impl MegaKernelOpcode {
    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            1 => Some(Self::GemmRns4),
            2 => Some(Self::FlashAttnQ824),
            3 => Some(Self::E8Quantize),
            4 => Some(Self::MoeGatingTop2),
            5 => Some(Self::ResidualAddNorm),
            6 => Some(Self::NoOpBarrier),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum IndirectQueueError {
    QueueFull,
    QueueEmpty,
    InvalidOpcode,
    ZeroWorkgroups,
    WorkgroupsExceedWebGpuLimit,
    VramSliceOutOfBounds,
    UnalignedVramOffset,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct DispatchIndirectArgs {
    pub workgroups_x: u32,
    pub workgroups_y: u32,
    pub workgroups_z: u32,
}

impl DispatchIndirectArgs {
    pub const fn to_le_bytes(self) -> [u8; DISPATCH_INDIRECT_ARGS_BYTES] {
        let x = self.workgroups_x.to_le_bytes();
        let y = self.workgroups_y.to_le_bytes();
        let z = self.workgroups_z.to_le_bytes();
        [
            x[0], x[1], x[2], x[3],
            y[0], y[1], y[2], y[3],
            z[0], z[1], z[2], z[3],
        ]
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct IndirectKernelTask {
    pub opcode: u32,
    pub flags: u32,
    pub workgroups_x: u32,
    pub workgroups_y: u32,
    pub workgroups_z: u32,
    pub src_a_offset_u32: u32,
    pub src_b_offset_u32: u32,
    pub dst_offset_u32: u32,
    pub dim_m: u32,
    pub dim_n: u32,
    pub dim_k: u32,
    pub stride_u32: u32,
    pub epoch_seq: u32,
    pub task_id: u32,
    pub param0: u32,
    pub param1: u32,
}

impl IndirectKernelTask {
    pub const fn to_u32_words(&self) -> [u32; 16] {
        [
            self.opcode,
            self.flags,
            self.workgroups_x,
            self.workgroups_y,
            self.workgroups_z,
            self.src_a_offset_u32,
            self.src_b_offset_u32,
            self.dst_offset_u32,
            self.dim_m,
            self.dim_n,
            self.dim_k,
            self.stride_u32,
            self.epoch_seq,
            self.task_id,
            self.param0,
            self.param1,
        ]
    }

    pub fn validate(&self, vram_arena_u32_len: u32) -> Result<(), IndirectQueueError> {
        if MegaKernelOpcode::from_u32(self.opcode).is_none() {
            return Err(IndirectQueueError::InvalidOpcode);
        }
        if self.workgroups_x == 0 || self.workgroups_y == 0 || self.workgroups_z == 0 {
            return Err(IndirectQueueError::ZeroWorkgroups);
        }
        if self.workgroups_x > MAX_WORKGROUPS_PER_DIM
            || self.workgroups_y > MAX_WORKGROUPS_PER_DIM
            || self.workgroups_z > MAX_WORKGROUPS_PER_DIM
        {
            return Err(IndirectQueueError::WorkgroupsExceedWebGpuLimit);
        }
        let total_wg = u64::from(self.workgroups_x)
            .saturating_mul(u64::from(self.workgroups_y))
            .saturating_mul(u64::from(self.workgroups_z));
        if total_wg > u64::from(MAX_TOTAL_WORKGROUPS_PER_TASK) {
            return Err(IndirectQueueError::WorkgroupsExceedWebGpuLimit);
        }
        if (self.src_a_offset_u32 & 3) != 0
            || (self.src_b_offset_u32 & 3) != 0
            || (self.dst_offset_u32 & 3) != 0
        {
            return Err(IndirectQueueError::UnalignedVramOffset);
        }
        let span_a = u64::from(self.dim_m).saturating_mul(u64::from(self.dim_k));
        let span_b = u64::from(self.dim_k).saturating_mul(u64::from(self.dim_n));
        let span_dst = u64::from(self.dim_m).saturating_mul(u64::from(self.dim_n));
        let limit = u64::from(vram_arena_u32_len);
        if u64::from(self.src_a_offset_u32).saturating_add(span_a) > limit
            || u64::from(self.src_b_offset_u32).saturating_add(span_b) > limit
            || u64::from(self.dst_offset_u32).saturating_add(span_dst) > limit
        {
            return Err(IndirectQueueError::VramSliceOutOfBounds);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct IndirectQueueTelemetry {
    pub head: u32,
    pub tail: u32,
    pub commands_dispatched: u32,
    pub commands_completed: u32,
    pub queue_full_drops: u32,
    pub active_workgroups: u32,
}

impl IndirectQueueTelemetry {
    pub const fn to_cl12_prefix_words(&self) -> [i32; 6] {
        [
            self.head as i32,
            self.tail as i32,
            self.commands_dispatched as i32,
            self.commands_completed as i32,
            self.queue_full_drops as i32,
            self.active_workgroups as i32,
        ]
    }
}

pub struct IndirectWorkQueue {
    ring: [IndirectKernelTask; INDIRECT_QUEUE_CAP],
    head: u32,
    tail: u32,
    vram_arena_u32_len: u32,
    telemetry: IndirectQueueTelemetry,
}

impl IndirectWorkQueue {
    pub const fn new(vram_arena_u32_len: u32) -> Self {
        Self {
            ring: [IndirectKernelTask {
                opcode: 0,
                flags: 0,
                workgroups_x: 0,
                workgroups_y: 0,
                workgroups_z: 0,
                src_a_offset_u32: 0,
                src_b_offset_u32: 0,
                dst_offset_u32: 0,
                dim_m: 0,
                dim_n: 0,
                dim_k: 0,
                stride_u32: 0,
                epoch_seq: 0,
                task_id: 0,
                param0: 0,
                param1: 0,
            }; INDIRECT_QUEUE_CAP],
            head: 0,
            tail: 0,
            vram_arena_u32_len,
            telemetry: IndirectQueueTelemetry {
                head: 0,
                tail: 0,
                commands_dispatched: 0,
                commands_completed: 0,
                queue_full_drops: 0,
                active_workgroups: 0,
            },
        }
    }

    pub const fn pending_len(&self) -> u32 {
        self.tail.wrapping_sub(self.head)
    }

    pub const fn telemetry(&self) -> IndirectQueueTelemetry {
        self.telemetry
    }

    pub fn enqueue(&mut self, task: IndirectKernelTask) -> Result<usize, IndirectQueueError> {
        task.validate(self.vram_arena_u32_len)?;
        if self.pending_len() >= (INDIRECT_QUEUE_CAP as u32) {
            self.telemetry.queue_full_drops = self.telemetry.queue_full_drops.saturating_add(1);
            return Err(IndirectQueueError::QueueFull);
        }
        let slot = (self.tail & INDIRECT_QUEUE_MASK) as usize;
        self.ring[slot] = task;
        self.tail = self.tail.wrapping_add(1);
        self.telemetry.tail = self.tail;
        self.telemetry.commands_dispatched = self.telemetry.commands_dispatched.saturating_add(1);
        Ok(slot)
    }

    pub fn prepare_dispatch_indirect_args(&mut self) -> DispatchIndirectArgs {
        let pending = self.pending_len();
        let wg_x = if pending > MAX_WORKGROUPS_PER_DIM {
            MAX_WORKGROUPS_PER_DIM
        } else {
            pending
        };
        self.telemetry.active_workgroups = wg_x;
        DispatchIndirectArgs {
            workgroups_x: wg_x,
            workgroups_y: if wg_x == 0 { 0 } else { 1 },
            workgroups_z: if wg_x == 0 { 0 } else { 1 },
        }
    }

    pub fn gpu_claim_next(&mut self) -> Result<IndirectKernelTask, IndirectQueueError> {
        if self.pending_len() == 0 {
            return Err(IndirectQueueError::QueueEmpty);
        }
        let slot = (self.head & INDIRECT_QUEUE_MASK) as usize;
        let task = self.ring[slot];
        self.head = self.head.wrapping_add(1);
        self.telemetry.head = self.head;
        Ok(task)
    }

    pub fn gpu_retire_completed(&mut self, count: u32) {
        self.telemetry.commands_completed =
            self.telemetry.commands_completed.saturating_add(count);
        self.telemetry.active_workgroups = self.pending_len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indirect_queue_lifecycle_and_bounds_guard() -> Result<(), IndirectQueueError> {
        let mut q = IndirectWorkQueue::new(65_536);
        let valid = IndirectKernelTask {
            opcode: MegaKernelOpcode::GemmRns4 as u32,
            flags: 0,
            workgroups_x: 16,
            workgroups_y: 1,
            workgroups_z: 1,
            src_a_offset_u32: 0,
            src_b_offset_u32: 4_096,
            dst_offset_u32: 8_192,
            dim_m: 64,
            dim_n: 64,
            dim_k: 64,
            stride_u32: 64,
            epoch_seq: 1,
            task_id: 42,
            param0: 0,
            param1: 0,
        };
        assert_eq!(q.enqueue(valid)?, 0);
        assert_eq!(q.pending_len(), 1);
        let args = q.prepare_dispatch_indirect_args();
        assert_eq!(args.workgroups_x, 1);
        assert_eq!(args.workgroups_y, 1);
        assert_eq!(args.workgroups_z, 1);

        let claimed = q.gpu_claim_next()?;
        assert_eq!(claimed.task_id, 42);
        q.gpu_retire_completed(1);
        assert_eq!(q.pending_len(), 0);
        assert_eq!(q.telemetry().commands_completed, 1);

        let mut oob = valid;
        oob.dst_offset_u32 = 64_000;
        assert_eq!(q.enqueue(oob), Err(IndirectQueueError::VramSliceOutOfBounds));

        let mut bad_wg = valid;
        bad_wg.workgroups_x = MAX_WORKGROUPS_PER_DIM + 1;
        assert_eq!(q.enqueue(bad_wg), Err(IndirectQueueError::WorkgroupsExceedWebGpuLimit));
        Ok(())
    }
}