// What the bytes of a type say, the way back of all the roundings (ggml-quants.c, dequantize_row_*): `eight` weights of a block at a time.
// `least`: with what the block takes away from its weights, or adds to them, for the types that have it.
#if TYPE == 18 || TYPE == 21 || TYPE == 22
#define ON_GRID 1
#else
#define ON_GRID 0
#endif
#if TYPE == 2 || TYPE == 3 || TYPE == 6 || TYPE == 7 || TYPE == 8 || TYPE == 20
enum { BLOCK = 32 };
#else
enum { BLOCK = 256 };
#endif
#if TYPE == 8
enum { SIZE = 34 };
#elif TYPE == 2 || TYPE == 20
enum { SIZE = 18 };
#elif TYPE == 3
enum { SIZE = 20 };
#elif TYPE == 6
enum { SIZE = 22 };
#elif TYPE == 7
enum { SIZE = 24 };
#elif TYPE == 10
enum { SIZE = 84 };
#elif TYPE == 11 || TYPE == 21
enum { SIZE = 110 };
#elif TYPE == 12
enum { SIZE = 144 };
#elif TYPE == 13
enum { SIZE = 176 };
#elif TYPE == 14
enum { SIZE = 210 };
#elif TYPE == 18
enum { SIZE = 98 };
#elif TYPE == 22
enum { SIZE = 82 };
#elif TYPE == 23
enum { SIZE = 136 };
#endif

HERE float half_at(const u8 * o) { return from_half(o[0] | (o[1] << 8)); }

#if TYPE == 20 || TYPE == 23
__constant__ signed char TABLE[16] = {-127, -104, -83, -65, -49, -35, -22, -10, 1, 13, 25, 38, 53, 69, 89, 113};
#endif

// The sizes a weight of a point may have, by rank: `table` says them three bits each, the first weight of the group in the lowest (reading.py).
#if TYPE == 18
HERE int size_of(int rank) { return rank == 7 ? 62 : 8 * rank + 4; }
#elif TYPE == 21
HERE int size_of(int rank) { return 2 * rank + 1; }
#elif TYPE == 22
HERE int size_of(int rank) { return rank == 0 ? 8 : rank == 1 ? 25 : 43; }
#endif

