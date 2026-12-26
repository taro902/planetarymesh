import hashlib
import shutil
import subprocess
import sys
from pathlib import Path

P61 = (1 << 61) - 1
OMEGA_14 = (1956871666301528361, 488308192122323366)
MLKEM_Q = 3329
MLKEM_QINV = -3327
MLKEM_BARRETT_V = 20159
MLKEM_CT_MULT = 10321340


def check_rns_4_5_8() -> None:
    moduli_sets = [
        [2147483647, 2147483629, 2147483587, 2147483579],
        [2147483647, 2147483629, 2147483587, 2147483579, 2147483563],
        [
            2147483647,
            2147483629,
            2147483587,
            2147483579,
            2147483563,
            2147483549,
            2147483543,
            2147483497,
        ],
    ]
    for mods in moduli_sets:
        prod = 1
        for m in mods:
            prod *= m
        for val in (0, 1, 42, (1 << 63) - 19, (1 << 95) + 777):
            x = val % prod
            residues = [x % m for m in mods]
            rec = 0
            for m, r in zip(mods, residues):
                mi = prod // m
                inv = pow(mi % m, -1, m)
                rec = (rec + r * mi * inv) % prod
            if rec != x:
                raise AssertionError(f"RNS-{len(mods)} CRT mismatch")


def check_ternary_5trit_and_lut4() -> None:
    seen = set()
    for t0 in (-1, 0, 1):
        for t1 in (-1, 0, 1):
            for t2 in (-1, 0, 1):
                for t3 in (-1, 0, 1):
                    for t4 in (-1, 0, 1):
                        enc = (t0 + 1) + 3 * (
                            (t1 + 1) + 3 * ((t2 + 1) + 3 * ((t3 + 1) + 3 * (t4 + 1)))
                        )
                        if not (0 <= enc < 243):
                            raise AssertionError("5-trit encoding out of [0..242]")
                        seen.add(enc)
                        v = enc
                        dec = []
                        for _ in range(5):
                            dec.append((v % 3) - 1)
                            v //= 3
                        if tuple(dec) != (t0, t1, t2, t3, t4):
                            raise AssertionError("5-trit decode mismatch")
    if len(seen) != 243:
        raise AssertionError("5-trit bijection incomplete")

    act = (-127, 43, -19, 125)
    t1 = [-act[0], 0, act[0]]
    t2 = [t1[k] - act[1] for k in range(3)] + list(t1) + [t1[k] + act[1] for k in range(3)]
    t3 = [t2[k] - act[2] for k in range(9)] + list(t2) + [t2[k] + act[2] for k in range(9)]
    lut = [t3[k] - act[3] for k in range(27)] + list(t3) + [t3[k] + act[3] for k in range(27)]
    for w0 in (-1, 0, 1):
        for w1 in (-1, 0, 1):
            for w2 in (-1, 0, 1):
                for w3 in (-1, 0, 1):
                    idx = (w0 + 1) + 3 * ((w1 + 1) + 3 * ((w2 + 1) + 3 * (w3 + 1)))
                    ref = w0 * act[0] + w1 * act[1] + w2 * act[2] + w3 * act[3]
                    if lut[idx] != ref:
                        raise AssertionError("LUT-4 dot product mismatch")


