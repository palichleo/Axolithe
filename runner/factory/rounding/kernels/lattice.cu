// How ggml lays out the types that hold weights by groups: the sizes of N weights are one of the POINTS of a table (gguf-py holds it), their
// signs apart, and a scale for each small block of P groups: STEP · (2 l + 1) times that of the big block, l on 4 bits.
// EVEN: of eight weights, the signs of seven are written, and there is an even number of negative ones.
#define EVEN (TYPE == 18)
#if TYPE == 22
enum { N = 8, P = 2, POINTS = 1024, BYTES = 82 };
#define STEP 0.125f
#define LARGEST 43.f
#elif TYPE == 21
enum { N = 4, P = 8, POINTS = 512, BYTES = 110 };
#define STEP 1.f
#define LARGEST 15.f
#elif TYPE == 18
enum { N = 4, P = 8, POINTS = 256, BYTES = 98 };
#define STEP 0.25f
#define LARGEST 62.f
#endif
// The small blocks of a big one, its groups, and the highest rank of a scale.
enum { K = 256 / (N * P), G = K * P, HIGHEST = 15 };

HERE float scale_at(float d, int l) { return d * STEP * (2 * l + 1); }

// Its bytes: `at` the point of each group, `minus` a bit for each of its weights that is negative, `ls` the ranks of the scales, `hd` the
// scale of the block. Called by G threads, `z` from 0 to G - 1, each writing its part.
HERE void pack(u8 * o, const u16 * at, const u8 * minus, const u8 * ls, u16 hd, int z) {
    if (z == 0) {
        o[0] = hd;
        o[1] = hd >> 8;
    }
    o[2 + z] = at[z];
#if TYPE == 22
    o[34 + z] = minus[z];
    if (z < 8) {
        o[66 + z] = (at[4 * z] >> 8) | ((at[4 * z + 1] >> 8) << 2) | ((at[4 * z + 2] >> 8) << 4) | ((at[4 * z + 3] >> 8) << 6);
        o[74 + z] = ls[2 * z] | (ls[2 * z + 1] << 4);
    }
#elif TYPE == 21
    if (z < 8) {
        int high = 0;
        for (int b = 0; b < 8; b++) high |= (at[8 * z + b] >> 8) << b;
        o[66 + z] = high;
    }
    if (z < 32) o[74 + z] = minus[2 * z] | (minus[2 * z + 1] << 4);
    if (z < 4) o[106 + z] = ls[2 * z] | (ls[2 * z + 1] << 4);
#else
    if (z < 32) {
        const u8 * m = minus + (z / 4) * 8;
        u32 all = (u32)ls[z / 4] << 28;
        for (int b = 0; b < 4; b++) all |= (u32)((m[2 * b] | (m[2 * b + 1] << 4)) & 127) << (7 * b);
        o[66 + z] = all >> (8 * (z & 3));
    }
#endif
}