HERE void eight(const u8 * o, int g, const u32 * table, bool least, float * w) {
#if TYPE == 8
    const float d = half_at(o);
    for (int i = 0; i < 8; i++) w[i] = (signed char)o[2 + 8 * g + i] * d;
#elif TYPE == 2 || TYPE == 3 || TYPE == 6 || TYPE == 7 || TYPE == 20
    const float d = half_at(o);
    const float m = (TYPE == 3 || TYPE == 7) && least ? half_at(o + 2) : 0.f;
    const int first = TYPE == 2 || TYPE == 20 ? 2 : TYPE == 3 ? 4 : TYPE == 6 ? 6 : 8;
    for (int i = 0; i < 8; i++) {
        const int at = 8 * g + i, both = o[first + (at & 15)], q = at < 16 ? both & 15 : both >> 4;
#if TYPE == 20
        w[i] = TABLE[q] * d;
#elif TYPE == 2
        w[i] = (q - 8) * d;
#elif TYPE == 3
        w[i] = q * d + m;
#else
        const int high = (o[first - 4 + g] >> i) & 1;
        w[i] = TYPE == 6 ? ((q | (high << 4)) - 16) * d : (q | (high << 4)) * d + m;
#endif
    }
#elif TYPE == 10
    const u8 both = o[g >> 1];
    const float d = half_at(o + 80) * (both & 15), m = least ? half_at(o + 82) * (both >> 4) : 0.f;
    for (int i = 0; i < 8; i++) {
        const int at = 8 * g + i;
        w[i] = ((o[16 + (at >> 7) * 32 + (at & 31)] >> (2 * ((at & 127) >> 5))) & 3) * d - m;
    }
#elif TYPE == 11
    const int k = g >> 1, low = k < 8 ? o[96 + k] & 15 : o[88 + k] >> 4, high = (o[104 + (k & 3)] >> (2 * (k >> 2))) & 3;
    const float d = half_at(o + 108) * ((low | (high << 4)) - 32);
    for (int i = 0; i < 8; i++) {
        const int at = 8 * g + i, two = (o[32 + (at >> 7) * 32 + (at & 31)] >> (2 * ((at & 127) >> 5))) & 3, one = (o[at & 31] >> (at >> 5)) & 1;
        w[i] = ((two | (one << 2)) - 4) * d;
    }
#elif TYPE == 12 || TYPE == 13
    const int k = g >> 2;
    const int l = k < 4 ? o[4 + k] & 63 : (o[8 + k] & 15) | ((o[k] >> 6) << 4), s = k < 4 ? o[8 + k] & 63 : (o[8 + k] >> 4) | ((o[4 + k] >> 6) << 4);
    const float d = half_at(o) * l, m = least ? half_at(o + 2) * s : 0.f;
    for (int i = 0; i < 8; i++) {
        const int at = 8 * g + i, both = o[(TYPE == 13 ? 48 : 16) + (at >> 6) * 32 + (at & 31)], q = (at & 63) < 32 ? both & 15 : both >> 4;
        w[i] = (TYPE == 13 ? q | (((o[16 + (at & 31)] >> (at >> 5)) & 1) << 4) : q) * d - m;
    }
#elif TYPE == 14
    const float d = half_at(o + 208) * (signed char)o[192 + (g >> 1)];
    for (int i = 0; i < 8; i++) {
        const int at = 8 * g + i, both = o[(at >> 7) * 64 + (at & 63)], low = (at & 127) < 64 ? both & 15 : both >> 4;
        w[i] = ((low | (((o[128 + (at >> 7) * 32 + (at & 31)] >> (2 * ((at & 127) >> 5))) & 3) << 4)) - 32) * d;
    }
#elif TYPE == 23
    const int k = g >> 2, low = (o[4 + (k >> 1)] >> (4 * (k & 1))) & 15, high = ((o[2] | (o[3] << 8)) >> (2 * k)) & 3;
    const float d = half_at(o) * ((low | (high << 4)) - 32);
    for (int i = 0; i < 8; i++) {
        const int at = 8 * g + i, both = o[8 + k * 16 + (at & 15)];
        w[i] = TABLE[(at & 31) < 16 ? both & 15 : both >> 4] * d;
    }
#elif TYPE == 22
    const int at = o[2 + g] | (((o[66 + (g >> 2)] >> (2 * (g & 3))) & 3) << 8), rank = (o[74 + (g >> 2)] >> (4 * ((g >> 1) & 1))) & 15;
    const float d = half_at(o) * 0.125f * (2 * rank + 1);
    const u32 point = table[at], minus = o[34 + g];
    for (int i = 0; i < 8; i++) w[i] = size_of((point >> (3 * i)) & 7) * ((minus >> i) & 1 ? -d : d);
#else
    // (Two groups of four.)
#if TYPE == 21
    const int rank = (o[106 + (g >> 3)] >> (4 * ((g >> 2) & 1))) & 15, minus = o[74 + g];
    const float d = half_at(o) * (2 * rank + 1);
#else
    const u8 * at_ = o + 66 + 4 * (g >> 2);
    const u32 all = at_[0] | ((u32)at_[1] << 8) | ((u32)at_[2] << 16) | ((u32)at_[3] << 24);
    const int seven = (all >> (7 * (g & 3))) & 127, minus = seven | ((__popc(seven) & 1) << 7);
    const float d = half_at(o) * 0.25f * (2 * (all >> 28) + 1);
#endif
    for (int half = 0; half < 2; half++) {
        int at = o[2 + 2 * g + half];
#if TYPE == 21
        at |= ((o[66 + (g >> 2)] >> (2 * (g & 3) + half)) & 1) << 8;
#endif
        const u32 point = table[at];
        for (int i = 0; i < 4; i++) w[4 * half + i] = size_of((point >> (3 * i)) & 7) * ((minus >> (4 * half + i)) & 1 ? -d : d);
    }
#endif
}

// The weights: a thread for eight of them.
extern "C" __global__ void numbers(const u8 * __restrict__ bytes, const u32 * __restrict__ table, float * __restrict__ out, i64 blocks) {
    const i64 t = (i64)blockIdx.x * blockDim.x + threadIdx.x;
    enum { G = BLOCK / 8 };
    if (t >= blocks * G) return;
    eight(bytes + t / G * SIZE, t % G, table, true, out + 8 * t);
}

// How the loss follows the logarithm of the scale of each block, and of what it takes away, from what its weights would be told: a thread a block.
extern "C" __global__ void pulls(const u8 * __restrict__ bytes, const u32 * __restrict__ table, const float * __restrict__ told, float * __restrict__ out, i64 blocks) {
    const i64 b = (i64)blockIdx.x * blockDim.x + threadIdx.x;
    if (b >= blocks) return;
    float w[8], all = 0;
#if PARTS == 2
    float most = 0;
#endif
    told += b * BLOCK;
    for (int g = 0; g < BLOCK / 8; g++) {
#if PARTS == 2
        eight(bytes + b * SIZE, g, table, false, w);
        for (int i = 0; i < 8; i++) most += told[8 * g + i] * w[i];
#endif
        eight(bytes + b * SIZE, g, table, true, w);
        for (int i = 0; i < 8; i++) all += told[8 * g + i] * w[i];
    }
#if PARTS == 2
    out[2 * b] += most;
    out[2 * b + 1] += all - most;
#else
    out[b] += all;
#endif
}