def check_q824_sinkhorn_and_tree_specdec() -> None:
    q = 1 << 24
    mat = [[q // 2, q // 4], [q // 4, q // 2]]
    for _ in range(12):
        for r in range(2):
            rs = mat[r][0] + mat[r][1]
            mat[r][0] = (mat[r][0] << 24) // rs
            mat[r][1] = (mat[r][1] << 24) // rs
        for c in range(2):
            cs = mat[0][c] + mat[1][c]
            mat[0][c] = (mat[0][c] << 24) // cs
            mat[1][c] = (mat[1][c] << 24) // cs
    for r in range(2):
        if abs((mat[r][0] + mat[r][1]) - q) > 4:
            raise AssertionError("Q8.24 Sinkhorn row drift")

    alpha_q = 12079596
    cost_q = 838861
    oma = q - alpha_q
    rej = ((((oma * oma) >> 24) * oma) >> 24)
    p_tree = q - rej
    e_tree = q
    p_pow = q
    for _ in range(5):
        p_pow = (p_pow * p_tree) >> 24
        e_tree += p_pow
    denom = q + 5 * cost_q
    s_tree = (e_tree << 24) // denom
    x100 = ((s_tree * 100) + (q // 2)) >> 24
    if x100 != 454:
        raise AssertionError(f"Tree SpecDec speedup x100={x100} != 454")


def e2_add(u: tuple[int, int], v: tuple[int, int]) -> tuple[int, int]:
    return ((u[0] + v[0]) % P61, (u[1] + v[1]) % P61)


def e2_sub(u: tuple[int, int], v: tuple[int, int]) -> tuple[int, int]:
    return ((u[0] - v[0]) % P61, (u[1] - v[1]) % P61)


def e2_mul(u: tuple[int, int], v: tuple[int, int]) -> tuple[int, int]:
    return (
        (u[0] * v[0] - u[1] * v[1]) % P61,
        (u[0] * v[1] + u[1] * v[0]) % P61,
    )


def e2_pow(u: tuple[int, int], e: int) -> tuple[int, int]:
    acc = (1, 0)
    b = u
    while e > 0:
        if e & 1:
            acc = e2_mul(acc, b)
        b = e2_mul(b, b)
        e >>= 1
    return acc


def e2_inv(u: tuple[int, int]) -> tuple[int, int]:
    norm = (u[0] * u[0] + u[1] * u[1]) % P61
    ni = pow(norm, P61 - 2, P61)
    return ((u[0] * ni) % P61, ((-u[1]) * ni) % P61)


def check_fp61_ext2_ntt_and_whir() -> None:
    if e2_pow(OMEGA_14, 16384) != (1, 0) or e2_pow(OMEGA_14, 4096) != (0, 1):
        raise AssertionError("OMEGA_14 order mismatch")

    inv4 = 1 << 59
    poly = [((i * 19 + 3) % P61, (i * 37 + 5) % P61) for i in range(64)]
    alpha = (123456, 654321)
    a2 = e2_mul(alpha, alpha)
    a3 = e2_mul(a2, alpha)
    folded_poly = [
        e2_add(
            e2_add(poly[4 * i], e2_mul(alpha, poly[4 * i + 1])),
            e2_add(e2_mul(a2, poly[4 * i + 2]), e2_mul(a3, poly[4 * i + 3])),
        )
        for i in range(16)
    ]

    omega = e2_pow(OMEGA_14, 4)
    for c in (0, 1, 17, 511, 1023):
        y = e2_pow(omega, c)
        vals = []
        for s in range(4):
            pt = e2_mul(y, e2_pow((0, 1), s))
            acc = (0, 0)
            for coef in reversed(poly):
                acc = e2_add(e2_mul(acc, pt), coef)
            vals.append(acc)
        v0, v1, v2, v3 = vals
        s0 = e2_add(e2_add(v0, v1), e2_add(v2, v3))
        s1 = e2_add(e2_add(v0, (v1[1], (-v1[0]) % P61)), e2_sub(((-v3[1]) % P61, v3[0]), v2))
        s2 = e2_add(e2_sub(v0, v1), e2_sub(v2, v3))
        s3 = e2_add(e2_add(v0, ((-v1[1]) % P61, v1[0])), e2_sub((v3[1], (-v3[0]) % P61), v2))
        yi = e2_inv(y)
        yi2 = e2_mul(yi, yi)
        yi3 = e2_mul(yi2, yi)
        g0 = ((s0[0] * inv4) % P61, (s0[1] * inv4) % P61)
        g1 = e2_mul(((s1[0] * inv4) % P61, (s1[1] * inv4) % P61), yi)
        g2 = e2_mul(((s2[0] * inv4) % P61, (s2[1] * inv4) % P61), yi2)
        g3 = e2_mul(((s3[0] * inv4) % P61, (s3[1] * inv4) % P61), yi3)
        folded_val = e2_add(
            e2_add(g0, e2_mul(alpha, g1)), e2_add(e2_mul(a2, g2), e2_mul(a3, g3))
        )
        z = e2_pow(y, 4)
        expected = (0, 0)
        for coef in reversed(folded_poly):
            expected = e2_add(e2_mul(expected, z), coef)
        if folded_val != expected:
            raise AssertionError("WHIR 4-to-1 coset folding 0-bit mismatch")


def check_mlkem768_barrett_montgomery() -> None:
    if (MLKEM_Q * MLKEM_QINV) % 65536 != 1:
        raise AssertionError("Montgomery qinv mismatch")
    if pow(17, 128, MLKEM_Q) != 3328 or pow(17, 256, MLKEM_Q) != 1:
        raise AssertionError("ML-KEM zeta order mismatch")
    for a in range(-32768, 32768):
        t = (MLKEM_BARRETT_V * a + (1 << 25)) >> 26
        r = a - t * MLKEM_Q
        if not (-1664 <= r <= 1664) or (r - a) % MLKEM_Q != 0:
            raise AssertionError("Barrett reduction mismatch")
    for d in (1, 4, 10):
        mask = (1 << d) - 1
        for x in range(MLKEM_Q):
            spec = (((x << (d + 1)) + MLKEM_Q) // (2 * MLKEM_Q)) & mask
            got = ((((x << (d + 1)) + MLKEM_Q) * MLKEM_CT_MULT) >> 36) & mask
            if got != spec:
                raise AssertionError(f"CT compress d={d} mismatch at x={x}")
    if hashlib.sha3_256(b"").hexdigest()[:8] != "a7ffc6f8":
        raise AssertionError("SHA3-256 sanity failed")


def check_zk_sumcheck_and_fp61_fermat_inv() -> None:
    p2 = P61 * P61
    for v in range(1, 21):
        if not ((1 + 3 * v) * (1 << 100) < p2):
            raise AssertionError(f"Soundness budget failed at v={v}")
        inv2v = pow(1 << v, P61 - 2, P61)
        if ((1 << v) * inv2v) % P61 != 1:
            raise AssertionError(f"2^v inverse failed at v={v}")
    for z in (1, 2, 7, (1 << 32) - 1, P61 - 1, P61 // 2):
        inv = pow(z, P61 - 2, P61)
        if (z * inv) % P61 != 1:
            raise AssertionError(f"Fermat inverse mismatch for z={z}")
    if pow(0, P61 - 2, P61) != 0:
        raise AssertionError("Zero inverse must return zero")


def balanced_base16_py(val: int) -> list[int]:
    digits: list[int] = []
    cur = val
    for _ in range(4):
        rem = cur & 15
        if rem >= 8:
            rem -= 16
        digits.append(rem)
        cur = (cur - rem) // 16
    if cur != 0:
        raise AssertionError(f"balanced_base16 residual {cur} for {val}")
    return digits


def ge_parity_py(p_gb_bps: int, p_bg_bps: int) -> int:
    import math
    pgb = max(0, min(10000, p_gb_bps))
    pbg = max(500, min(10000, p_bg_bps))
    denom = pgb + pbg
    pi_b = (pgb * 10000) // denom
    mean_scaled = 64 * pi_b
    burst_num = 20000 - denom
    var_scaled = (64 * pi_b * (10000 - pi_b) * burst_num) // denom
    total_scaled = mean_scaled + 4 * math.isqrt(var_scaled)
    raw = (total_scaled + 9999) // 10000
    return max(4, min(64, raw))


def check_balanced_base16_and_ge_fec() -> None:
    if 16 * 16 * 8 != 2048 or not (2048 < 16383):
        raise AssertionError("LatticeFold+ norm slack constant mismatch")
    for val in range(-16383, 16384):
        digits = balanced_base16_py(val)
        rec = 0
        mult = 1
        for d in digits:
            if not (-8 <= d <= 7):
                raise AssertionError(f"Digit out of [-8, 7]: {d}")
            rec += d * mult
            mult *= 16
        if rec != val:
            raise AssertionError(f"Balanced base-16 mismatch: {rec} != {val}")
    if ge_parity_py(0, 5000) != 4:
        raise AssertionError("Gilbert-Elliott clean parity != 4")
    if ge_parity_py(500, 4500) != 24:
        raise AssertionError(f"Gilbert-Elliott moderate parity mismatch: {ge_parity_py(500, 4500)}")
    r_burst = ge_parity_py(300, 700)
    if r_burst != 64 or not (36 <= r_burst <= 64):
        raise AssertionError(f"Gilbert-Elliott burst parity mismatch: {r_burst}")
    if ge_parity_py(3000, 7000) != 34:
        raise AssertionError(f"Gilbert-Elliott severe parity mismatch: {ge_parity_py(3000, 7000)}")


def check_pq_ratchet_domain_sep() -> None:
    tr0 = bytes(32)
    ck0 = bytes([0x11]) * 32
    ep = (1).to_bytes(8, "big")
    nonce = bytes([0x22]) * 16
    ct_ok = bytes([0x33]) * 1088
    ct_bad = bytes([0x32]) + ct_ok[1:]
    ss_ok = bytes([0x44]) * 32
    ss_bad = bytes([0x45]) * 32
    tr_ok = hashlib.sha3_256(b"PM-PQRATCHET-TR-v1.2" + tr0 + ep + nonce + ct_ok).digest()
    tr_bad = hashlib.sha3_256(b"PM-PQRATCHET-TR-v1.2" + tr0 + ep + nonce + ct_bad).digest()
    okm_ok = hashlib.shake_256(b"PM-PQRATCHET-KDF-v1.2" + ck0 + ss_ok + tr_ok).digest(64)
    okm_bad = hashlib.shake_256(b"PM-PQRATCHET-KDF-v1.2" + ck0 + ss_bad + tr_bad).digest(64)
    if tr_ok == tr_bad or okm_ok[:32] == okm_bad[:32] or okm_ok[32:] == okm_bad[32:]:
        raise AssertionError("PQ ratchet domain separation failed")


def run_optional_zig_cross_check(repo_root: Path) -> str:
    zig_bin = shutil.which("zig")
    zig_src = repo_root / "crypto-zig" / "src" / "kem" / "ml_kem_768_fips203.zig"
    ratchet_src = repo_root / "crypto-zig" / "src" / "kem" / "pq_epoch_ratchet.zig"
    if zig_bin and zig_src.exists():
        res = subprocess.run([zig_bin, "test", str(zig_src)], capture_output=True, text=True)
        if res.returncode != 0:
            raise RuntimeError(f"Zig ML-KEM-768 test failed: {res.stderr}")
        if ratchet_src.exists():
            res2 = subprocess.run([zig_bin, "test", str(ratchet_src)], capture_output=True, text=True)
            if res2.returncode != 0:
                raise RuntimeError(f"Zig PQ ratchet test failed: {res2.stderr}")
        return "zig_live_pass"
    return "python_ref_only"


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    check_rns_4_5_8()
    check_ternary_5trit_and_lut4()
    check_q824_sinkhorn_and_tree_specdec()
    check_fp61_ext2_ntt_and_whir()
    check_mlkem768_barrett_montgomery()
    check_zk_sumcheck_and_fp61_fermat_inv()
    check_balanced_base16_and_ge_fec()
    check_pq_ratchet_domain_sep()
    zig_mode = run_optional_zig_cross_check(repo_root)
    print(
        f"DIFFERENTIAL_ORACLE_0BIT_PASS rns=4/5/8 ternary=243+81 q824=454x whir=exact "
        f"mlkem768=exact zksc=v20 lf16=b16 ge_fec=exact pq_ratchet=domain_sep zig={zig_mode}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())