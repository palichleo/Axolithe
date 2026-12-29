// What every rounding shares, as ggml-quants.c and ggml-impl.h compute it (llama.cpp b13759, MIT licence, (c) the ggml authors).
// TYPE: the number of the type in ggml. NOTED: whether the notes of its columns are known; without them ggml rounds
// otherwise. SOURCE: how the weights are written, 30 for BF16, 1 for F16, 0 for F32.
typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef long long i64;
#define HERE __device__ __forceinline__
#define EPSILON 1e-15f

#if SOURCE == 0
typedef float stored;
#else
typedef u16 stored;
#endif

HERE int nearest(float v) { return (__float_as_int(v + 12582912.f) & 0x007fffff) - 0x00400000; }
HERE int clamp(int v, int low, int high) { return v < low ? low : v > high ? high : v; }

HERE u16 to_half(float f) {
    float base = (fabsf(f) * 5.192296858534828e33f) * 7.703719777548943e-34f;
    const u32 w = __float_as_uint(f), twice = w + w, sign = w & 0x80000000u;
    u32 bias = twice & 0xFF000000u;
    if (bias < 0x71000000u) bias = 0x71000000u;
    base = __uint_as_float((bias >> 1) + 0x07800000u) + base;
    const u32 bits = __float_as_uint(base);
    return (sign >> 16) | (twice > 0xFF000000u ? 0x7E00u : ((bits >> 13) & 0x7C00u) + (bits & 0x0FFFu));
}

HERE float from_half(u16 h) {
    const u32 sign = (u32)(h & 0x8000) << 16, exponent = (h >> 10) & 31, mantissa = h & 1023;
    if (!exponent) return __uint_as_float(__float_as_uint(mantissa * 5.9604644775390625e-8f) | sign);
    return __uint_as_float(sign | ((exponent == 31 ? 255 : exponent + 112) << 23) | (mantissa << 13));
}

HERE float weight(const stored * w, size_t i) {
#if SOURCE == 0
    return w[i];
#elif SOURCE == 1
    return from_half(w[i]);
#else
    return __uint_as_float((u32)w[i] << 16);
#endif
}
