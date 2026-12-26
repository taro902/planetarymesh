#define _POSIX_C_SOURCE 200809L
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

#define DUDECT_TOTAL_SAMPLES 1000000
#define DUDECT_HALF_SAMPLES 500000
#define DUDECT_T_THRESHOLD 4.5
#define MLKEM_Q 3329
#define MLKEM_BARRETT_V 20159
#define MLKEM_QINV (-3327)
#define MLKEM_CT_MULT 10321340ULL

static inline uint64_t read_cycles(void) {
#if defined(__x86_64__) || defined(__i386__)
    uint32_t lo = 0;
    uint32_t hi = 0;
    uint32_t aux = 0;
    __asm__ __volatile__("rdtscp" : "=a"(lo), "=d"(hi), "=c"(aux) :: "memory");
    (void)aux;
    return ((uint64_t)hi << 32) | (uint64_t)lo;
#elif defined(__aarch64__)
    uint64_t val = 0;
    __asm__ __volatile__("isb; mrs %0, cntvct_el0" : "=r"(val) :: "memory");
    return val;
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC_RAW, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
#endif
}

static inline int16_t ct_montgomery_reduce(int32_t a) {
    int16_t t = (int16_t)((uint32_t)a * (uint32_t)MLKEM_QINV);
    return (int16_t)((a - (int32_t)t * MLKEM_Q) >> 16);
}

static inline int16_t ct_barrett_reduce(int16_t a) {
    int32_t t = (MLKEM_BARRETT_V * (int32_t)a + (1 << 25)) >> 26;
    return (int16_t)(a - (int16_t)t * MLKEM_Q);
}

static inline uint16_t ct_compress_10(int16_t a) {
    int16_t r = ct_barrett_reduce(a);
    int16_t canon = (int16_t)(r + ((r >> 15) & MLKEM_Q));
    uint64_t num = ((uint64_t)(uint16_t)canon << 11) + (uint64_t)MLKEM_Q;
    return (uint16_t)(((num * MLKEM_CT_MULT) >> 36) & 0x3FFULL);
}

static inline uint8_t ct_barrier_u8(uint8_t v) {
#if defined(__GNUC__) || defined(__clang__)
    __asm__ __volatile__("" : "+r"(v));
    return v;
#else
    volatile uint8_t x = v;
    return x;
#endif
}

static inline uint8_t ct_gf256_mul(uint8_t a, uint8_t b) {
    uint8_t acc = 0;
    for (int i = 0; i < 8; i++) {
        uint8_t mask = ct_barrier_u8((uint8_t)(0u - (uint8_t)(b & 1u)));
        acc ^= (uint8_t)(a & mask);
        uint8_t hi = ct_barrier_u8((uint8_t)(0u - (uint8_t)(a >> 7)));
        a = (uint8_t)((uint8_t)(a << 1) ^ (uint8_t)(0x1Du & hi));
        b >>= 1;
    }
    return acc;
}

static uint64_t xorshift64(uint64_t *state) {
    uint64_t x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    return x;
}

typedef struct {
    double n;
    double mean;
    double m2;
} WelfordStats;

static void welford_push(WelfordStats *s, double x) {
    s->n += 1.0;
    double delta = x - s->mean;
    s->mean += delta / s->n;
    double delta2 = x - s->mean;
    s->m2 += delta * delta2;
}

static double welch_t_value(const WelfordStats *a, const WelfordStats *b) {
    if (a->n < 2.0 || b->n < 2.0) {
        return 0.0;
    }
    double var_a = a->m2 / (a->n - 1.0);
    double var_b = b->m2 / (b->n - 1.0);
    double denom = sqrt(var_a / a->n + var_b / b->n);
    if (denom <= 1e-12) {
        return 0.0;
    }
    return (a->mean - b->mean) / denom;
}

static uint32_t run_kernel_batch(const int16_t *poly, uint8_t gf_b) {
    uint32_t acc = 0;
    for (int i = 0; i < 64; i++) {
        int16_t m = ct_montgomery_reduce((int32_t)poly[i] * 1441);
        uint16_t c = ct_compress_10(m);
        uint8_t g = ct_gf256_mul((uint8_t)(c & 0xFFu), gf_b);
        acc ^= ((uint32_t)c << 8) | (uint32_t)g;
    }
    return acc;
}

int main(void) {
    uint64_t rng = 0x9E3779B97F4A7C15ULL;
    int16_t fixed_poly[64];
    int16_t rand_poly[64];
    for (int i = 0; i < 64; i++) {
        fixed_poly[i] = 0;
    }

    WelfordStats cls0 = {0.0, 0.0, 0.0};
    WelfordStats cls1 = {0.0, 0.0, 0.0};
    volatile uint32_t sink = 0;

    for (int iter = 0; iter < DUDECT_TOTAL_SAMPLES; iter++) {
        int cls = (int)(xorshift64(&rng) & 1ULL);
        const int16_t *ptr = fixed_poly;
        uint8_t gf_b = 0x01u;
        if (cls == 1) {
            for (int k = 0; k < 64; k++) {
                rand_poly[k] = (int16_t)(xorshift64(&rng) & 0xFFFFu);
            }
            ptr = rand_poly;
            gf_b = (uint8_t)((xorshift64(&rng) & 0xFEu) | 1u);
        }
        uint64_t t0 = read_cycles();
        uint32_t res = run_kernel_batch(ptr, gf_b);
        uint64_t t1 = read_cycles();
        sink ^= res;

        uint64_t dt = t1 - t0;
        if (iter >= 2000 && dt < 20000ULL) {
            if (cls == 0) {
                welford_push(&cls0, (double)dt);
            } else {
                welford_push(&cls1, (double)dt);
            }
        }
    }

    double t_stat = welch_t_value(&cls0, &cls1);
    double abs_t = fabs(t_stat);
    double sensitivity_cycles = 4.5 * sqrt((2.0 * 20.0 * 20.0) / (double)DUDECT_HALF_SAMPLES);
    int passed = abs_t < DUDECT_T_THRESHOLD ? 1 : 0;

    printf(
        "{\"samples\":%d,\"n0\":%.0f,\"n1\":%.0f,\"mean0\":%.3f,\"mean1\":%.3f,\"welch_t\":%.4f,\"abs_t\":%.4f,\"sensitivity_cycles\":%.3f,\"sink\":%u,\"pass\":%s}\n",
        DUDECT_TOTAL_SAMPLES,
        cls0.n,
        cls1.n,
        cls0.mean,
        cls1.mean,
        t_stat,
        abs_t,
        sensitivity_cycles,
        (unsigned)sink,
        passed ? "true" : "false"
    );
    return passed ? 0 : 1;
}
