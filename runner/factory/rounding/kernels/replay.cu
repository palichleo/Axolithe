// Rounding with the error carried on, by replay (runner/factory/rounding/replay.py): for each small block of weights, try several
// scales its type can hold, play for each the rounding of the block to its end, every error passed on to the weights that
// follow, and keep the best. A row a team of TEAM threads, a try a thread: rows do not depend on one another. A slice of 256
// columns a call; what the slices before pass on to it is already in `aim`. ((c) the Axolithe authors; the types and their bytes are ggml's.)
#define ASYMMETRIC (TYPE == 10 || TYPE == 12 || TYPE == 13)
#if ASYMMETRIC
enum { HIGHEST = TYPE == 10 ? 15 : 63, WIDE = 15, NEAR = 9 };
#else
enum { HIGHEST = TYPE == 14 ? 127 : 31, WIDE = TYPE == 14 ? 5 : 10, NEAR = 5 };
#endif
enum { ROWS = 8 };
#define ENDLESS 3.402823466e+38f

// The try `c` of a round (0: wide; 1: near; 2: the one that is kept) around the ranks (l0, m0) of a scale and its minimum.
HERE void attempt(int round, int c, int l0, int m0, int & l, int & m) {
    m = m0;
    l = l0;
    if (round == 2) return;
#if ASYMMETRIC
    if (round == 0) {
        l += (c / 3 - 2) * 3;
        m += (c % 3 - 1) * 4;
    } else {
        l += c / 3 - 1;
        m += (c % 3 - 1) * 2;
    }
    l = clamp(l, 0, HIGHEST);
    m = clamp(m, 0, HIGHEST);
#else
    if (round == 0) l = (c < 5 ? l : -l) + (c % 5 - 2) * 3;
    else l += c - 2;
    l = clamp(l, -HIGHEST - 1, HIGHEST);
#endif
}

// The level nearest to v: its rank, and its value.
HERE float nearest_level(float v, int & rank) {
#if TYPE == 23
    int i = v > MIDDLE[7] ? 8 : 0;
    i += v > MIDDLE[i + 3] ? 4 : 0;
    i += v > MIDDLE[i + 1] ? 2 : 0;
    i += v > MIDDLE[i] ? 1 : 0;
    rank = i;
    return LEVEL[i];
#else
    const float low = ASYMMETRIC ? 0.f : (float)-TOP, high = ASYMMETRIC ? (float)TOP : (float)(TOP - 1);
    float c = rintf(v);
    c = c < low ? low : c > high ? high : c;
    rank = (int)(c - low);
    return c;
#endif
}

