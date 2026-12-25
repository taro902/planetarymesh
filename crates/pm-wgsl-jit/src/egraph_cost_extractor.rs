use crate::micro_ir_bytecode::{EpilogueOp, MicroIrProgram, PrecisionMode, PrologueOp, RewriteRuleId};
use alloc::vec;
use alloc::vec::Vec;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HardwareProfileCost {
    pub shared_mem_bytes: u32,
    pub subgroup_size: u32,
    pub max_regs_no_spill: u32,
    pub is_tbdr: bool,
    pub global_mem_cost_per_pass: u32,
    pub alu_cost_rns4: u32,
    pub alu_cost_rns8: u32,
}

impl HardwareProfileCost {
    pub const fn mobile_tbdr_16k() -> Self {
        Self {
            shared_mem_bytes: 16_384,
            subgroup_size: 8,
            max_regs_no_spill: 32,
            is_tbdr: true,
            global_mem_cost_per_pass: 180,
            alu_cost_rns4: 24,
            alu_cost_rns8: 56,
        }
    }

    pub const fn desktop_imr_32k(subgroup_size: u32) -> Self {
        Self {
            shared_mem_bytes: 32_768,
            subgroup_size,
            max_regs_no_spill: 64,
            is_tbdr: false,
            global_mem_cost_per_pass: 90,
            alu_cost_rns4: 16,
            alu_cost_rns8: 36,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ENodeOp {
    LoadA,
    LoadB,
    DeQuantInt4(usize),
    RnsLift(usize, PrecisionMode),
    MatMul(usize, usize, PrecisionMode),
    BiasAdd(usize),
    SiluQ824(usize),
    GeluQ824(usize),
    ReQuantInt8(usize),
    FusedKernel {
        precision: PrecisionMode,
        prologue: PrologueOp,
        has_bias: bool,
        has_silu: bool,
        has_gelu: bool,
        has_requant: bool,
    },
}

#[derive(Clone, Debug)]
pub struct EClass {
    pub parent: usize,
    pub nodes: Vec<ENodeOp>,
}

#[derive(Clone, Debug)]
pub struct BoundedEGraph {
    pub classes: Vec<EClass>,
    pub applied_rules: Vec<RewriteRuleId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RewriteCertificate {
    pub rules: Vec<RewriteRuleId>,
    pub initial_cost: u32,
    pub extracted_cost: u32,
    pub verified: bool,
}

impl BoundedEGraph {
    pub fn new() -> Self {
        Self {
            classes: Vec::new(),
            applied_rules: Vec::new(),
        }
    }

    pub fn add_node(&mut self, node: ENodeOp) -> usize {
        for (idx, cls) in self.classes.iter().enumerate() {
            if cls.parent == idx {
                for &existing in cls.nodes.iter() {
                    if existing == node {
                        return idx;
                    }
                }
            }
        }
        let id = self.classes.len();
        self.classes.push(EClass {
            parent: id,
            nodes: vec![node],
        });
        id
    }

    pub fn find(&self, mut id: usize) -> usize {
        while id < self.classes.len() && self.classes[id].parent != id {
            id = self.classes[id].parent;
        }
        id
    }

    pub fn union(&mut self, a: usize, b: usize, rule: RewriteRuleId) -> usize {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra >= self.classes.len() || rb >= self.classes.len() {
            return ra;
        }
        if ra == rb {
            return ra;
        }
        let (keep, drop_id) = if ra < rb { (ra, rb) } else { (rb, ra) };
        let moved = self.classes[drop_id].nodes.clone();
        for node in moved {
            if !self.classes[keep].nodes.contains(&node) {
                self.classes[keep].nodes.push(node);
            }
        }
        self.classes[drop_id].parent = keep;
        self.applied_rules.push(rule);
        keep
    }

    pub fn node_cost(&self, node: ENodeOp, hw: &HardwareProfileCost) -> u32 {
        let gm = hw.global_mem_cost_per_pass;
        let gm2 = gm.saturating_mul(2);
        match node {
            ENodeOp::LoadA | ENodeOp::LoadB => gm,
            ENodeOp::DeQuantInt4(_) => gm.saturating_add(12),
            ENodeOp::RnsLift(_, PrecisionMode::Rns4Vec4) => gm.saturating_add(8),
            ENodeOp::RnsLift(_, _) => gm.saturating_add(16),
            ENodeOp::MatMul(_, _, PrecisionMode::Rns4Vec4) => gm2.saturating_add(hw.alu_cost_rns4),
            ENodeOp::MatMul(_, _, _) => gm2.saturating_add(hw.alu_cost_rns8),
            ENodeOp::BiasAdd(_) => gm.saturating_add(6),
            ENodeOp::SiluQ824(_) => gm.saturating_add(18),
            ENodeOp::GeluQ824(_) => gm.saturating_add(22),
            ENodeOp::ReQuantInt8(_) => gm.saturating_add(10),
            ENodeOp::FusedKernel {
                precision,
                prologue,
                has_bias,
                has_silu,
                has_gelu,
                has_requant,
            } => {
                let mut c = gm2.saturating_add(match precision {
                    PrecisionMode::Rns4Vec4 => hw.alu_cost_rns4,
                    PrecisionMode::Ozaki4Int8 | PrecisionMode::Q824Fixed => hw.alu_cost_rns4.saturating_add(4),
                    PrecisionMode::Rns5Fast => hw.alu_cost_rns4.saturating_add(10),
                    PrecisionMode::Rns8Full => hw.alu_cost_rns8,
                });
                if prologue != PrologueOp::None {
                    c = c.saturating_add(8);
                }
                if has_bias {
                    c = c.saturating_add(3);
                }
                if has_silu {
                    c = c.saturating_add(10);
                }
                if has_gelu {
                    c = c.saturating_add(12);
                }
                if has_requant {
                    c = c.saturating_add(5);
                }
                c
            }
        }
    }

    pub fn extract_best(&self, root: usize, hw: &HardwareProfileCost) -> Option<(ENodeOp, u32)> {
        let r = self.find(root);
        let cls = self.classes.get(r)?;
        let mut best_node: Option<ENodeOp> = None;
        let mut best_cost = u32::MAX;
        for &node in cls.nodes.iter() {
            let c = self.node_cost(node, hw);
            if best_node.is_none() || c < best_cost {
                best_cost = c;
                best_node = Some(node);
            }
        }
        best_node.map(|n| (n, best_cost))
    }
}

impl Default for BoundedEGraph {
    fn default() -> Self {
        Self::new()
    }
}

pub fn saturate_and_extract_program(
    prog: &MicroIrProgram,
    hw: &HardwareProfileCost,
    int8_domain_proven: bool,
) -> Option<(MicroIrProgram, RewriteCertificate)> {
    if !prog.validate() {
        return None;
    }
    let mut eg = BoundedEGraph::new();
    let a = eg.add_node(ENodeOp::LoadA);
    let b = eg.add_node(ENodeOp::LoadB);
    let a_in = if prog.prologue == PrologueOp::DeQuantInt4 {
        eg.add_node(ENodeOp::DeQuantInt4(a))
    } else {
        a
    };
    let a_lifted = eg.add_node(ENodeOp::RnsLift(a_in, prog.precision));
    let mut cur = eg.add_node(ENodeOp::MatMul(a_lifted, b, prog.precision));
    let mut initial_cost = eg
        .node_cost(ENodeOp::LoadA, hw)
        .saturating_add(eg.node_cost(ENodeOp::LoadB, hw))
        .saturating_add(eg.node_cost(ENodeOp::RnsLift(a_in, prog.precision), hw))
        .saturating_add(eg.node_cost(ENodeOp::MatMul(a_lifted, b, prog.precision), hw));

    let mut has_bias = false;
    let mut has_silu = false;
    let mut has_gelu = false;
    let mut has_requant = false;
    for &op in prog.epilogue.iter() {
        match op {
            EpilogueOp::BiasAdd => {
                cur = eg.add_node(ENodeOp::BiasAdd(cur));
                initial_cost = initial_cost.saturating_add(eg.node_cost(ENodeOp::BiasAdd(cur), hw));
                has_bias = true;
            }
            EpilogueOp::SiluQ824 => {
                cur = eg.add_node(ENodeOp::SiluQ824(cur));
                initial_cost = initial_cost.saturating_add(eg.node_cost(ENodeOp::SiluQ824(cur), hw));
                has_silu = true;
            }
            EpilogueOp::GeluQ824 => {
                cur = eg.add_node(ENodeOp::GeluQ824(cur));
                initial_cost = initial_cost.saturating_add(eg.node_cost(ENodeOp::GeluQ824(cur), hw));
                has_gelu = true;
            }
            EpilogueOp::ReQuantInt8 => {
                cur = eg.add_node(ENodeOp::ReQuantInt8(cur));
                initial_cost = initial_cost.saturating_add(eg.node_cost(ENodeOp::ReQuantInt8(cur), hw));
                has_requant = true;
            }
            EpilogueOp::ClampSubnormalFtz => {}
        }
    }

    let mut chosen_precision = prog.precision;
    let mut rules = Vec::new();
    if int8_domain_proven
        && matches!(prog.precision, PrecisionMode::Rns8Full | PrecisionMode::Rns5Fast)
        && prog.k <= 102_800
    {
        chosen_precision = PrecisionMode::Rns4Vec4;
        rules.push(RewriteRuleId::PromoteRns4FastPath);
    }
    if prog.prologue != PrologueOp::None {
        rules.push(RewriteRuleId::FuseDeQuantRns);
    }
    if has_bias {
        rules.push(RewriteRuleId::FuseMatMulBias);
    }
    if has_silu {
        rules.push(RewriteRuleId::FuseEpilogueSilu);
    }
    if has_gelu {
        rules.push(RewriteRuleId::FuseEpilogueGelu);
    }
    if has_requant {
        rules.push(RewriteRuleId::FuseEpilogueReQuant);
    }

    let fused_node = ENodeOp::FusedKernel {
        precision: chosen_precision,
        prologue: prog.prologue,
        has_bias,
        has_silu,
        has_gelu,
        has_requant,
    };
    let fused_id = eg.add_node(fused_node);
    let primary_rule = rules
        .first()
        .copied()
        .unwrap_or(RewriteRuleId::ElideIdentityRoundtrip);
    let root = eg.union(cur, fused_id, primary_rule);
    let (_best_node, extracted_cost) = eg.extract_best(root, hw)?;

    let mut optimized = prog.clone();
    optimized.precision = chosen_precision;
    optimized.cert_rules = rules.clone();
    let verified = verify_rewrite_certificate(prog, &optimized, &rules, int8_domain_proven);
    Some((
        optimized,
        RewriteCertificate {
            rules,
            initial_cost,
            extracted_cost,
            verified,
        },
    ))
}

pub fn verify_rewrite_certificate(
    before: &MicroIrProgram,
    after: &MicroIrProgram,
    rules: &[RewriteRuleId],
    int8_domain_proven: bool,
) -> bool {
    if !before.validate() || !after.validate() {
        return false;
    }
    if before.m != after.m
        || before.n != after.n
        || before.k != after.k
        || before.k_split != after.k_split
        || before.flags != after.flags
    {
        return false;
    }
    if before.precision != after.precision {
        let promoted = rules.contains(&RewriteRuleId::PromoteRns4FastPath)
            && int8_domain_proven
            && matches!(before.precision, PrecisionMode::Rns8Full | PrecisionMode::Rns5Fast)
            && after.precision == PrecisionMode::Rns4Vec4
            && before.k <= 102_800;
        if !promoted {
            return false;
        }
    }
    before.epilogue == after.epilogue && before.prologue == after.prologue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn egraph_fusion_reduces_cost_and_emits_verified_certificate() {
        let prog = MicroIrProgram {
            flags: 0,
            precision: PrecisionMode::Rns8Full,
            prologue: PrologueOp::DeQuantInt4,
            m: 512,
            n: 512,
            k: 4096,
            k_split: 4096,
            graph_fingerprint: 99,
            epilogue: vec![EpilogueOp::BiasAdd, EpilogueOp::SiluQ824, EpilogueOp::ReQuantInt8],
            cert_rules: Vec::new(),
        };
        let hw = HardwareProfileCost::mobile_tbdr_16k();
        let Some((opt, cert)) = saturate_and_extract_program(&prog, &hw, true) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert!(cert.verified);
        assert!(cert.extracted_cost < cert.initial_cost);
        assert_eq!(opt.precision, PrecisionMode::Rns4Vec4);
        assert!(cert.rules.contains(&RewriteRuleId::PromoteRns4FastPath));
        let mut bad_after = opt;
        bad_after.k_split = 64;
        assert!(!verify_rewrite_certificate(&prog, &bad_after, &cert.rules, true));
        let max_hw = HardwareProfileCost {
            global_mem_cost_per_pass: u32::MAX,
            ..hw
        };
        let mut eg = BoundedEGraph::new();
        let n0 = eg.add_node(ENodeOp::LoadA);
        assert_eq!(eg.union(0, 99, RewriteRuleId::ElideIdentityRoundtrip), 0);
        assert!(eg.extract_best(n0, &max_hw).is_some());
    }
}