const canonical = @import("../kem/ml_kem_768_fips203.zig");

pub const Q = canonical.Q;
pub const N = canonical.N;
pub const K = canonical.K;
pub const ZETA = canonical.ZETA;
pub const BARRETT_V = canonical.BARRETT_V;
pub const QINV = canonical.QINV;
pub const MONT2 = canonical.MONT2;
pub const F_INV_NTT = canonical.F_INV_NTT;
pub const CT_COMPRESS_MULT = canonical.CT_COMPRESS_MULT;

pub const ETA1 = canonical.ETA1;
pub const ETA2 = canonical.ETA2;
pub const DU = canonical.DU;
pub const DV = canonical.DV;

pub const EK_LEN = canonical.EK_LEN;
pub const DK_LEN = canonical.DK_LEN;
pub const CT_LEN = canonical.CT_LEN;
pub const SS_LEN = canonical.SS_LEN;
pub const SEED_LEN = canonical.SEED_LEN;
pub const EK_BYTES = canonical.EK_BYTES;
pub const DK_BYTES = canonical.DK_BYTES;
pub const CT_BYTES = canonical.CT_BYTES;
pub const SS_BYTES = canonical.SS_BYTES;

pub const MlKemError = canonical.MlKemError;
pub const KeyPair = canonical.KeyPair;
pub const EncapsResult = canonical.EncapsResult;

pub const keyGenDeterministic = canonical.keyGenDeterministic;
pub const validateEncapsulationKey = canonical.validateEncapsulationKey;
pub const encapsDeterministic = canonical.encapsDeterministic;
pub const decaps = canonical.decapsChecked;
pub const decapsChecked = canonical.decapsChecked;

pub const pm_mlkem768_keygen = canonical.pm_mlkem768_keygen;
pub const pm_mlkem768_encaps = canonical.pm_mlkem768_encaps;
pub const pm_mlkem768_decaps = canonical.pm_mlkem768_decaps;