// `aim`: what to round, errors passed on included [rows, 256]; `w`: the true weights [rows, columns]; `follow`: how an error in a
// column is made up for by the next ones, an upper triangle with ones on its diagonal, one for each expert [experts, columns,
// columns]; `left`: what each column still changes once they did [experts, columns]. `coarse`: the two scales of the slice
// [rows, 2]; `ranks`: those of its small blocks, where to start, given back as chosen [rows, 2 K]; `error`: rounded less true
// [rows, columns]; `codes`: the rank of the level of each weight [rows, columns].
extern "C" __global__ void replay(const float * __restrict__ aim, const float * __restrict__ w, const float * __restrict__ follow, const float * __restrict__ left,
        const float * __restrict__ coarse, signed char * __restrict__ ranks, float * __restrict__ error, u8 * __restrict__ codes, i64 rows, i64 columns, i64 slice, i64 per_expert) {
    __shared__ float target[ROWS * 256], passed[ROWS * N], costs[ROWS * TEAM];
    __shared__ short who[ROWS * TEAM];
    __shared__ int best_l[ROWS], best_m[ROWS];
    const int t = threadIdx.x % TEAM, g = threadIdx.x / TEAM;
    const i64 row = (i64)blockIdx.x * ROWS + g;
    const bool mine = row < rows;
    const i64 expert = mine ? row / per_expert : 0;
    const float * a = follow + expert * columns * columns + slice * columns + slice;
    const float * v = left + expert * columns + slice, * own = w + (mine ? row : 0) * columns + slice;
    const float d = mine ? coarse[2 * row] : 0.f, dm = mine ? coarse[2 * row + 1] : 0.f;
    signed char * r = ranks + row * 2 * K;
    if (mine)
        for (int i = t; i < 256; i += TEAM) target[g * 256 + i] = aim[row * 256 + i];
    for (int q = 0; q < K; q++) {
        const int b = q * N;
        if (mine && t == 0) {
            best_l[g] = r[q];
            best_m[g] = r[K + q];
        }
        __syncthreads();
        for (int round = 0; round < 3; round++) {
            float best = ENDLESS;
            int kept = 0;
            const int tries = round == 0 ? WIDE : round == 1 ? NEAR : 1;
            if (mine)
                for (int c = round == 2 ? 0 : t; c < tries; c += TEAM) {
                    int l, m;
                    attempt(round, c, best_l[g], best_m[g], l, m);
                    const float scale = l * d, low = -(m * dm), inverse = scale != 0 ? 1 / scale : 0.f;
                    float y[N], cost = 0;
                    #pragma unroll
                    for (int i = 0; i < N; i++) y[i] = target[g * 256 + b + i];
                    #pragma unroll
                    for (int j = 0; j < N; j++) {
                        int rank;
                        const float z = nearest_level((y[j] - low) * inverse, rank) * scale + low, e = z - y[j], whole = z - own[b + j];
                        cost += v[b + j] * e * e;
                        if (round == 2 && t == 0) {
                            passed[g * N + j] = whole;
                            error[row * columns + slice + b + j] = whole;
                            codes[row * columns + slice + b + j] = rank;
                        }
                        const float * next = a + (i64)(b + j) * columns + b;
                        #pragma unroll
                        for (int i = j + 1; i < N; i++) y[i] -= whole * next[i];
                    }
                    if (cost < best) {
                        best = cost;
                        kept = c;
                    }
                }
            if (round < 2) {
                costs[g * TEAM + t] = best;
                who[g * TEAM + t] = kept;
            }
            __syncthreads();
            if (round < 2 && mine && t == 0) {
                for (int i = 1; i < TEAM; i++) {
                    const float cost = costs[g * TEAM + i];
                    if (cost < best || (cost == best && who[g * TEAM + i] < kept)) {
                        best = cost;
                        kept = who[g * TEAM + i];
                    }
                }
                int l, m;
                attempt(round, kept, best_l[g], best_m[g], l, m);
                best_l[g] = l;
                best_m[g] = m;
            }
            __syncthreads();
        }
        if (mine) {
            for (int i = b + N + t; i < 256; i += TEAM) {
                float s = 0;
                for (int j = 0; j < N; j++) s += passed[g * N + j] * a[(i64)(b + j) * columns + i];
                target[g * 256 + i] -= s;
            }
            if (t == 0) {
                r[q] = best_l[g];
                r[K + q] = best_m[g];
            }
        }
        __syncthreads();
    }
}

// The bytes of the type, from the codes and the ranks that were kept: `codes` [rows, columns], `coarse` [slices, rows, 2],
// `ranks` [slices, rows, 2 K].
extern "C" __global__ void packed(const u8 * __restrict__ codes, const float * __restrict__ coarse, const signed char * __restrict__ ranks, u8 * __restrict__ out, i64 rows, i64 columns) {
    const i64 block = blockIdx.x, row = block / (columns / 256), slice = block % (columns / 256);
    if (row >= rows) return;
    const signed char * r = ranks + (slice * rows + row) * 2 * K;
    u8 l[256], ls[K], lm[K];
    for (int i = 0; i < 256; i++) l[i] = codes[row * columns + slice * 256 + i];
    for (int i = 0; i < K; i++) {
        ls[i] = TYPE == 11 || TYPE == 23 ? r[i] + 32 : (u8)r[i];
        lm[i] = r[K + i];
    }
    pack(out + block * BYTES, l, ls, lm, to_half(coarse[(slice * rows + row) * 2]), to_half(coarse[(slice * rows + row) * 2 + 1]), threadIdx.x);
}
