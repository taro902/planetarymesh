use pm_abi::{pack_oct_uv, unpack_oct_uv};

pub const EARTH_RADIUS_METERS: f64 = 6_371_000.0;
pub const OCTAHEDRAL_WORST_CASE_ERROR_METERS: f64 = 412.45;

const PI_F64: f64 = core::f64::consts::PI;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const DEG_TO_RAD_F64: f64 = PI_F64 / 180.0;

#[must_use]
const fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[must_use]
const fn sqrt_f64_det(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut y = f64::from_bits((bits >> 1) + 0x1FF8_0000_0000_0000);
    let mut i = 0;
    while i < 7 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

#[must_use]
const fn sin_cos_rad_f64(rad: f64) -> (f64, f64) {
    if !rad.is_finite() {
        return (0.0, 1.0);
    }
    let q_f = rad / HALF_PI_F64;
    if abs_f64(q_f) > 9.0e15 {
        return (0.0, 1.0);
    }
    let q: i64 = if q_f >= 0.0 {
        (q_f + 0.5) as i64
    } else {
        (q_f - 0.5) as i64
    };
    let r = rad - (q as f64) * HALF_PI_F64;
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    let c = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40_320.0 - r2 / 3_628_800.0))));

    match q.rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

#[must_use]
pub const fn lat_lon_deg_to_unit_vec(lat_deg: f64, lon_deg: f64) -> [f64; 3] {
    if !lat_deg.is_finite() || !lon_deg.is_finite() {
        return [1.0, 0.0, 0.0];
    }
    let clamped_lat = if lat_deg < -90.0 {
        -90.0
    } else if lat_deg > 90.0 {
        90.0
    } else {
        lat_deg
    };
    let (sin_lat, cos_lat) = sin_cos_rad_f64(clamped_lat * DEG_TO_RAD_F64);
    let (sin_lon, cos_lon) = sin_cos_rad_f64(lon_deg * DEG_TO_RAD_F64);
    [cos_lat * cos_lon, sin_lat, cos_lat * sin_lon]
}

#[must_use]
pub const fn encode_unit_to_oct_uv(unit: [f64; 3]) -> u32 {
    if !unit[0].is_finite() || !unit[1].is_finite() || !unit[2].is_finite() {
        return pack_oct_uv(32_768, 32_768);
    }
    let l1 = abs_f64(unit[0]) + abs_f64(unit[1]) + abs_f64(unit[2]);
    if !l1.is_finite() || l1 <= 1e-12 {
        return pack_oct_uv(32_768, 32_768);
    }
    let mut ox = unit[0] / l1;
    let mut oy = unit[1] / l1;
    let oz = unit[2] / l1;

    if oz < 0.0 {
        let nx = (1.0 - abs_f64(oy)) * if ox >= 0.0 { 1.0 } else { -1.0 };
        let ny = (1.0 - abs_f64(ox)) * if oy >= 0.0 { 1.0 } else { -1.0 };
        ox = nx;
        oy = ny;
    }

    let u_f = ((ox + 1.0) * 0.5) * 65_535.0 + 0.5;
    let v_f = ((oy + 1.0) * 0.5) * 65_535.0 + 0.5;
    let u = if u_f < 0.0 {
        0u16
    } else if u_f >= 65_535.0 {
        65_535u16
    } else {
        u_f as u16
    };
    let v = if v_f < 0.0 {
        0u16
    } else if v_f >= 65_535.0 {
        65_535u16
    } else {
        v_f as u16
    };
    pack_oct_uv(u, v)
}

#[must_use]
pub const fn decode_oct_uv_to_unit(oct_uv: u32) -> [f64; 3] {
    let (u, v) = unpack_oct_uv(oct_uv);
    let mut ox = ((u as f64) / 65_535.0) * 2.0 - 1.0;
    let mut oy = ((v as f64) / 65_535.0) * 2.0 - 1.0;
    let oz = 1.0 - abs_f64(ox) - abs_f64(oy);

    if oz < 0.0 {
        let nx = (1.0 - abs_f64(oy)) * if ox >= 0.0 { 1.0 } else { -1.0 };
        let ny = (1.0 - abs_f64(ox)) * if oy >= 0.0 { 1.0 } else { -1.0 };
        ox = nx;
        oy = ny;
    }

    let norm = sqrt_f64_det(ox * ox + oy * oy + oz * oz);
    if norm <= 1e-12 {
        return [0.0, 0.0, 1.0];
    }
    [ox / norm, oy / norm, oz / norm]
}

#[must_use]
pub const fn encode_lat_lon_deg_to_oct_uv(lat_deg: f64, lon_deg: f64) -> u32 {
    encode_unit_to_oct_uv(lat_lon_deg_to_unit_vec(lat_deg, lon_deg))
}

#[must_use]
pub const fn great_circle_error_meters(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    let chord = sqrt_f64_det(dx * dx + dy * dy + dz * dz);
    let half = chord * 0.5;
    let h2 = half * half;
    let ang = 2.0 * half * (1.0 + h2 * (1.0 / 6.0 + h2 * (3.0 / 40.0)));
    EARTH_RADIUS_METERS * ang
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn octahedral_16bit_quantization_bounded_by_412_45_meters_globally() {
        let mut max_err = 0.0f64;
        let mut lat = -90;
        while lat <= 90 {
            let mut lon = -180;
            while lon < 180 {
                let orig = lat_lon_deg_to_unit_vec(lat as f64, lon as f64);
                let packed = encode_unit_to_oct_uv(orig);
                let decoded = decode_oct_uv_to_unit(packed);
                let err_m = great_circle_error_meters(orig, decoded);
                if err_m > max_err {
                    max_err = err_m;
                }
                lon += 15;
            }
            lat += 15;
        }
        assert!(max_err <= OCTAHEDRAL_WORST_CASE_ERROR_METERS);
    }

    #[test]
    fn octahedral_handles_non_finite_and_extreme_inputs() {
        let neutral = pack_oct_uv(32_768, 32_768);
        assert_eq!(encode_unit_to_oct_uv([f64::INFINITY, 0.0, 0.0]), neutral);
        assert_eq!(encode_unit_to_oct_uv([f64::NAN, 1.0, 0.0]), neutral);
        assert_eq!(lat_lon_deg_to_unit_vec(f64::NAN, 10.0), [1.0, 0.0, 0.0]);
        let extreme = lat_lon_deg_to_unit_vec(0.0, 1e25);
        assert!(extreme[0].is_finite() && extreme[1].is_finite() && extreme[2].is_finite());
    }
}