// The searches of a scale, for a small block of weights: each keeps what gives back the codes it found.

// make_qkx2_quants and make_qkx3_quants: a scale and a minimum. The codes kept are those of `inverse` and `from`.
template <int n, int top, bool noted> HERE float scale_and_minimum(const float * x, const float * w, float & minimum, float & inverse, float & from,
        float first, float step, int steps, bool absolute) {
    float low = x[0], high = x[0], sw = w[0], sx = sw * x[0], l[n];
    #pragma unroll
    for (int i = 1; i < n; i++) {
        if (x[i] < low) low = x[i];
        if (x[i] > high) high = x[i];
        sw += w[i];
        sx += w[i] * x[i];
    }
    if (low > 0) low = 0;
    inverse = 0;
    from = low;
    if (noted ? high <= low : high == low) {
        minimum = -low;
        return 0.f;
    }
    float is = top / (high - low), scale = 1 / is, best = 0;
    inverse = is;
    #pragma unroll
    for (int i = 0; i < n; i++) {
        float d = scale * clamp(nearest(is * (x[i] - low)), 0, top) + low - x[i];
        d = absolute ? fabsf(d) : d * d;
        best += w[i] * d;
    }
    for (int s = 0; s <= steps; s++) {
        is = (first + step * s + top) / (high - low);
        float sl = 0, sl2 = 0, sxl = 0;
        #pragma unroll
        for (int i = 0; i < n; i++) {
            const float v = is * (x[i] - low);
            l[i] = noted ? (v > 0 ? (float)nearest(v < top ? v : (float)top) : 0.f) : (float)clamp(nearest(v), 0, top);
            const float wl = w[i] * l[i];
            sl += wl;
            sl2 += wl * l[i];
            sxl += wl * x[i];
        }
        const float D = sw * sl2 - sl * sl;
        if (D > 0) {
            float e = (sw * sxl - sx * sl) / D, b = (sl2 * sx - sl * sxl) / D, error = 0;
            if (b > 0) {
                b = 0;
                e = sxl / sl2;
            }
            #pragma unroll
            for (int i = 0; i < n; i++) {
                float d = e * l[i] + b - x[i];
                d = absolute ? fabsf(d) : d * d;
                error += w[i] * d;
            }
            if (error < best) {
                best = error;
                scale = e;
                inverse = is;
                from = low;
                low = b;
            }
        }
    }
    minimum = -low;
    return scale;
}

// make_qx_quants: a scale around zero. `empty`: every weight is zero, and so are the codes.
template <int n, int top> HERE float scale_alone(const float * x, const float * w, float & inverse, bool & empty) {
    float extreme = 0, largest = 0;
    inverse = 0;
    #pragma unroll
    for (int i = 0; i < n; i++) {
        const float a = fabsf(x[i]);
        if (a > largest) {
            largest = a;
            extreme = x[i];
        }
    }
    empty = largest < EPSILON;
    if (empty) return 0.f;
    float scale = 0, best = 0;
    for (int s = -10; s <= 9; s++) {
        if (s == 0) continue;
        const float is = s == -10 ? -top / extreme : -(top + 0.1f * s) / extreme;
        float sxl = 0, sl2 = 0;
        #pragma unroll
        for (int i = 0; i < n; i++) {
            const float l = (float)clamp(nearest(is * x[i]), -top, top - 1);
            sxl += w[i] * x[i] * l;
            sl2 += w[i] * l * l;
        }
        if (s == -10) {
            scale = sl2 ? sxl / sl2 : 0.f;
            best = scale * sxl;
            inverse = is;
        } else if (sl2 > 0 && sxl * sxl > best * sl2) {
            scale = sxl / sl2;
            best = scale * sxl;
            inverse = is;
        }
    }
    return scale;
}

// make_q3_quants: Q3_K without notes. Its codes are refined one by one: they are what it gives.
template <int n, int top> HERE float scale_refined(const float * x, int * L) {
    float extreme = 0, largest = 0;
    #pragma unroll
    for (int i = 0; i < n; i++) {
        const float a = fabsf(x[i]);
        if (a > largest) {
            largest = a;
            extreme = x[i];
        }
    }
    if (largest < EPSILON) {
        #pragma unroll
        for (int i = 0; i < n; i++) L[i] = 0;
        return 0.f;
    }
    const float is = -top / extreme;
    float sxl = 0, sl2 = 0;
    #pragma unroll
    for (int i = 0; i < n; i++) {
        const int l = clamp(nearest(is * x[i]), -top, top - 1);
        L[i] = l;
        const float w = x[i] * x[i];
        sxl += w * x[i] * l;
        sl2 += w * l * l;
    }
    for (int t = 0; t < 5; t++) {
        int changed = 0;
        for (int i = 0; i < n; i++) {
            const float w = x[i] * x[i];
            float a = sxl - w * x[i] * L[i];
            if (a > 0) {
                float b = sl2 - w * L[i] * L[i];
                const int l = clamp(nearest(x[i] * b / a), -top, top - 1);
                if (l != L[i]) {
                    a += w * x[i] * l;
                    b += w * l * l;
                    if (b > 0 && a * a * sl2 > sxl * sxl * b) {
                        L[i] = l;
                        sxl = a;
                        sl2 = b;
                        changed++;
                    }
                }
            }
        }
        if (!changed) break;
    }
    #pragma unroll
    for (int i = 0; i < n; i++) L[i] += top;
    return sl2 > 0.0f ? sxl / sl2 : 0.0f;
}

