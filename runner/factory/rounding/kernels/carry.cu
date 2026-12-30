// Rounding with the error carried on, for the types of lattice.cu: as replay.cu, but what is chosen at once is a group of weights. Each small
// block is played to its end at TEAM scales its type can hold, a try a thread, and the best is kept. ((c) the Axolithe authors; the types and
// their bytes are ggml's.)
//
// In a group, the errors of its weights make up for one another. With F the part of `follow` between its columns, v that of `left`, and r
// what the row asks of them (its true weights through F, less what the groups before pass on), a group z costs Σ v (z F − r)²
// = z M zᵀ − 2 z·m + …, where M = F diag(v) Fᵀ and m = F (v r). Every point of the table is tried, with the signs of what would cost nothing;
// and one of them is changed when it costs less, or when there must be an even number.
enum { ROWS = 8 };
#define ENDLESS 3.402823466e+38f

// The best point of a group, and the weight whose sign changes (none: N).
struct Point {
    float cost;
    int at, changed;
};

// What a group asks: `h` and `m` for sizes in units of the table, `negative` the signs.
struct Group {
    float h[N * N], m[N];
    int negative;
};

// `f`: the row of `follow` of the first column of the group, from that column on; `y`: the true weights less what is passed on.
HERE void ask(const float * f, i64 columns, const float * v, const float * own, const float * y, float s, Group & o) {
    float F[N * N], r[N], sign[N];
    #pragma unroll
    for (int i = 0; i < N; i++)
        #pragma unroll
        for (int j = 0; j < N; j++) F[i * N + j] = j > i ? f[i * columns + j] : (float)(i == j);
    #pragma unroll
    for (int j = 0; j < N; j++) {
        r[j] = y[j];
        #pragma unroll
        for (int i = 0; i < j; i++) r[j] += own[i] * F[i * N + j];
    }
    float free[N];
    o.negative = 0;
    #pragma unroll
    for (int j = 0; j < N; j++) {
        free[j] = r[j];
        #pragma unroll
        for (int i = 0; i < j; i++) free[j] -= free[i] * F[i * N + j];
        o.negative |= (free[j] < 0) << j;
        sign[j] = free[j] < 0 ? -s : s;
    }
    #pragma unroll
    for (int i = 0; i < N; i++) {
        float m = 0;
        #pragma unroll
        for (int j = i; j < N; j++) m += F[i * N + j] * v[j] * r[j];
        o.m[i] = m * sign[i];
        #pragma unroll
        for (int j = i; j < N; j++) {
            float h = 0;
            #pragma unroll
            for (int k = j; k < N; k++) h += F[i * N + k] * v[k] * F[j * N + k];
            o.h[i * N + j] = o.h[j * N + i] = h * sign[i] * sign[j];
        }
    }
}

// What the sizes `x` cost with these signs; `least`, what is added when the sign of the weight `which` changes, the best to change.
HERE float price(const float * x, const Group & o, float & least, int & which) {
    float cost = 0;
    least = ENDLESS;
    which = 0;
    #pragma unroll
    for (int i = 0; i < N; i++) {
        float p = -o.m[i];
        #pragma unroll
        for (int j = 0; j < N; j++) p += o.h[i * N + j] * x[j];
        cost += x[i] * (p - o.m[i]);
        const float change = -4 * x[i] * (p - x[i] * o.h[i * N + i]);
        if (change < least) {
            least = change;
            which = i;
        }
    }
    return cost;
}

