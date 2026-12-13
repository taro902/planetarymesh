#![no_std]

pub mod flight_recorder_delta_varint;
pub mod gpu_frame_budget_pid;
pub mod histogram_n2_readback_ctrl;
pub mod octahedral_sphere_packer;
pub mod spsc_shadow_ring;
pub mod waitfree_triple_buffer;

pub use flight_recorder_delta_varint::{
    FlightRecorderDecoder, FlightRecorderEncoder, FlightRecorderError, FlightRecorderSample,
    decode_leb128_u64, encode_leb128_u64, zigzag_decode_i64, zigzag_encode_i64,
};
pub use gpu_frame_budget_pid::{
    GPU_BUDGET_STAGE_US, GPU_FRAME_BUDGET_US, GPU_MAX_DPR_Q8, GPU_MAX_HEIGHT_PX,
    GPU_MIN_SCALE_Q12, GPU_SCALE_ONE_Q12, GpuFrameBudgetPid, GpuFrameDirective,
};
pub use histogram_n2_readback_ctrl::{
    HISTOGRAM_READBACK_SLOTS, HistogramCtrlError, HistogramN2ReadbackCtrl, HistogramSlotState,
};
pub use octahedral_sphere_packer::{
    EARTH_RADIUS_METERS, OCTAHEDRAL_WORST_CASE_ERROR_METERS, decode_oct_uv_to_unit,
    encode_lat_lon_deg_to_oct_uv, encode_unit_to_oct_uv, great_circle_error_meters,
    lat_lon_deg_to_unit_vec,
};
pub use spsc_shadow_ring::{
    SpscShadowConsumer, SpscShadowProducer,
};
pub use waitfree_triple_buffer::{
    TripleBufferAcquireResult, TripleBufferConsumer, TripleBufferError, TripleBufferProducer,
    WAITFREE_MAX_CAS_ATTEMPTS,
};

const _: () = {
    assert!(GPU_FRAME_BUDGET_US == pm_abi::GPU_FRAME_BUDGET_US);
    assert!(GPU_FRAME_BUDGET_US == 300);
    assert!(
        GPU_BUDGET_STAGE_US[0]
            + GPU_BUDGET_STAGE_US[1]
            + GPU_BUDGET_STAGE_US[2]
            + GPU_BUDGET_STAGE_US[3]
            + GPU_BUDGET_STAGE_US[4]
            + GPU_BUDGET_STAGE_US[5]
            + GPU_BUDGET_STAGE_US[6]
            == GPU_FRAME_BUDGET_US
    );
    assert!(HISTOGRAM_READBACK_SLOTS == 2);
    assert!(WAITFREE_MAX_CAS_ATTEMPTS >= 2);
};