// make_qp_quants: the scales of a big block, themselves rounded to a scale of theirs.
template <int n, int top> HERE float scale_of_scales(const float * x, u8 * L, const float * w) {
    float high = 0;
    for (int i = 0; i < n; i++) high = high > x[i] ? high : x[i];
    if (high < EPSILON) {
        for (int i = 0; i < n; i++) L[i] = 0;
        return 0.f;
    }
    float is = top / high, best = 0;
    const float scale = 1 / is;
    for (int i = 0; i < n; i++) {
        const float d = x[i] - scale * (u8)nearest(is * x[i]);
        best += w[i] * d * d;
    }
    for (int s = -4; s <= 4; s++) {
        if (s == 0) continue;
        const float other = (0.1f * s + top) / high, its = 1 / other;
        float error = 0;
        for (int i = 0; i < n; i++) {
            int l = nearest(other * x[i]);
            l = l < top ? l : top;
            const float d = x[i] - its * l;
            error += w[i] * d * d;
        }
        if (error < best) {
            best = error;
            is = other;
        }
    }
    float sxl = 0, sl2 = 0;
    for (int i = 0; i < n; i++) {
        int l = nearest(is * x[i]);
        l = l < top ? l : top;
        L[i] = l;
        sxl += w[i] * x[i] * l;
        sl2 += w[i] * l * l;
    }
    for (int t = 0; t < 5; t++) {
        int changed = 0;
        for (int i = 0; i < n; i++) {
            float a = sxl - w[i] * x[i] * L[i], b = sl2 - w[i] * L[i] * L[i];
            if (a > 0 && b > 0) {
                int l = nearest(x[i] * b / a);
                l = l < top ? l : top;
                if (l != L[i]) {
                    a += w[i] * x[i] * l;
                    b += w[i] * l * l;
                    if (a * a * sl2 > sxl * sxl * b) {
                        L[i] = l;
                        sxl = a;
                        sl2 = b;
                        changed++;
                    }
                }
            }
        }
        if (!changed) break;
    }
    return sl2 > 0.0f ? sxl / sl2 : 0.0f;
}

// The sixteen levels of IQ4, and the middles between them.
__constant__ float LEVEL[16] = {-127, -104, -83, -65, -49, -35, -22, -10, 1, 13, 25, 38, 53, 69, 89, 113};
__constant__ float MIDDLE[15] = {-115.5f, -93.5f, -74.f, -57.f, -42.f, -28.5f, -16.f, -4.5f, 7.f, 19.f, 31.5f, 45.5f, 61.f, 79.f, 101.f};
HERE int level(float v) {
    int l = 15;
    #pragma unroll
    for (int k = 0; k < 15; k++) l -= v < MIDDLE[k];
    return l;
}

// quantize_row_iq4_nl_impl, for one small block: its scale.
template <int n> HERE float scale_of_levels(const float * x, const float * w) {
    float extreme = 0, largest = 0, scale = 0, best = 0;
    #pragma unroll
    for (int i = 0; i < n; i++) {
        const float a = fabsf(x[i]);
        if (a > largest) {
            largest = a;
            extreme = x[i];
        }
    }
    if (largest < EPSILON) return 0.f;
    for (int t = 0; t < 16; t++) {
        const float is = t ? (t - 1 - 7 - 127) / extreme : 1 / (-extreme / -127);
        float sxl = 0, sl2 = 0;
        #pragma unroll
        for (int i = 0; i < n; i++) {
            const float q = LEVEL[level(is * x[i])], wq = w[i] * q;
            sxl += wq * x[i];
            sl2 += wq * q;
        }
        if (!t) {
            scale = sl2 > 0 ? sxl / sl2 : 0.f;
            best = scale * sxl;
        } else if (sl2 > 0 && sxl * sxl > best * sl2) {
            scale = sxl / sl2;
            best = scale * sxl;
        }
    }
    return scale;
}
