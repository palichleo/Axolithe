// What a rounding costs a small block, as llama-quantize counts it to choose the types (llama-quant.cpp, compute_quant_error):
// the errors weighed by what each column hears, their sum weighed by its mean, and what the angle between the two rows needs.
template <int n> HERE void judge(const float * x, const float * y, const float * heard, const float * mean, double * cost) {
    double error = 0, drift = 0, cross = 0, own = 0;
    for (int i = 0; i < n; i++) {
        const double w = heard ? (heard[i] > 0 ? heard[i] : 0.f) : 1.0, e = (double)y[i] - (double)x[i], yw = y[i] * w;
        error += w * e * e;
        if (mean) drift += mean[i] * e;
        cross += x[i] * yw;
        own += y[i] * yw;
    }
    cost[0] = error;
    cost[1] = drift;
    cost[2] = cross;
    cost[3] = own;
}
