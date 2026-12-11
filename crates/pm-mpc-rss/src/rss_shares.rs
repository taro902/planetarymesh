use alloc::vec;
use alloc::vec::Vec;

use crate::correlated_prg::Blake3Prg;
use crate::field_fp61_ext2::{Fp61, Fp61Ext2};
use crate::{MpcRssError, PartyId};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct RssShareFp61 {
    pub share_a: Fp61,
    pub share_b: Fp61,
}

impl RssShareFp61 {
    pub const ZERO: Self = Self {
        share_a: Fp61::ZERO,
        share_b: Fp61::ZERO,
    };

    pub const fn add(self, rhs: Self) -> Self {
        Self {
            share_a: self.share_a.add(rhs.share_a),
            share_b: self.share_b.add(rhs.share_b),
        }
    }

    pub const fn sub(self, rhs: Self) -> Self {
        Self {
            share_a: self.share_a.sub(rhs.share_a),
            share_b: self.share_b.sub(rhs.share_b),
        }
    }

    pub const fn scale_public(self, c: Fp61) -> Self {
        Self {
            share_a: self.share_a.mul(c),
            share_b: self.share_b.mul(c),
        }
    }

    pub const fn add_public(self, party: PartyId, c: Fp61) -> Self {
        match party {
            PartyId::P0 => Self {
                share_a: self.share_a.add(c),
                share_b: self.share_b,
            },
            PartyId::P1 => self,
            PartyId::P2 => Self {
                share_a: self.share_a,
                share_b: self.share_b.add(c),
            },
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct RssShareExt2 {
    pub share_a: Fp61Ext2,
    pub share_b: Fp61Ext2,
}

impl RssShareExt2 {
    pub const ZERO: Self = Self {
        share_a: Fp61Ext2::ZERO,
        share_b: Fp61Ext2::ZERO,
    };

    pub const fn add(self, rhs: Self) -> Self {
        Self {
            share_a: self.share_a.add(rhs.share_a),
            share_b: self.share_b.add(rhs.share_b),
        }
    }

    pub const fn sub(self, rhs: Self) -> Self {
        Self {
            share_a: self.share_a.sub(rhs.share_a),
            share_b: self.share_b.sub(rhs.share_b),
        }
    }

    pub const fn scale_base(self, c: Fp61) -> Self {
        Self {
            share_a: self.share_a.mul_base(c),
            share_b: self.share_b.mul_base(c),
        }
    }

    pub const fn scale_ext2(self, c: Fp61Ext2) -> Self {
        Self {
            share_a: self.share_a.mul(c),
            share_b: self.share_b.mul(c),
        }
    }

    pub const fn from_fp61_scaled(v: RssShareFp61, chi: Fp61Ext2) -> Self {
        Self {
            share_a: chi.mul_base(v.share_a),
            share_b: chi.mul_base(v.share_b),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RssGlobalKeyShare {
    pub party: PartyId,
    pub delta: RssShareExt2,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthRssScalar {
    pub value: RssShareFp61,
    pub mac: RssShareExt2,
}

impl AuthRssScalar {
    pub const ZERO: Self = Self {
        value: RssShareFp61::ZERO,
        mac: RssShareExt2::ZERO,
    };

    pub const fn add(self, rhs: Self) -> Self {
        Self {
            value: self.value.add(rhs.value),
            mac: self.mac.add(rhs.mac),
        }
    }

    pub const fn sub(self, rhs: Self) -> Self {
        Self {
            value: self.value.sub(rhs.value),
            mac: self.mac.sub(rhs.mac),
        }
    }

    pub const fn scale_public(self, c: Fp61) -> Self {
        Self {
            value: self.value.scale_public(c),
            mac: self.mac.scale_base(c),
        }
    }

    pub const fn add_public_constant(self, c: Fp61, key: &RssGlobalKeyShare) -> Self {
        Self {
            value: self.value.add_public(key.party, c),
            mac: self.mac.add(key.delta.scale_base(c)),
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthRssExt2 {
    pub value: RssShareExt2,
    pub mac: RssShareExt2,
}

impl AuthRssExt2 {
    pub const ZERO: Self = Self {
        value: RssShareExt2::ZERO,
        mac: RssShareExt2::ZERO,
    };

    pub const fn add(self, rhs: Self) -> Self {
        Self {
            value: self.value.add(rhs.value),
            mac: self.mac.add(rhs.mac),
        }
    }

    pub const fn add_scaled_scalar(self, s: AuthRssScalar, chi: Fp61Ext2) -> Self {
        Self {
            value: self.value.add(RssShareExt2::from_fp61_scaled(s.value, chi)),
            mac: self.mac.add(s.mac.scale_ext2(chi)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthRssMatrix {
    pub rows: usize,
    pub cols: usize,
    pub values: Vec<RssShareFp61>,
    pub macs: Vec<RssShareExt2>,
}

impl AuthRssMatrix {
    pub fn from_parts(
        rows: usize,
        cols: usize,
        values: Vec<RssShareFp61>,
        macs: Vec<RssShareExt2>,
    ) -> Result<Self, MpcRssError> {
        let total = rows.checked_mul(cols).ok_or(MpcRssError::OverflowDimension)?;
        if values.len() != total || macs.len() != total {
            return Err(MpcRssError::DimensionMismatch);
        }
        Ok(Self {
            rows,
            cols,
            values,
            macs,
        })
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn get_scalar(&self, row: usize, col: usize) -> Option<AuthRssScalar> {
        if row >= self.rows || col >= self.cols {
            return None;
        }
        let idx = row.checked_mul(self.cols)?.checked_add(col)?;
        let value = *self.values.get(idx)?;
        let mac = *self.macs.get(idx)?;
        Some(AuthRssScalar { value, mac })
    }

    pub fn add(&self, rhs: &Self) -> Result<Self, MpcRssError> {
        if self.rows != rhs.rows || self.cols != rhs.cols {
            return Err(MpcRssError::DimensionMismatch);
        }
        let mut values = Vec::with_capacity(self.values.len());
        let mut macs = Vec::with_capacity(self.macs.len());
        for i in 0..self.values.len() {
            values.push(self.values[i].add(rhs.values[i]));
            macs.push(self.macs[i].add(rhs.macs[i]));
        }
        Ok(Self {
            rows: self.rows,
            cols: self.cols,
            values,
            macs,
        })
    }

    pub fn sub(&self, rhs: &Self) -> Result<Self, MpcRssError> {
        if self.rows != rhs.rows || self.cols != rhs.cols {
            return Err(MpcRssError::DimensionMismatch);
        }
        let mut values = Vec::with_capacity(self.values.len());
        let mut macs = Vec::with_capacity(self.macs.len());
        for i in 0..self.values.len() {
            values.push(self.values[i].sub(rhs.values[i]));
            macs.push(self.macs[i].sub(rhs.macs[i]));
        }
        Ok(Self {
            rows: self.rows,
            cols: self.cols,
            values,
            macs,
        })
    }

    pub fn scale_public(&self, c: Fp61) -> Self {
        let mut values = Vec::with_capacity(self.values.len());
        let mut macs = Vec::with_capacity(self.macs.len());
        for i in 0..self.values.len() {
            values.push(self.values[i].scale_public(c));
            macs.push(self.macs[i].scale_base(c));
        }
        Self {
            rows: self.rows,
            cols: self.cols,
            values,
            macs,
        }
    }

    pub fn transpose(&self) -> Self {
        let total = self.values.len();
        let mut values = vec![RssShareFp61::ZERO; total];
        let mut macs = vec![RssShareExt2::ZERO; total];
        for r in 0..self.rows {
            for c in 0..self.cols {
                let src = r * self.cols + c;
                let dst = c * self.rows + r;
                values[dst] = self.values[src];
                macs[dst] = self.macs[src];
            }
        }
        Self {
            rows: self.cols,
            cols: self.rows,
            values,
            macs,
        }
    }
}

pub fn deal_global_key(delta: Fp61Ext2, prg: &mut Blake3Prg) -> [RssGlobalKeyShare; 3] {
    let d0 = prg.next_ext2();
    let d1 = prg.next_ext2();
    let d2 = delta.sub(d0).sub(d1);
    [
        RssGlobalKeyShare {
            party: PartyId::P0,
            delta: RssShareExt2 {
                share_a: d0,
                share_b: d1,
            },
        },
        RssGlobalKeyShare {
            party: PartyId::P1,
            delta: RssShareExt2 {
                share_a: d1,
                share_b: d2,
            },
        },
        RssGlobalKeyShare {
            party: PartyId::P2,
            delta: RssShareExt2 {
                share_a: d2,
                share_b: d0,
            },
        },
    ]
}

pub fn deal_scalar(secret: Fp61, delta: Fp61Ext2, prg: &mut Blake3Prg) -> [AuthRssScalar; 3] {
    let x0 = prg.next_fp61();
    let x1 = prg.next_fp61();
    let x2 = secret.sub(x0).sub(x1);
    let mac_val = delta.mul_base(secret);
    let m0 = prg.next_ext2();
    let m1 = prg.next_ext2();
    let m2 = mac_val.sub(m0).sub(m1);
    [
        AuthRssScalar {
            value: RssShareFp61 {
                share_a: x0,
                share_b: x1,
            },
            mac: RssShareExt2 {
                share_a: m0,
                share_b: m1,
            },
        },
        AuthRssScalar {
            value: RssShareFp61 {
                share_a: x1,
                share_b: x2,
            },
            mac: RssShareExt2 {
                share_a: m1,
                share_b: m2,
            },
        },
        AuthRssScalar {
            value: RssShareFp61 {
                share_a: x2,
                share_b: x0,
            },
            mac: RssShareExt2 {
                share_a: m2,
                share_b: m0,
            },
        },
    ]
}

pub fn deal_matrix(
    rows: usize,
    cols: usize,
    data: &[Fp61],
    delta: Fp61Ext2,
    prg: &mut Blake3Prg,
) -> Result<[AuthRssMatrix; 3], MpcRssError> {
    let total = rows.checked_mul(cols).ok_or(MpcRssError::OverflowDimension)?;
    if data.len() != total {
        return Err(MpcRssError::DimensionMismatch);
    }
    let mut v0 = Vec::with_capacity(total);
    let mut v1 = Vec::with_capacity(total);
    let mut v2 = Vec::with_capacity(total);
    let mut m0 = Vec::with_capacity(total);
    let mut m1 = Vec::with_capacity(total);
    let mut m2 = Vec::with_capacity(total);
    for &item in data {
        let shares = deal_scalar(item, delta, prg);
        v0.push(shares[0].value);
        v1.push(shares[1].value);
        v2.push(shares[2].value);
        m0.push(shares[0].mac);
        m1.push(shares[1].mac);
        m2.push(shares[2].mac);
    }
    Ok([
        AuthRssMatrix {
            rows,
            cols,
            values: v0,
            macs: m0,
        },
        AuthRssMatrix {
            rows,
            cols,
            values: v1,
            macs: m1,
        },
        AuthRssMatrix {
            rows,
            cols,
            values: v2,
            macs: m2,
        },
    ])
}

pub fn reconstruct_verified_fp61(shares: &[RssShareFp61; 3]) -> Result<Fp61, MpcRssError> {
    if shares[0].share_b != shares[1].share_a {
        return Err(MpcRssError::ReplicationMismatch {
            conflicting_pair: (PartyId::P0, PartyId::P1),
        });
    }
    if shares[1].share_b != shares[2].share_a {
        return Err(MpcRssError::ReplicationMismatch {
            conflicting_pair: (PartyId::P1, PartyId::P2),
        });
    }
    if shares[2].share_b != shares[0].share_a {
        return Err(MpcRssError::ReplicationMismatch {
            conflicting_pair: (PartyId::P2, PartyId::P0),
        });
    }
    Ok(shares[0]
        .share_a
        .add(shares[1].share_a)
        .add(shares[2].share_a))
}

pub fn reconstruct_verified_ext2(shares: &[RssShareExt2; 3]) -> Result<Fp61Ext2, MpcRssError> {
    if shares[0].share_b != shares[1].share_a {
        return Err(MpcRssError::ReplicationMismatch {
            conflicting_pair: (PartyId::P0, PartyId::P1),
        });
    }
    if shares[1].share_b != shares[2].share_a {
        return Err(MpcRssError::ReplicationMismatch {
            conflicting_pair: (PartyId::P1, PartyId::P2),
        });
    }
    if shares[2].share_b != shares[0].share_a {
        return Err(MpcRssError::ReplicationMismatch {
            conflicting_pair: (PartyId::P2, PartyId::P0),
        });
    }
    Ok(shares[0]
        .share_a
        .add(shares[1].share_a)
        .add(shares[2].share_a))
}
