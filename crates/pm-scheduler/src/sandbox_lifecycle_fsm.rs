use pm_tlsf_vram::WatermarkTier;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SandboxState {
    BootProfiling = 0,
    WarmupEligible = 1,
    ActiveCompute = 2,
    DrainingForCheckpoint = 3,
    ThrottledDegraded = 4,
    SuspendedHidden = 5,
    Quarantined = 6,
    Terminated = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxEvent {
    ProfilingCompleted { bit_exact_verified: bool },
    PrimaryLeaseAcquired,
    PrimaryLeaseLost,
    ThermalThrottleEntered,
    ThermalThrottleCleared,
    VramWatermarkChanged(WatermarkTier),
    VisibilityHidden,
    VisibilityVisible,
    CheckpointDrainRequested,
    CheckpointDrainFinished,
    AuditSlashDetected,
    ShutdownRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxTransitionOutcome {
    pub state: SandboxState,
    pub allow_gpu_compute: bool,
    pub allow_gpu_viz_300us: bool,
    pub requires_vram_reclaim: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxLifecycleFsm {
    state: SandboxState,
    holds_primary_lease: bool,
    bit_exact_verified: bool,
    is_hidden: bool,
    vram_tier: WatermarkTier,
}

impl SandboxLifecycleFsm {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: SandboxState::BootProfiling,
            holds_primary_lease: false,
            bit_exact_verified: false,
            is_hidden: false,
            vram_tier: WatermarkTier::Nominal,
        }
    }

    #[must_use]
    pub const fn state(&self) -> SandboxState {
        self.state
    }

    #[must_use]
    pub fn handle_event(&mut self, event: SandboxEvent) -> SandboxTransitionOutcome {
        if self.state == SandboxState::Terminated {
            return self.outcome();
        }

        match event {
            SandboxEvent::ShutdownRequested => {
                self.state = SandboxState::Terminated;
            }
            SandboxEvent::AuditSlashDetected => {
                self.state = SandboxState::Quarantined;
            }
            SandboxEvent::ProfilingCompleted { bit_exact_verified } => {
                self.bit_exact_verified = bit_exact_verified;
                if self.state == SandboxState::BootProfiling {
                    self.state = if self.holds_primary_lease {
                        SandboxState::ActiveCompute
                    } else {
                        SandboxState::WarmupEligible
                    };
                }
            }
            SandboxEvent::PrimaryLeaseAcquired => {
                self.holds_primary_lease = true;
                if self.state == SandboxState::WarmupEligible && !self.is_hidden {
                    self.state = SandboxState::ActiveCompute;
                }
            }
            SandboxEvent::PrimaryLeaseLost => {
                self.holds_primary_lease = false;
                if self.state == SandboxState::ActiveCompute {
                    self.state = SandboxState::WarmupEligible;
                }
            }
            SandboxEvent::VisibilityHidden => {
                self.is_hidden = true;
                if self.state != SandboxState::Quarantined {
                    self.state = SandboxState::SuspendedHidden;
                }
            }
            SandboxEvent::VisibilityVisible => {
                self.is_hidden = false;
                if self.state == SandboxState::SuspendedHidden {
                    self.state = if self.holds_primary_lease {
                        SandboxState::ActiveCompute
                    } else {
                        SandboxState::WarmupEligible
                    };
                }
            }
            SandboxEvent::ThermalThrottleEntered => {
                if self.state == SandboxState::ActiveCompute {
                    self.state = SandboxState::ThrottledDegraded;
                }
            }
            SandboxEvent::ThermalThrottleCleared => {
                if self.state == SandboxState::ThrottledDegraded
                    && self.vram_tier < WatermarkTier::Critical
                {
                    self.state = SandboxState::ActiveCompute;
                }
            }
            SandboxEvent::VramWatermarkChanged(tier) => {
                self.vram_tier = tier;
                if tier == WatermarkTier::Critical && self.state == SandboxState::ActiveCompute {
                    self.state = SandboxState::ThrottledDegraded;
                }
            }
            SandboxEvent::CheckpointDrainRequested => {
                if self.state == SandboxState::ActiveCompute
                    || self.state == SandboxState::ThrottledDegraded
                {
                    self.state = SandboxState::DrainingForCheckpoint;
                }
            }
            SandboxEvent::CheckpointDrainFinished => {
                if self.state == SandboxState::DrainingForCheckpoint {
                    self.state = if self.is_hidden {
                        SandboxState::SuspendedHidden
                    } else {
                        SandboxState::ActiveCompute
                    };
                }
            }
        }
        self.outcome()
    }

    #[must_use]
    const fn outcome(&self) -> SandboxTransitionOutcome {
        let allow_compute = matches!(
            self.state,
            SandboxState::ActiveCompute | SandboxState::ThrottledDegraded
        );
        let allow_viz = !self.is_hidden
            && !matches!(
                self.state,
                SandboxState::SuspendedHidden | SandboxState::Terminated
            );
        let reclaim = matches!(
            self.vram_tier,
            WatermarkTier::Pressure | WatermarkTier::Critical
        );
        SandboxTransitionOutcome {
            state: self.state,
            allow_gpu_compute: allow_compute,
            allow_gpu_viz_300us: allow_viz,
            requires_vram_reclaim: reclaim,
        }
    }
}

impl Default for SandboxLifecycleFsm {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_tab_zeros_viz_and_quarantine_blocks_compute() {
        let mut fsm = SandboxLifecycleFsm::new();
        let _ = fsm.handle_event(SandboxEvent::ProfilingCompleted {
            bit_exact_verified: true,
        });
        let active = fsm.handle_event(SandboxEvent::PrimaryLeaseAcquired);
        assert!(active.allow_gpu_compute && active.allow_gpu_viz_300us);

        let hidden = fsm.handle_event(SandboxEvent::VisibilityHidden);
        assert!(!hidden.allow_gpu_viz_300us);

        let _ = fsm.handle_event(SandboxEvent::VisibilityVisible);
        let slashed = fsm.handle_event(SandboxEvent::AuditSlashDetected);
        assert_eq!(slashed.state, SandboxState::Quarantined);
        assert!(!slashed.allow_gpu_compute);
    }
}