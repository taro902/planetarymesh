use alloc::vec::Vec;

use crate::correlated_prg::{PairwiseZeroPrg, DOMAIN_ZERO_EXT2};
use crate::field_fp61_ext2::{Fp61, Fp61Ext2};
use crate::rss_shares::{
    AuthRssExt2, AuthRssMatrix, AuthRssScalar, RssGlobalKeyShare, RssShareExt2, RssShareFp61,
};
use crate::{MpcRssError, PartyId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatrixReshareMsg {
    pub session_id: u64,
    pub round_nonce: u64,
    pub sender: PartyId,
    pub receiver: PartyId,
    pub rows: usize,
    pub cols: usize,
    pub z_shares: Vec<Fp61>,
    pub mac_shares: Vec<Fp61Ext2>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ScalarReshareMsg {
    pub session_id: u64,
    pub round_nonce: u64,
    pub sender: PartyId,
    pub receiver: PartyId,
    pub z_share: Fp61,
    pub mac_share: Fp61Ext2,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MaskMacReshareMsg {
    pub session_id: u64,
    pub round_nonce: u64,
    pub sender: PartyId,
    pub receiver: PartyId,
    pub r_rss: RssShareExt2,
    pub mac_r_share: Fp61Ext2,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CommSavingsReport {
    pub matrix_reshare_elements_per_party: u64,
    pub scalar_beaver_elements_per_party: u64,
    pub bandwidth_savings_factor: u64,
    pub rounds_matrix_reshare: u32,
}

pub fn communication_savings_report(
    m: usize,
    k: usize,
    n: usize,
) -> Result<CommSavingsReport, MpcRssError> {
    let mn = (m as u64)
        .checked_mul(n as u64)
        .ok_or(MpcRssError::OverflowDimension)?;
    let two_k = (k as u64)
        .checked_mul(2)
        .ok_or(MpcRssError::OverflowDimension)?;
    let beaver = mn
        .checked_mul(two_k)
        .ok_or(MpcRssError::OverflowDimension)?;
    Ok(CommSavingsReport {
        matrix_reshare_elements_per_party: mn,
        scalar_beaver_elements_per_party: beaver,
        bandwidth_savings_factor: two_k,
        rounds_matrix_reshare: 1,
    })
}

pub fn compute_matrix_reshare_outbound(
    x: &AuthRssMatrix,
    y: &AuthRssMatrix,
    zero_prg: &PairwiseZeroPrg,
    round_nonce: u64,
) -> Result<MatrixReshareMsg, MpcRssError> {
    if x.cols != y.rows {
        return Err(MpcRssError::DimensionMismatch);
    }
    let m = x.rows;
    let k = x.cols;
    let n = y.cols;
    let total = m.checked_mul(n).ok_or(MpcRssError::OverflowDimension)?;
    let mut z_shares = Vec::with_capacity(total);
    let mut mac_shares = Vec::with_capacity(total);
    let mut item_idx = 0u64;

    for r in 0..m {
        let x_row_base = r * k;
        for c in 0..n {
            let mut u = Fp61::ZERO;
            let mut v = Fp61Ext2::ZERO;
            for t in 0..k {
                let x_idx = x_row_base + t;
                let y_idx = t * n + c;
                let xv = x.values[x_idx];
                let xm = x.macs[x_idx];
                let yv = y.values[y_idx];

                let local_z = xv
                    .share_a
                    .mul(yv.share_a)
                    .add(xv.share_a.mul(yv.share_b))
                    .add(xv.share_b.mul(yv.share_a));
                u = u.add(local_z);

                let local_m = xm
                    .share_a
                    .mul_base(yv.share_a)
                    .add(xm.share_a.mul_base(yv.share_b))
                    .add(xm.share_b.mul_base(yv.share_a));
                v = v.add(local_m);
            }
            let alpha = zero_prg.zero_share_fp61(round_nonce, item_idx);
            let beta = zero_prg.zero_share_ext2(DOMAIN_ZERO_EXT2, round_nonce, item_idx);
            z_shares.push(u.add(alpha));
            mac_shares.push(v.add(beta));
            item_idx += 1;
        }
    }

    let sender = zero_prg.party();
    Ok(MatrixReshareMsg {
        session_id: zero_prg.session_id(),
        round_nonce,
        sender,
        receiver: sender.prev(),
        rows: m,
        cols: n,
        z_shares,
        mac_shares,
    })
}

pub fn complete_matrix_reshare(
    party: PartyId,
    outbound: &MatrixReshareMsg,
    inbound_from_next: &MatrixReshareMsg,
) -> Result<AuthRssMatrix, MpcRssError> {
    if outbound.sender != party || outbound.receiver != party.prev() {
        return Err(MpcRssError::InvalidPartyId);
    }
    if inbound_from_next.sender != party.next() || inbound_from_next.receiver != party {
        return Err(MpcRssError::InvalidPartyId);
    }
    if outbound.session_id != inbound_from_next.session_id {
        return Err(MpcRssError::SessionMismatch);
    }
    if outbound.round_nonce != inbound_from_next.round_nonce {
        return Err(MpcRssError::RoundNonceMismatch);
    }
    if outbound.rows != inbound_from_next.rows
        || outbound.cols != inbound_from_next.cols
        || outbound.z_shares.len() != inbound_from_next.z_shares.len()
        || outbound.mac_shares.len() != inbound_from_next.mac_shares.len()
        || outbound.z_shares.len() != outbound.mac_shares.len()
    {
        return Err(MpcRssError::DimensionMismatch);
    }
    let total = outbound
        .rows
        .checked_mul(outbound.cols)
        .ok_or(MpcRssError::OverflowDimension)?;
    if outbound.z_shares.len() != total {
        return Err(MpcRssError::DimensionMismatch);
    }
    let mut values = Vec::with_capacity(total);
    let mut macs = Vec::with_capacity(total);
    for i in 0..total {
        values.push(RssShareFp61 {
            share_a: outbound.z_shares[i],
            share_b: inbound_from_next.z_shares[i],
        });
        macs.push(RssShareExt2 {
            share_a: outbound.mac_shares[i],
            share_b: inbound_from_next.mac_shares[i],
        });
    }
    Ok(AuthRssMatrix {
        rows: outbound.rows,
        cols: outbound.cols,
        values,
        macs,
    })
}

pub fn compute_scalar_reshare_outbound(
    x: AuthRssScalar,
    y: AuthRssScalar,
    zero_prg: &PairwiseZeroPrg,
    round_nonce: u64,
) -> ScalarReshareMsg {
    let u = x
        .value
        .share_a
        .mul(y.value.share_a)
        .add(x.value.share_a.mul(y.value.share_b))
        .add(x.value.share_b.mul(y.value.share_a));
    let v = x
        .mac
        .share_a
        .mul_base(y.value.share_a)
        .add(x.mac.share_a.mul_base(y.value.share_b))
        .add(x.mac.share_b.mul_base(y.value.share_a));
    let alpha = zero_prg.zero_share_fp61(round_nonce, 0);
    let beta = zero_prg.zero_share_ext2(DOMAIN_ZERO_EXT2, round_nonce, 0);
    let sender = zero_prg.party();
    ScalarReshareMsg {
        session_id: zero_prg.session_id(),
        round_nonce,
        sender,
        receiver: sender.prev(),
        z_share: u.add(alpha),
        mac_share: v.add(beta),
    }
}

pub fn complete_scalar_reshare(
    party: PartyId,
    outbound: ScalarReshareMsg,
    inbound_from_next: ScalarReshareMsg,
) -> Result<AuthRssScalar, MpcRssError> {
    if outbound.sender != party
        || outbound.receiver != party.prev()
        || inbound_from_next.sender != party.next()
        || inbound_from_next.receiver != party
    {
        return Err(MpcRssError::InvalidPartyId);
    }
    if outbound.session_id != inbound_from_next.session_id {
        return Err(MpcRssError::SessionMismatch);
    }
    if outbound.round_nonce != inbound_from_next.round_nonce {
        return Err(MpcRssError::RoundNonceMismatch);
    }
    Ok(AuthRssScalar {
        value: RssShareFp61 {
            share_a: outbound.z_share,
            share_b: inbound_from_next.z_share,
        },
        mac: RssShareExt2 {
            share_a: outbound.mac_share,
            share_b: inbound_from_next.mac_share,
        },
    })
}

pub fn compute_random_auth_mask_outbound(
    key: &RssGlobalKeyShare,
    zero_prg: &PairwiseZeroPrg,
    round_nonce: u64,
) -> Result<MaskMacReshareMsg, MpcRssError> {
    if key.party != zero_prg.party() {
        return Err(MpcRssError::InvalidPartyId);
    }
    let r_rss = zero_prg.sample_random_rss_ext2(round_nonce, 0);
    let v = key
        .delta
        .share_a
        .mul(r_rss.share_a)
        .add(key.delta.share_a.mul(r_rss.share_b))
        .add(key.delta.share_b.mul(r_rss.share_a));
    let beta = zero_prg.zero_share_ext2(DOMAIN_ZERO_EXT2, round_nonce, 1);
    let sender = zero_prg.party();
    Ok(MaskMacReshareMsg {
        session_id: zero_prg.session_id(),
        round_nonce,
        sender,
        receiver: sender.prev(),
        r_rss,
        mac_r_share: v.add(beta),
    })
}

pub fn complete_random_auth_mask(
    party: PartyId,
    outbound: MaskMacReshareMsg,
    inbound_from_next: MaskMacReshareMsg,
) -> Result<AuthRssExt2, MpcRssError> {
    if outbound.sender != party
        || outbound.receiver != party.prev()
        || inbound_from_next.sender != party.next()
        || inbound_from_next.receiver != party
    {
        return Err(MpcRssError::InvalidPartyId);
    }
    if outbound.session_id != inbound_from_next.session_id {
        return Err(MpcRssError::SessionMismatch);
    }
    if outbound.round_nonce != inbound_from_next.round_nonce {
        return Err(MpcRssError::RoundNonceMismatch);
    }
    Ok(AuthRssExt2 {
        value: outbound.r_rss,
        mac: RssShareExt2 {
            share_a: outbound.mac_r_share,
            share_b: inbound_from_next.mac_r_share,
        },
    })
}
