/** Trois nombres : ce que la caméra et ses dessins calculent dans l'espace. */
export const RAD = Math.PI / 180;
export const plus = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const moins = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const fois = (a, k) => [a[0] * k, a[1] * k, a[2] * k];
export const point = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const croix = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const long = a => Math.hypot(...a);
export const unite = a => fois(a, 1 / (long(a) || 1));
