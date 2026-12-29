// The types whose big block holds 256 weights: Q2_K, Q3_K, Q4_K, Q5_K, Q6_K and IQ4_XS. A thread takes a small block, a group
// of threads GROUP big blocks: the small ones find their scale, one thread rounds the scales, all write the codes.
enum { GROUP = 8 };
#define ASYMMETRIC (TYPE == 10 || TYPE == 12 || TYPE == 13)

// The scale of a small block; its minimum, and what gives back its codes when the rounded scale is zero.
struct Found {
    float scale, minimum, inverse, from, sum;
    bool empty;
    int kept[N];
};

HERE void search(const float * x, const float * q, float energy, Found & f) {
    float p[N];
    f.minimum = f.inverse = f.from = f.sum = 0;
    f.empty = false;
#if NOTED && TYPE == 14
    #pragma unroll
    for (int i = 0; i < N; i++) p[i] = q[i];
#elif NOTED
    #pragma unroll
    for (int i = 0; i < N; i++) {
        p[i] = q[i] * sqrtf(energy + x[i] * x[i]);
        f.sum += p[i];
    }
#elif TYPE == 10
    #pragma unroll
    for (int i = 0; i < N; i++) p[i] = fabsf(x[i]);
#elif TYPE == 12 || TYPE == 13
    float sum = 0;
    #pragma unroll
    for (int i = 0; i < N; i++) sum += x[i] * x[i];
    const float mean = sqrtf(sum / N);
    #pragma unroll
    for (int i = 0; i < N; i++) p[i] = mean + fabsf(x[i]);
#else
    #pragma unroll
    for (int i = 0; i < N; i++) p[i] = x[i] * x[i];
#endif
#if ASYMMETRIC && NOTED
    f.scale = scale_and_minimum<N, TOP, true>(x, p, f.minimum, f.inverse, f.from, -0.9f, 0.05f, 36, false);
#elif TYPE == 10
    f.scale = scale_and_minimum<N, TOP, false>(x, p, f.minimum, f.inverse, f.from, -0.5f, 0.1f, 15, true);
#elif TYPE == 12
    f.scale = scale_and_minimum<N, TOP, false>(x, p, f.minimum, f.inverse, f.from, -1.f, 0.1f, 20, false);
#elif TYPE == 13
    f.scale = scale_and_minimum<N, TOP, false>(x, p, f.minimum, f.inverse, f.from, -0.5f, 0.1f, 15, false);
#elif TYPE == 11 && !NOTED
    f.scale = scale_refined<N, TOP>(x, f.kept);
#elif TYPE == 23
    f.scale = scale_of_levels<N>(x, p);
#else
    f.scale = scale_alone<N, TOP>(x, p, f.inverse, f.empty);
#endif
}

// The scales of a big block, rounded: `d` and `m` as the codes use them, `hd` and `hm` as the file holds them.
struct Big {
    float d, m;
    u16 hd, hm;
    bool empty;
};

// `ls`, `lm`: the ranks of the small scales and minimums, on their few bits.
HERE void round_scales(const float * scale, const float * minimum, const float * sum, u8 * ls, u8 * lm, Big & big) {
    big.empty = false;
    big.m = 0;
    big.hm = 0;
#if ASYMMETRIC
    const int top = TYPE == 10 ? 15 : 63;
#if NOTED
    big.hd = to_half(scale_of_scales<K, top>(scale, ls, sum));
    big.hm = to_half(scale_of_scales<K, top>(minimum, lm, sum));
#else
    float high = 0, low = 0;
    for (int i = 0; i < K; i++) {
        if (scale[i] > high) high = scale[i];
        if (minimum[i] > low) low = minimum[i];
    }
    const float is = high > 0 ? (float)top / high : 0.f, im = low > 0 ? (float)top / low : 0.f;
    for (int i = 0; i < K; i++) {
        const u8 l = nearest(is * scale[i]), m = nearest(im * minimum[i]);
        ls[i] = l < top ? l : top;
        lm[i] = m < top ? m : top;
    }
    big.hd = to_half(high / (float)top);
    big.hm = to_half(low / (float)top);
#endif
    big.d = from_half(big.hd);
    big.m = from_half(big.hm);
#elif TYPE == 11 && NOTED
    float inverse;
    bool empty;
    big.hd = to_half(scale_alone<K, 32>(scale, sum, inverse, empty));
    big.d = from_half(big.hd);
    for (int i = 0; i < K; i++) ls[i] = empty ? 0 : 32 + clamp(nearest(inverse * scale[i]), -32, 31);
#else
    float largest = 0, extreme = 0;
    for (int i = 0; i < K; i++) {
        const float a = fabsf(scale[i]);
        if (a > largest) {
            largest = a;
            extreme = scale[i];
        }
    }
#if TYPE == 11
    const float is = extreme ? -32.f / extreme : 0.f;
    big.hd = to_half(extreme ? 1 / is : 0.f);
    big.d = from_half(big.hd);
    for (int i = 0; i < K; i++) ls[i] = extreme ? 32 + clamp((signed char)nearest(is * scale[i]), -32, 31) : 0;
#elif TYPE == 14
    big.empty = largest < EPSILON;
    const float is = big.empty ? 0.f : -128.f / extreme;
    big.hd = big.empty ? 0 : to_half(1 / is);
    big.d = from_half(big.hd);
    for (int i = 0; i < K; i++) {
        const int l = nearest(is * scale[i]);
        ls[i] = big.empty ? 0 : (u8)(l < 127 ? l : 127);
    }
#else
    // (IQ4_XS finds its codes with this scale before it is stored on sixteen bits.)
    big.d = -extreme / 32;
    big.hd = to_half(big.d);
    const float id = big.d ? 1 / big.d : 0.f;
    for (int i = 0; i < K; i++) ls[i] = 32 + clamp(nearest(id * scale[i]), -32, 31);
#endif
#endif
}

