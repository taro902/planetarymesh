pub const MAX_PREDICTED_PORTS: usize = 16;
pub const MIN_UNPRIVILEGED_PORT: u16 = 1_024;
pub const MAX_PREDICTABLE_STRIDE: i16 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PortPredictionError {
    UnpredictableStride(i16),
    ZeroStride,
    ZeroCountRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortPredictionPlan {
    pub stride: i16,
    pub ports: [u16; MAX_PREDICTED_PORTS],
    pub count: usize,
}

#[must_use]
const fn wrap_ephemeral_port(port: u16, delta: i32) -> u16 {
    let span = (u16::MAX as i32) - (MIN_UNPRIVILEGED_PORT as i32) + 1;
    let rel = (port as i32) - (MIN_UNPRIVILEGED_PORT as i32);
    let shifted = (rel + delta).rem_euclid(span);
    (MIN_UNPRIVILEGED_PORT as i32 + shifted) as u16
}

#[must_use]
pub fn predict_symmetric_ports(
    port_probe_1: u16,
    port_probe_2: u16,
    requested_count: usize,
) -> Result<PortPredictionPlan, PortPredictionError> {
    if requested_count == 0 {
        return Err(PortPredictionError::ZeroCountRequested);
    }
    let stride = port_probe_2.wrapping_sub(port_probe_1) as i16;
    if stride == 0 {
        return Err(PortPredictionError::ZeroStride);
    }
    if stride.saturating_abs() > MAX_PREDICTABLE_STRIDE {
        return Err(PortPredictionError::UnpredictableStride(stride));
    }

    let count = requested_count.min(MAX_PREDICTED_PORTS);
    let mut ports = [0u16; MAX_PREDICTED_PORTS];
    let mut i = 0;
    while i < count {
        let step_mul = (i as i32) + 1;
        ports[i] = wrap_ephemeral_port(port_probe_2, (stride as i32) * step_mul);
        i += 1;
    }

    Ok(PortPredictionPlan {
        stride,
        ports,
        count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symmetric_port_predictor_tracks_linear_stride_and_wraps() {
        let Ok(plan) = predict_symmetric_ports(65_530, 65_534, 4) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(plan.stride, 4);
        assert_eq!(plan.count, 4);
        assert!(plan.ports[0] >= MIN_UNPRIVILEGED_PORT);
        assert_eq!(
            predict_symmetric_ports(10_000, 12_000, 4),
            Err(PortPredictionError::UnpredictableStride(2_000))
        );
    }
}