// The best points: with these signs, and with one changed.
HERE void closest(const float * grid, const Group & o, Point & same, Point & other) {
    same.cost = other.cost = ENDLESS;
    same.at = other.at = other.changed = 0;
    same.changed = N;
#if EVEN
    for (int g = 0; g < POINTS; g++) {
        float x[N], least;
        int which;
        #pragma unroll
        for (int i = 0; i < N; i++) x[i] = grid[g * N + i];
        const float cost = price(x, o, least, which);
        if (cost < same.cost) {
            same.cost = cost;
            same.at = g;
        }
        if (cost + least < other.cost) {
            other.cost = cost + least;
            other.at = g;
            other.changed = which;
        }
    }
#else
    // (`h` is its own mirror: each pair of weights once. Where no sign has to change, trying it at the best point alone loses nothing: 1 part
    // in 10,000 of the error, for half the time.)
    float twice[N * N], x[N], least;
    #pragma unroll
    for (int i = 0; i < N; i++)
        #pragma unroll
        for (int j = i; j < N; j++) twice[i * N + j] = j > i ? 2 * o.h[i * N + j] : o.h[i * N + j];
    for (int g = 0; g < POINTS; g++) {
        float cost = 0;
        #pragma unroll
        for (int i = 0; i < N; i++) x[i] = grid[g * N + i];
        #pragma unroll
        for (int i = 0; i < N; i++) {
            float p = -2 * o.m[i];
            #pragma unroll
            for (int j = i; j < N; j++) p += twice[i * N + j] * x[j];
            cost += x[i] * p;
        }
        if (cost < same.cost) {
            same.cost = cost;
            same.at = g;
        }
    }
    #pragma unroll
    for (int i = 0; i < N; i++) x[i] = grid[same.at * N + i];
    other.cost = price(x, o, least, other.changed);
    other.cost += least;
    other.at = same.at;
#endif
}

// What a point leaves: `whole`, written less true; the errors go on to the columns of `y` after the group, up to `stop`. Gives its cost.
HERE float leave(const float * grid, const Point & o, int negative, const float * f, i64 columns, const float * v, const float * own, float * y, int stop, float s,
        float * whole, int & signs) {
    signs = o.changed < N ? negative ^ (1 << o.changed) : negative;
    float cost = 0;
    #pragma unroll
    for (int i = 0; i < N; i++) {
        const float z = ((signs >> i) & 1 ? -s : s) * grid[o.at * N + i], e = z - y[i];
        whole[i] = z - own[i];
        cost += v[i] * e * e;
        for (int j = i + 1; j < stop; j++) y[j] -= whole[i] * f[i * columns + j];
    }
    return cost;
}

