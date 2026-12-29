// How ggml lays out a big block of 256 weights: K small blocks of N, codes from 0 to TOP (or around it), in BYTES bytes.
#if TYPE == 10
enum { N = 16, TOP = 3, BYTES = 84 };
#elif TYPE == 11
enum { N = 16, TOP = 4, BYTES = 110 };
#elif TYPE == 12
enum { N = 32, TOP = 15, BYTES = 144 };
#elif TYPE == 13
enum { N = 32, TOP = 31, BYTES = 176 };
#elif TYPE == 14
enum { N = 16, TOP = 32, BYTES = 210 };
#elif TYPE == 23
enum { N = 32, TOP = 0, BYTES = 136 };
#endif
enum { K = 256 / N };

// Its bytes: `l` the codes, `ls` and `lm` the ranks of the small scales and minimums, `hd` and `hm` the two of the block. Called by
// K threads, `j` from 0 to K - 1, each writing its part.
HERE void pack(u8 * o, const u8 * l, const u8 * ls, const u8 * lm, u16 hd, u16 hm, int j) {
#if TYPE == 12 || TYPE == 13
    u8 * codes = o + (TYPE == 13 ? 48 : 16);
    if (!(j & 1))
        for (int i = 0; i < 32; i++) codes[j * 16 + i] = (l[j * 32 + i] & 15) | ((l[j * 32 + 32 + i] & 15) << 4);
#if TYPE == 13
    else
        for (int i = (j >> 1) * 8; i < (j >> 1) * 8 + 8; i++) {
            int high = 0;
            for (int b = 0; b < 8; b++) high |= (l[b * 32 + i] >> 4) << b;
            o[16 + i] = high;
        }
#endif
    if (j == 1) {
        o[0] = hd;
        o[1] = hd >> 8;
        o[2] = hm;
        o[3] = hm >> 8;
        for (int i = 0; i < 4; i++) {
            o[4 + i] = ls[i] | ((ls[i + 4] >> 4) << 6);
            o[8 + i] = lm[i] | ((lm[i + 4] >> 4) << 6);
            o[12 + i] = (ls[i + 4] & 15) | ((lm[i + 4] & 15) << 4);
        }
    }
#elif TYPE == 23
    for (int i = 0; i < 16; i++) o[8 + j * 16 + i] = l[j * 32 + i] | (l[j * 32 + 16 + i] << 4);
    if (j < 4) o[4 + j] = (ls[2 * j] & 15) | ((ls[2 * j + 1] & 15) << 4);
    if (j == 4) {
        int high = 0;
        for (int i = 0; i < 8; i++) high |= (ls[i] >> 4) << (2 * i);
        o[0] = hd;
        o[1] = hd >> 8;
        o[2] = high;
        o[3] = high >> 8;
    }
#else
    const int half = j >> 3, first = (j & 7) * 4;
    const u8 * a = l + half * 128;
    for (int i = first; i < first + 4; i++) {
#if TYPE == 14
        o[half * 64 + i] = (a[i] & 15) | ((a[i + 64] & 15) << 4);
        o[half * 64 + 32 + i] = (a[i + 32] & 15) | ((a[i + 96] & 15) << 4);
        o[128 + half * 32 + i] = (a[i] >> 4) | ((a[i + 32] >> 4) << 2) | ((a[i + 64] >> 4) << 4) | ((a[i + 96] >> 4) << 6);
#else
        o[(TYPE == 11 ? 32 : 16) + half * 32 + i] = (a[i] & 3) | ((a[i + 32] & 3) << 2) | ((a[i + 64] & 3) << 4) | ((a[i + 96] & 3) << 6);
#endif
    }
#if TYPE == 14
    o[192 + j] = ls[j];
    if (j == 0) {
        o[208] = hd;
        o[209] = hd >> 8;
    }
#elif TYPE == 11
    for (int i = j * 2; i < j * 2 + 2; i++) {
        int high = 0;
        for (int b = 0; b < 8; b++) high |= (l[b * 32 + i] > 3) << b;
        o[i] = high;
    }
    if (j < 8) o[96 + j] = (ls[j] & 15) | ((ls[j + 8] & 15) << 4);
    else if (j < 12) {
        int high = 0;
        for (int b = 0; b < 4; b++) high |= (ls[b * 4 + j - 8] >> 4) << (2 * b);
        o[96 + j] = high;
    } else if (j == 12) {
        o[108] = hd;
        o[109] = hd >> 8;
    }
#else
    o[j] = ls[j] | (lm[j] << 4);
    if (j == 0) {
        o[80] = hd;
        o[81] = hd >> 8;
        o[82] = hm;
        o[83] = hm >> 8;
    }
#endif
#endif
}
