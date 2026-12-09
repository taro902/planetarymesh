#![no_std]

extern crate alloc;

pub mod bullshark_mysticeti_orderer;
pub mod dag_vertex_store;
pub mod vrf_committee_epoch;

pub const WIRE_KIND_DAG_BFT_VERTEX: u8 = 11;
pub const WIRE_KIND_FROST_SIGN_ROUND: u8 = 12;
pub const MAX_WIRE_PAYLOAD_BYTES: usize = 1120;