// As in replay.cu. `grid`: the table [POINTS, N]; `codes`: for each group, its point on two bytes, then its signs.
extern "C" __global__ void replay(const float * __restrict__ aim, const float * __restrict__ w, const float * __restrict__ follow, const float * __restrict__ left,
        const float * __restrict__ coarse, signed char * __restrict__ ranks, float * __restrict__ error, u8 * __restrict__ codes, i64 rows, i64 columns, i64 slice, i64 per_expert,
        const float * __restrict__ grid) {
    enum { SMALL = N * P };
    __shared__ float target[ROWS * 256], passed[ROWS * SMALL], costs[ROWS * TEAM];
    const int t = threadIdx.x % TEAM, g = threadIdx.x / TEAM;
    const i64 row = (i64)blockIdx.x * ROWS + g;
    const bool mine = row < rows;
    const i64 expert = mine ? row / per_expert : 0;
    const float * a = follow + expert * columns * columns + slice * columns + slice;
    const float * v = left + expert * columns + slice, * own = w + (mine ? row : 0) * columns + slice;
    const float d = mine ? coarse[2 * row] : 0.f;
    signed char * r = ranks + row * 2 * K;
    if (mine)
        for (int i = t; i < 256; i += TEAM) target[g * 256 + i] = aim[row * 256 + i];
    __syncthreads();
    for (int q = 0; q < K; q++) {
        const int b = q * SMALL, l = mine ? clamp(r[q] - TEAM / 2, 0, HIGHEST + 1 - TEAM) + t : 0;
        float y[SMALL], whole[SMALL], cost = 0;
        int at[P], signs[P];
        if (mine) {
            const float s = scale_at(d, l);
            for (int i = 0; i < SMALL; i++) y[i] = target[g * 256 + b + i];
            for (int p = 0; p < P; p += 1 + EVEN) {
                const int c = p * N, k = b + c, next = k + N;
                const float * f = a + k * columns + k;
                Group o;
                Point some[2];
                ask(f, columns, v + k, own + k, y + c, s, o);
                closest(grid, o, some[0], some[1]);
                int kept = some[1].cost < some[0].cost;
#if EVEN
                // The second four weights have as many signs changed as makes the eight of them even: both ways, played to their end.
                Point then[2];
                float total[2];
                int negative[2];
                #pragma unroll
                for (int way = 0; way < 2; way++) {
                    float after[2 * N], left_[N];
                    #pragma unroll
                    for (int i = 0; i < 2 * N; i++) after[i] = y[c + i];
                    int minus;
                    total[way] = leave(grid, some[way], o.negative, f, columns, v + k, own + k, after, 2 * N, s, left_, minus);
                    Group second;
                    Point both[2];
                    ask(a + next * columns + next, columns, v + next, own + next, after + N, s, second);
                    closest(grid, second, both[0], both[1]);
                    then[way] = both[(__popc(minus) + __popc(second.negative)) & 1];
                    negative[way] = second.negative;
                    // (Costs of `closest` leave out what asks for nothing: it is told whole.)
                    float unused[N];
                    int also;
                    total[way] += leave(grid, then[way], second.negative, a + next * columns + next, columns, v + next, own + next, after + N, N, s, unused, also);
                }
                kept = total[1] < total[0];
#endif
                cost += leave(grid, some[kept], o.negative, f, columns, v + k, own + k, y + c, SMALL - c, s, whole + c, signs[p]);
                at[p] = some[kept].at;
#if EVEN
                cost += leave(grid, then[kept], negative[kept], a + next * columns + next, columns, v + next, own + next, y + c + N, SMALL - c - N, s, whole + c + N, signs[p + 1]);
                at[p + 1] = then[kept].at;
#endif
            }
            costs[g * TEAM + t] = cost;
        }
        __syncthreads();
        if (mine) {
            int kept = 0;
            for (int i = 1; i < TEAM; i++) kept = costs[g * TEAM + i] < costs[g * TEAM + kept] ? i : kept;
            if (kept == t) {
                r[q] = l;
                for (int i = 0; i < SMALL; i++) {
                    passed[g * SMALL + i] = whole[i];
                    error[row * columns + slice + b + i] = whole[i];
                }
                for (int p = 0; p < P; p++) {
                    u8 * code = codes + row * columns + slice + b + p * N;
                    code[0] = at[p];
                    code[1] = at[p] >> 8;
                    code[2] = signs[p];
                }
            }
        }
        __syncthreads();
        if (mine)
            for (int i = b + SMALL + t; i < 256; i += TEAM) {
                float s = 0;
                for (int j = 0; j < SMALL; j++) s += passed[g * SMALL + j] * a[(i64)(b + j) * columns + i];
                target[g * 256 + i] -= s;
            }
        __syncthreads();
    }
}

// As in replay.cu, called by G threads a block.
extern "C" __global__ void packed(const u8 * __restrict__ codes, const float * __restrict__ coarse, const signed char * __restrict__ ranks, u8 * __restrict__ out, i64 rows, i64 columns) {
    const i64 block = blockIdx.x, row = block / (columns / 256), slice = block % (columns / 256);
    if (row >= rows) return;
    u16 at[G];
    u8 minus[G], ls[K];
    for (int i = 0; i < G; i++) {
        const u8 * code = codes + row * columns + slice * 256 + i * N;
        at[i] = code[0] | (code[1] << 8);
        minus[i] = code[2];
    }
    for (int i = 0; i < K; i++) ls[i] = ranks[(slice * rows + row) * 2 * K + i];
    pack(out + block * BYTES, at, minus, ls, to_half(coarse[(slice * rows + row) * 2]), threadIdx.x);
}
