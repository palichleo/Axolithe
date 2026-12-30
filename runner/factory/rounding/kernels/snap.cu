// Rounding to the types of lattice.cu, each group compared to every point of the table: for a scale s and what each column weighs, w,
// Σ w (|x| − s g)² = Σ w x² − 2 s Σ w |x| g + s² Σ w g², two sums a point that serve all the scales. ((c) the Axolithe authors; the types and
// their bytes are ggml's.)
//
// 1. Each small block finds what it loses at SCANNED scales. 2. From these curves, the scale of the big block that suits them all
// best. 3. TURNS times: the points are found again at the scales the block can hold, and its scale is set again on them, by least squares, but the last time.
enum { BIG = EVEN ? 2 : 4, SCANNED = 24, TURNS = 3, NEAR = 3 };
// The scales that are scanned, as the largest value of the table over the mean size of the weights.
#define LOWEST 1.1f
#define WIDEST 4.5f

// What a group loses at `count` scales, less Σ w x²: `cost` with the signs of the weights, `odd` with one of them changed, the one that costs
// least; and the points.
template <int count> HERE void closest(const float * grid, const float * size, const float * w, const float * scale, float * cost, float * odd, int * at, int * at_odd) {
    float wx[N];
    #pragma unroll
    for (int i = 0; i < N; i++) wx[i] = w[i] * size[i];
    #pragma unroll
    for (int k = 0; k < count; k++) {
        cost[k] = odd[k] = 3.402823466e+38f;
        at[k] = at_odd[k] = 0;
    }
    for (int g = 0; g < POINTS; g++) {
        float a = 0, b = 0, flip = 3.402823466e+38f;
        #pragma unroll
        for (int i = 0; i < N; i++) {
            const float v = grid[g * N + i], bv = wx[i] * v;
            a += w[i] * v * v;
            b += bv;
            if (EVEN) flip = fminf(flip, bv);
        }
        #pragma unroll
        for (int k = 0; k < count; k++) {
            const float c = scale[k] * (scale[k] * a - 2 * b);
            if (c < cost[k]) {
                cost[k] = c;
                at[k] = g;
            }
            if (EVEN) {
                const float o = c + 4 * scale[k] * flip;
                if (o < odd[k]) {
                    odd[k] = o;
                    at_odd[k] = g;
                }
            }
        }
    }
}

// What a small block loses at the scale s, read on its curve: `base` the first scale it was scanned at.
HERE float read(const float * curve, float base, float s) {
    const float step = logf(WIDEST / LOWEST) / (SCANNED - 1), at = logf(s / base) / step;
    if (at <= 0) return curve[0] * (1 - at * step);
    if (at >= SCANNED - 1) return curve[SCANNED - 1] * expf(2 * step * (at - (SCANNED - 1)));
    const int k = (int)at;
    return curve[k] + (at - k) * (curve[k + 1] - curve[k]);
}