// The codes of a small block, and the values the file will give back.
HERE void encode(const float * x, const Found & f, const Big & big, int ls, int lm, u8 * l, float * y) {
#if ASYMMETRIC
    const float d = big.d * ls, m = big.m * lm;
    #pragma unroll
    for (int i = 0; i < N; i++) {
        int v;
        if (d) v = clamp(nearest((x[i] + m) / d), 0, TOP);
        else {
            const float u = f.inverse * (x[i] - f.from);
            v = NOTED ? (u > 0 ? nearest(u < TOP ? u : (float)TOP) : 0) : clamp(nearest(u), 0, TOP);
        }
        l[i] = v;
        y[i] = d * v - m;
    }
#elif TYPE == 23
    const float d = big.d * (ls - 32), id = d ? 1 / d : 0.f, stored = from_half(big.hd) * (ls - 32);
    #pragma unroll
    for (int i = 0; i < N; i++) {
        l[i] = level(id * x[i]);
        y[i] = stored * LEVEL[l[i]];
    }
#else
    const float d = big.d * (TYPE == 11 ? ls - 32 : (int)(signed char)ls);
    #pragma unroll
    for (int i = 0; i < N; i++) {
        int v = 0;
        if (d) v = TOP + clamp(nearest(x[i] / d), -TOP, TOP - 1);
#if TYPE == 11 && !NOTED
        else v = f.kept[i];
#else
        else if (!f.empty && !big.empty) v = TOP + clamp(nearest(f.inverse * x[i]), -TOP, TOP - 1);
#endif
        l[i] = v;
        y[i] = d * (v - TOP);
    }
#endif
}

// `w`: whole rows of `per_row` big blocks, the first of them row `first` of its tensor; `notes`: a line for each `per_slice` rows
// (an expert). What it gives, each left out when null: `out`, the bytes of the file; `coarse` and `ranks`, the scales alone, where
// replay.cu starts; `sums`, what the rounding costs (judge.cu), heard through `heard` and `mean`, laid out as the notes.
extern "C" __global__ void round_rows(const stored * __restrict__ w, const float * __restrict__ notes, u8 * __restrict__ out,
        float * __restrict__ coarse, signed char * __restrict__ ranks, double * __restrict__ sums, const float * __restrict__ heard,
        const float * __restrict__ mean, i64 blocks, i64 per_row, i64 per_slice, i64 first) {
    __shared__ float scale[GROUP * K], minimum[GROUP * K], sum[GROUP * K];
    __shared__ u8 ls[GROUP * K], lm[GROUP * K], l[GROUP * 256];
    __shared__ Big big[GROUP];
    __shared__ double cost[GROUP * K * 4];
    const int j = threadIdx.x % K, g = threadIdx.x / K, z = g * K + j;
    const i64 b = (i64)blockIdx.x * GROUP + g, row = b / per_row;
    const i64 heard_at = ((first + row) / per_slice * per_row + b % per_row) * 256 + j * N;
    const bool mine = b < blocks;
    float x[N], y[N], q[N];
    Found found;
    if (mine) {
        #pragma unroll
        for (int i = 0; i < N; i++) {
            x[i] = weight(w, b * 256 + j * N + i);
#if NOTED
            q[i] = notes[heard_at + i];
#endif
        }
        float energy = 0;
#if NOTED && TYPE != 14
        for (int i = 0; i < 256; i++) {
            const float v = weight(w, b * 256 + i);
            energy += v * v;
        }
        energy = TYPE == 10 ? energy / 256 : 2 * energy / 256;
#endif
        search(x, q, energy, found);
        scale[z] = found.scale;
        minimum[z] = found.minimum;
        sum[z] = found.sum;
    }
    __syncthreads();
    if (mine && j == 0) round_scales(scale + g * K, minimum + g * K, sum + g * K, ls + g * K, lm + g * K, big[g]);
    __syncthreads();
    if (mine) {
        encode(x, found, big[g], ls[z], ASYMMETRIC ? lm[z] : 0, l + g * 256 + j * N, y);
        if (sums) judge<N>(x, y, heard ? heard + heard_at : 0, mean ? mean + heard_at : 0, cost + z * 4);
        if (ranks) {
            ranks[b * 2 * K + j] = TYPE == 11 || TYPE == 23 ? ls[z] - 32 : (signed char)ls[z];
            ranks[b * 2 * K + K + j] = ASYMMETRIC ? (signed char)lm[z] : 0;
            if (j < 2) coarse[b * 2 + j] = j ? big[g].m : from_half(big[g].hd);
        }
    }
    __syncthreads();
    if (mine && out) pack(out + b * BYTES, l + g * 256, ls + g * K, lm + g * K, big[g].hd, big[g].hm, j);
    if (mine && sums && j < 4) {
        double all = 0;
        for (int i = 0; i < K; i++) all += cost[(g * K + i) * 4 + j];
        sums[b * 4 + j] = all;
    }
}
