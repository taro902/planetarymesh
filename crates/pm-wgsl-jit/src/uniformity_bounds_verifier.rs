use crate::polyhedral_ilp_scheduler::xor_swizzle_v4;
use alloc::vec::Vec;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Uniformity {
    Uniform,
    NonUniform,
}

impl Uniformity {
    pub const fn join(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Self::Uniform, Self::Uniform) => Self::Uniform,
            _ => Self::NonUniform,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WgslStmt {
    ComputeLocal,
    WorkgroupBarrier,
    SharedAccess {
        row_bound: u32,
        col_v4_bound: u32,
        tile_m: u32,
        tile_k: u32,
        shared_capacity: u32,
    },
    If {
        cond_uniformity: Uniformity,
        then_branch: Vec<WgslStmt>,
        else_branch: Vec<WgslStmt>,
    },
    ForLoop {
        bound_uniformity: Uniformity,
        body: Vec<WgslStmt>,
    },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VerifyError {
    NonUniformBarrier,
    SharedOutOfBounds,
    InvalidTileK,
}

fn check_stmt_list(ctx: Uniformity, stmts: &[WgslStmt]) -> Result<(), VerifyError> {
    let mut stack: [(Uniformity, &[WgslStmt]); 16] = [(Uniformity::Uniform, &[]); 16];
    let mut sp: usize = 1;
    stack[0] = (ctx, stmts);
    while sp > 0 {
        sp -= 1;
        let (cur_ctx, cur_stmts) = stack[sp];
        for stmt in cur_stmts.iter() {
            match stmt {
                WgslStmt::ComputeLocal => {}
                WgslStmt::WorkgroupBarrier => {
                    if cur_ctx != Uniformity::Uniform {
                        return Err(VerifyError::NonUniformBarrier);
                    }
                }
                WgslStmt::SharedAccess {
                    row_bound,
                    col_v4_bound,
                    tile_m,
                    tile_k,
                    shared_capacity,
                } => {
                    if *tile_k != 16 && *tile_k != 32 && *tile_k != 64 {
                        return Err(VerifyError::InvalidTileK);
                    }
                    let c_row = *tile_k / 4;
                    if *row_bound > *tile_m || *col_v4_bound > c_row {
                        return Err(VerifyError::SharedOutOfBounds);
                    }
                    let max_elems = (*tile_m).saturating_mul(c_row);
                    if max_elems > *shared_capacity {
                        return Err(VerifyError::SharedOutOfBounds);
                    }
                    for r in 0..*row_bound {
                        for c in 0..*col_v4_bound {
                            let Some(swz) = xor_swizzle_v4(r, c, *tile_k) else {
                                return Err(VerifyError::SharedOutOfBounds);
                            };
                            let linear = r * c_row + swz;
                            if linear >= *shared_capacity {
                                return Err(VerifyError::SharedOutOfBounds);
                            }
                        }
                    }
                }
                WgslStmt::If {
                    cond_uniformity,
                    then_branch,
                    else_branch,
                } => {
                    let next_ctx = cur_ctx.join(*cond_uniformity);
                    if !else_branch.is_empty() && sp < 16 {
                        stack[sp] = (next_ctx, else_branch.as_slice());
                        sp += 1;
                    }
                    if !then_branch.is_empty() && sp < 16 {
                        stack[sp] = (next_ctx, then_branch.as_slice());
                        sp += 1;
                    }
                }
                WgslStmt::ForLoop {
                    bound_uniformity,
                    body,
                } => {
                    let next_ctx = cur_ctx.join(*bound_uniformity);
                    if !body.is_empty() && sp < 16 {
                        stack[sp] = (next_ctx, body.as_slice());
                        sp += 1;
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn check_stmt(ctx: Uniformity, stmt: &WgslStmt) -> Result<(), VerifyError> {
    check_stmt_list(ctx, core::slice::from_ref(stmt))
}

pub fn verify_kernel_ir(body: &[WgslStmt]) -> Result<(), VerifyError> {
    check_stmt_list(Uniformity::Uniform, body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn uniformity_verifier_rejects_nonuniform_barrier_and_oob_shared() {
        let valid_kernel = vec![WgslStmt::ForLoop {
            bound_uniformity: Uniformity::Uniform,
            body: vec![
                WgslStmt::If {
                    cond_uniformity: Uniformity::NonUniform,
                    then_branch: vec![WgslStmt::SharedAccess {
                        row_bound: 16,
                        col_v4_bound: 8,
                        tile_m: 16,
                        tile_k: 32,
                        shared_capacity: 128,
                    }],
                    else_branch: vec![WgslStmt::ComputeLocal],
                },
                WgslStmt::WorkgroupBarrier,
                WgslStmt::ComputeLocal,
                WgslStmt::WorkgroupBarrier,
            ],
        }];
        assert_eq!(verify_kernel_ir(&valid_kernel), Ok(()));

        let invalid_barrier = vec![WgslStmt::If {
            cond_uniformity: Uniformity::NonUniform,
            then_branch: vec![WgslStmt::WorkgroupBarrier],
            else_branch: vec![],
        }];
        assert_eq!(verify_kernel_ir(&invalid_barrier), Err(VerifyError::NonUniformBarrier));

        let invalid_oob = vec![WgslStmt::SharedAccess {
            row_bound: 16,
            col_v4_bound: 8,
            tile_m: 16,
            tile_k: 32,
            shared_capacity: 100,
        }];
        assert_eq!(verify_kernel_ir(&invalid_oob), Err(VerifyError::SharedOutOfBounds));
    }
}