// As in wide.cu. `grid`: the table [POINTS, N].
extern "C" __global__ void round_rows(const stored * __restrict__ w, const float * __restrict__ notes, const float * __restrict__ grid, u8 * __restrict__ out,
        float * __restrict__ coarse, signed char * __restrict__ ranks, double * __restrict__ sums, const float * __restrict__ heard,
        const float * __restrict__ mean, i64 blocks, i64 per_row, i64 per_slice, i64 first) {
    __shared__ float costs[BIG * G * SCANNED * (1 + EVEN)], curves[BIG * K * SCANNED], base[BIG * K], best_s[BIG * K], tried[BIG * G], top[BIG * G], low[BIG * G], d[BIG];
    __shared__ u16 at[BIG * G], hd[BIG];
    __shared__ u8 minus[BIG * G], ls[BIG * K];
    __shared__ double judged[BIG * G * 4];
    const int t = threadIdx.x, z = t % G, g = t / G, j = z / P, p = z % P, small = g * K + j;
    const i64 b = (i64)blockIdx.x * BIG + g, row = b / per_row, heard_at = ((first + row) / per_slice * per_row + b % per_row) * 256 + z * N;
    const bool mine = b < blocks;
    float x[N], size[N], q[N], own = 0;
    int negative = 0;
    if (mine) {
        // (A column nothing was heard in still counts, for next to nothing: its weights stay what they are.)
        float sum = 0;
#if NOTED
        for (int i = 0; i < 256; i++) sum += notes[heard_at - z * N + i];
#endif
        const float every = sum > 0 ? 256 / sum : 0.f;
        #pragma unroll
        for (int i = 0; i < N; i++) {
            x[i] = weight(w, b * 256 + z * N + i);
            size[i] = fabsf(x[i]);
            negative |= (x[i] < 0) << i;
#if NOTED
            q[i] = every ? notes[heard_at + i] * every + 1e-6f : 1.f;
#else
            q[i] = 1.f;
#endif
            own += q[i] * size[i] * size[i];
        }
        top[t] = own;
        low[t] = 0;
        #pragma unroll
        for (int i = 0; i < N; i++) low[t] += q[i];
    }
    const int parity = __popc(negative) & 1;
    __syncthreads();
    if (mine && p == 0) {
        float square = 0, all = 0;
        for (int i = 0; i < P; i++) {
            square += top[t + i];
            all += low[t + i];
        }
        base[small] = sqrtf(square / all) * (LOWEST / LARGEST);
    }
    __syncthreads();

    // 1.
    if (mine && base[small] > 0) {
        float scale[SCANNED], cost[SCANNED], odd[SCANNED];
        int ignored[SCANNED], too[SCANNED];
        const float ratio = expf(logf(WIDEST / LOWEST) / (SCANNED - 1));
        scale[0] = base[small];
        for (int k = 1; k < SCANNED; k++) scale[k] = scale[k - 1] * ratio;
        closest<SCANNED>(grid, size, q, scale, cost, odd, ignored, too);
        for (int k = 0; k < SCANNED; k++) {
            costs[t * SCANNED + k] = own + (EVEN && parity ? odd[k] : cost[k]);
            if (EVEN) costs[(BIG * G + t) * SCANNED + k] = own + (parity ? cost[k] : odd[k]);
        }
    }
    __syncthreads();
    if (mine)
        for (int i = z; i < K * SCANNED; i += G) {
            const int block = i / SCANNED, k = i % SCANNED;
            const float * even = costs + ((g * K + block) * P) * SCANNED + k, * odd = even + BIG * G * SCANNED;
            float sum = 0;
            if (base[g * K + block] > 0)
                for (int n = 0; n < P; n += 1 + EVEN)
                    sum += EVEN ? fminf(even[n * SCANNED] + even[(n + 1) * SCANNED], odd[n * SCANNED] + odd[(n + 1) * SCANNED]) : even[n * SCANNED];
            curves[(g * K + block) * SCANNED + k] = sum;
        }
    __syncthreads();
    if (mine && p == 0) {
        const float * curve = curves + small * SCANNED;
        int k = 0;
        for (int i = 1; i < SCANNED; i++) k = curve[i] < curve[k] ? i : k;
        best_s[small] = base[small] * expf(k * logf(WIDEST / LOWEST) / (SCANNED - 1));
    }
    __syncthreads();

    // 2. (The largest scale takes a rank from the highest to the middle one.)
    if (mine) {
        float most = 0, cost = 0;
        for (int i = 0; i < K; i++) most = fmaxf(most, best_s[g * K + i]);
        const float one = most / STEP / (2 * HIGHEST + 3) * expf(z * logf(2.4f) / (G - 1));
        for (int i = 0; i < K; i++) {
            const float b0 = base[g * K + i];
            if (!(b0 > 0)) continue;
            const float r = (best_s[g * K + i] / (one * STEP) - 1) / 2;
            const int l = clamp((int)floorf(r), 0, HIGHEST), m = l < HIGHEST ? l + 1 : l;
            const float * curve = curves + (g * K + i) * SCANNED;
            cost += fminf(read(curve, b0, scale_at(one, l)), read(curve, b0, scale_at(one, m)));
        }
        tried[t] = cost;
        top[t] = one;
    }
    __syncthreads();
    if (mine && z == 0) {
        int kept = 0;
        for (int i = 1; i < G; i++) kept = tried[t + i] < tried[t + kept] ? i : kept;
        d[g] = top[t + kept];
        hd[g] = to_half(d[g]);
        d[g] = from_half(hd[g]);
    }
    __syncthreads();
    if (mine && p == 0) ls[small] = d[g] > 0 ? clamp((int)rintf((best_s[small] / (d[g] * STEP) - 1) / 2), 0, HIGHEST) : 0;
    __syncthreads();

    // 3. (Where the scales alone are wanted, carry.cu goes on from there: once is enough.)
    const int turns = coarse ? 1 : TURNS;
    for (int turn = 0; turn < turns; turn++) {
        float scale[NEAR], cost[NEAR], odd[NEAR];
        int found[NEAR], found_odd[NEAR];
        const int l0 = mine ? clamp(ls[small] - NEAR / 2, 0, HIGHEST + 1 - NEAR) : 0;
        if (mine) {
            #pragma unroll
            for (int k = 0; k < NEAR; k++) scale[k] = scale_at(d[g], l0 + k);
            closest<NEAR>(grid, size, q, scale, cost, odd, found, found_odd);
            #pragma unroll
            for (int k = 0; k < NEAR; k++) {
                costs[t * SCANNED + k] = EVEN && parity ? odd[k] : cost[k];
                if (EVEN) costs[(BIG * G + t) * SCANNED + k] = parity ? cost[k] : odd[k];
            }
        }
        __syncthreads();
        if (mine && p == 0) {
            float best = 3.402823466e+38f;
            int kept = 0;
            for (int k = 0; k < NEAR; k++) {
                const float * even = costs + t * SCANNED + k, * other = even + BIG * G * SCANNED;
                float sum = 0;
                for (int n = 0; n < P; n += 1 + EVEN)
                    sum += EVEN ? fminf(even[n * SCANNED] + even[(n + 1) * SCANNED], other[n * SCANNED] + other[(n + 1) * SCANNED]) : even[n * SCANNED];
                if (sum < best) {
                    best = sum;
                    kept = k;
                }
            }
            ls[small] = l0 + kept;
        }
        __syncthreads();
        if (mine) {
            const int k = ls[small] - l0;
            bool changed = false;
            if (EVEN) {
                // Of the two groups of eight weights, both keep their signs, or both change one: they end up even.
                const int two = (t & ~1) * SCANNED + k, far = BIG * G * SCANNED;
                const bool ends_odd = costs[two + far] + costs[two + SCANNED + far] < costs[two] + costs[two + SCANNED];
                changed = ends_odd != (parity == 1);
            }
            const float * point = grid + (changed ? found_odd[k] : found[k]) * N;
            int signs = negative;
            if (changed) {
                int least = 0;
                for (int i = 1; i < N; i++) least = q[i] * size[i] * point[i] < q[least] * size[least] * point[least] ? i : least;
                signs ^= 1 << least;
            }
            at[t] = changed ? found_odd[k] : found[k];
            minus[t] = signs;
            float xy = 0, yy = 0;
            #pragma unroll
            for (int i = 0; i < N; i++) {
                const float y = ((signs >> i) & 1 ? -point[i] : point[i]) * STEP * (2 * ls[small] + 1);
                xy += q[i] * x[i] * y;
                yy += q[i] * y * y;
            }
            top[t] = xy;
            low[t] = yy;
        }
        __syncthreads();
        if (mine && z == 0 && (coarse || turn < turns - 1)) {
            float xy = 0, yy = 0;
            for (int i = 0; i < G; i++) {
                xy += top[t + i];
                yy += low[t + i];
            }
            hd[g] = yy > 0 && xy > 0 ? to_half(xy / yy) : 0;
            d[g] = from_half(hd[g]);
        }
        __syncthreads();
    }
    if (mine && ranks) {
        if (p == 0) {
            ranks[b * 2 * K + j] = ls[small];
            ranks[b * 2 * K + K + j] = 0;
        }
        if (z < 2) coarse[b * 2 + z] = z ? 0.f : d[g];
    }
    if (mine && out) pack(out + b * BYTES, at + g * G, minus + g * G, ls + g * K, hd[g], z);
    if (mine && sums) {
        float y[N];
        const float s = scale_at(d[g], ls[small]);
        #pragma unroll
        for (int i = 0; i < N; i++) y[i] = ((minus[t] >> i) & 1 ? -s : s) * grid[at[t] * N + i];
        judge<N>(x, y, heard ? heard + heard_at : 0, mean ? mean + heard_at : 0, judged + t * 4);
    }
    __syncthreads();
    if (mine && sums && z < 4) {
        double all = 0;
        for (int i = 0; i < G; i++) all += judged[(g * G + i) * 4 + z];
        sums[b * 4 + z] = all;
    }
}
