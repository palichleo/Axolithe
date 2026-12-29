// The types whose block holds 32 weights: Q8_0, and those a row that is no multiple of 256 falls back on (Q4_0, Q4_1, Q5_0,
// Q5_1, IQ4_NL). A thread takes a block. With notes, four of them weigh a row by its whole energy, summed in its order: `energy`.
#if TYPE == 8
enum { TOP = 127, BYTES = 34 };
#elif TYPE == 2 || TYPE == 20
enum { TOP = 8, BYTES = 18 };
#elif TYPE == 3
enum { TOP = 15, BYTES = 20 };
#elif TYPE == 6
enum { TOP = 16, BYTES = 22 };
#elif TYPE == 7
enum { TOP = 31, BYTES = 24 };
#endif
enum { N = 32 };
#define ASYMMETRIC (TYPE == 3 || TYPE == 7)

// The codes of a block and the values the file will give back; `d` and `m` as it holds them.
HERE void encode(const float * x, const float * q, float energy, u16 & d, u16 & m, int * l, float * y) {
    m = 0;
#if TYPE == 8
    float largest = 0;
    #pragma unroll
    for (int i = 0; i < N; i++) {
        const float a = fabsf(x[i]);
        largest = largest > a ? largest : a;
    }
    const float scale = largest / 127, inverse = scale ? 1.0f / scale : 0.0f;
    d = to_half(scale);
    #pragma unroll
    for (int i = 0; i < N; i++) l[i] = (int)roundf(x[i] * inverse);
#elif TYPE == 20
    float p[N], sum = 0;
    #pragma unroll
    for (int i = 0; i < N; i++) sum += x[i] * x[i];
    sum *= 2.f / N;
    #pragma unroll
    for (int i = 0; i < N; i++) p[i] = NOTED ? q[i] * sqrtf(sum + x[i] * x[i]) : x[i] * x[i];
    const float scale = scale_of_levels<N>(x, p), inverse = scale ? 1 / scale : 0;
    d = to_half(scale);
    #pragma unroll
    for (int i = 0; i < N; i++) l[i] = level(inverse * x[i]);
#elif NOTED
    float p[N], inverse;
    #pragma unroll
    for (int i = 0; i < N; i++) p[i] = q[i] * sqrtf(energy + x[i] * x[i]);
#if ASYMMETRIC
    float minimum, from;
    d = to_half(scale_and_minimum<N, TOP, true>(x, p, minimum, inverse, from, -0.9f, 0.05f, 36, false));
    m = to_half(-minimum);
    #pragma unroll
    for (int i = 0; i < N; i++) {
        const float u = inverse * (x[i] - from);
        l[i] = u > 0 ? nearest(u < TOP ? u : (float)TOP) : 0;
    }
#else
    bool empty;
    d = to_half(scale_alone<N, TOP>(x, p, inverse, empty));
    #pragma unroll
    for (int i = 0; i < N; i++) l[i] = empty ? 0 : TOP + clamp(nearest(inverse * x[i]), -TOP, TOP - 1);
#endif
#elif ASYMMETRIC
    float low = x[0], high = x[0];
    #pragma unroll
    for (int i = 1; i < N; i++) {
        if (x[i] < low) low = x[i];
        if (x[i] > high) high = x[i];
    }
    const float scale = (high - low) / TOP, inverse = scale ? 1.0f / scale : 0.0f;
    d = to_half(scale);
    m = to_half(low);
    #pragma unroll
    for (int i = 0; i < N; i++) {
        const int v = (int)((x[i] - low) * inverse + 0.5f);
        l[i] = v < TOP ? v : TOP;
    }
#else
    float largest = 0, extreme = 0;
    #pragma unroll
    for (int i = 0; i < N; i++) {
        const float a = fabsf(x[i]);
        if (largest < a) {
            largest = a;
            extreme = x[i];
        }
    }
    const float scale = extreme / -TOP, inverse = scale ? 1.0f / scale : 0.0f;
    d = to_half(scale);
    #pragma unroll
    for (int i = 0; i < N; i++) {
        const int v = (int)(x[i] * inverse + (TOP + 0.5f));
        l[i] = v < 2 * TOP - 1 ? v : 2 * TOP - 1;
    }
#endif
    const float stored = from_half(d), low_stored = from_half(m);
    #pragma unroll
    for (int i = 0; i < N; i++) {
#if TYPE == 20
        y[i] = stored * LEVEL[l[i]];
#elif ASYMMETRIC
        y[i] = stored * l[i] + low_stored;
#elif TYPE == 8
        y[i] = stored * l[i];
#else
        y[i] = stored * (l[i] - TOP);
#endif
    }
}

HERE void pack(u8 * o, const int * l, u16 d, u16 m) {
    o[0] = d;
    o[1] = d >> 8;
#if TYPE == 8
    for (int i = 0; i < N; i++) o[2 + i] = (u8)l[i];
#else
    int at = 2;
#if ASYMMETRIC
    o[at++] = m;
    o[at++] = m >> 8;
#endif
#if TYPE == 6 || TYPE == 7
    u32 high = 0;
    for (int i = 0; i < N; i++) high |= (u32)((l[i] >> 4) & 1) << i;
    for (int i = 0; i < 4; i++) o[at++] = high >> (8 * i);
#endif
    for (int i = 0; i < 16; i++) o[at + i] = (l[i] & 15) | ((l[i + 16] & 15) << 4);
#endif
}

// As in wide.cu. `energy`: the mean square of each row, for the types that weigh it.
extern "C" __global__ void round_rows(const stored * __restrict__ w, const float * __restrict__ notes, u8 * __restrict__ out,
        double * __restrict__ sums, const float * __restrict__ heard, const float * __restrict__ mean, const float * __restrict__ energy,
        i64 blocks, i64 per_row, i64 per_slice, i64 first) {
    const i64 b = (i64)blockIdx.x * blockDim.x + threadIdx.x;
    if (b >= blocks) return;
    const i64 row = b / per_row, heard_at = ((first + row) / per_slice * per_row + b % per_row) * N;
    float x[N], y[N], q[N];
    int l[N];
    u16 d, m;
    #pragma unroll
    for (int i = 0; i < N; i++) {
        x[i] = weight(w, b * N + i);
#if NOTED
        q[i] = notes[heard_at + i];
#endif
    }
    encode(x, q, energy ? energy[row] : 0.f, d, m, l, y);
    if (out) pack(out + b * BYTES, l, d, m);
    if (sums) judge<N>(x, y, heard ? heard + heard_at : 0, mean ? mean + heard_at : 0, sums + b * 4);
}

// The mean square of each row, summed in its order.
extern "C" __global__ void row_energy(const stored * __restrict__ w, float * __restrict__ energy, i64 rows, i64 columns) {
    const i64 r = (i64)blockIdx.x * blockDim.x + threadIdx.x;
    if (r >= rows) return;
    float sum = 0;
    for (i64 i = 0; i < columns; i++) {
        const float v = weight(w, r * columns + i);
        sum += v * v;
    }
    energy[r] = sum / columns;
}
