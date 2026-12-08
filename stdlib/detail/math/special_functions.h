#ifndef _DETAIL_MATH_SPECIAL_FUNCTIONS_H_
#define _DETAIL_MATH_SPECIAL_FUNCTIONS_H_

// C++17 [sf.cmath] mathematical special functions.
//
// The algorithms are standard series, continued fractions and
// Euler-Maclaurin sums (Abramowitz & Stegun ch. 6, 13; NIST DLMF ch. 5, 6,
// 19, 10; Carlson, Numer. Math. 33, 1 (1979)). Every entry point computes in
// double and returns the requested type.

namespace std {

inline double __sf_pi() { return 3.141592653589793238462643383279502884; }

inline double __sf_max(double __a, double __b) { return __a > __b ? __a : __b; }
inline double __sf_abs(double __a) { return __a < 0 ? -__a : __a; }

// Sign of Gamma(y) for real y, using the parity of floor(y) below zero.
inline double __sf_gamma_sign(double __y) {
    if (__y > 0) return 1;
    return fmod(floor(__y), 2.0) == 0 ? 1.0 : -1.0;
}

// Digamma for positive arguments (recurrence down, then asymptotic).
inline double __sf_digamma(double __x) {
    double __r = 0;
    while (__x < 20.0) {
        __r -= 1.0 / __x;
        __x += 1.0;
    }
    double __inv = 1.0 / __x;
    double __inv2 = __inv * __inv;
    return __r + log(__x) - 0.5 * __inv -
           __inv2 * (1.0 / 12 - __inv2 * (1.0 / 120 - __inv2 * (1.0 / 252 - __inv2 * (1.0 / 240))));
}

inline double __sf_factorial(unsigned __n) {
    double __r = 1;
    for (unsigned __i = 2; __i <= __n; ++__i) __r *= __i;
    return __r;
}

// ---- Orthogonal polynomials ------------------------------------------------

inline double __sf_hermite(unsigned __n, double __x) {
    if (__n == 0) return 1;
    double __hm = 1, __h = 2 * __x;
    for (unsigned __k = 1; __k < __n; ++__k) {
        double __next = 2 * __x * __h - 2 * __k * __hm;
        __hm = __h;
        __h = __next;
    }
    return __h;
}

inline double __sf_laguerre(unsigned __n, double __x) {
    if (__n == 0) return 1;
    double __lm = 1, __l = 1 - __x;
    for (unsigned __k = 1; __k < __n; ++__k) {
        double __next = ((2.0 * __k + 1 - __x) * __l - __k * __lm) / (__k + 1);
        __lm = __l;
        __l = __next;
    }
    return __l;
}

inline double __sf_assoc_laguerre(unsigned __n, unsigned __m, double __x) {
    if (__n == 0) return 1;
    double __lm = 1, __l = 1 + __m - __x;
    for (unsigned __k = 1; __k < __n; ++__k) {
        double __next = ((2.0 * __k + __m + 1 - __x) * __l - (__k + __m) * __lm) / (__k + 1);
        __lm = __l;
        __l = __next;
    }
    return __l;
}

inline double __sf_legendre(unsigned __l, double __x) {
    if (__l == 0) return 1;
    double __pm = 1, __p = __x;
    for (unsigned __k = 1; __k < __l; ++__k) {
        double __next = ((2.0 * __k + 1) * __x * __p - __k * __pm) / (__k + 1);
        __pm = __p;
        __p = __next;
    }
    return __p;
}

// Associated Legendre P_l^m without the Condon-Shortley phase ([sf.cmath]).
inline double __sf_assoc_legendre(unsigned __l, unsigned __m, double __x) {
    if (__m > __l) return 0;
    double __pmm = 1;
    if (__m > 0) {
        double __somx2 = sqrt((1 - __x) * (1 + __x));
        double __fact = 1;
        for (unsigned __i = 1; __i <= __m; ++__i) {
            __pmm *= __fact * __somx2;
            __fact += 2;
        }
    }
    if (__l == __m) return __pmm;
    double __pmmp1 = __x * (2.0 * __m + 1) * __pmm;
    if (__l == __m + 1) return __pmmp1;
    double __pll = 0;
    for (unsigned __ll = __m + 2; __ll <= __l; ++__ll) {
        __pll = ((2.0 * __ll - 1) * __x * __pmmp1 - (__ll + __m - 1) * __pmm) / (__ll - __m);
        __pmm = __pmmp1;
        __pmmp1 = __pll;
    }
    return __pll;
}

// Real spherical harmonic with m >= 0 evaluated at azimuth 0.
inline double __sf_sph_legendre(unsigned __l, unsigned __m, double __theta) {
    if (__m > __l) return 0;
    double __p = __sf_assoc_legendre(__l, __m, cos(__theta));
    if (__m % 2 == 1) __p = -__p;
    double __ratio = 1;
    for (unsigned __i = __l - __m + 1; __i <= __l + __m; ++__i) __ratio /= __i;
    double __norm = sqrt((2.0 * __l + 1) / (4 * __sf_pi()) * __ratio);
    return __norm * __p;
}

// ---- Beta -----------------------------------------------------------------

inline double __sf_beta(double __x, double __y) {
    if (__x > 0 && __y > 0 && __x + __y < 170.0) {
        return tgamma(__x) * tgamma(__y) / tgamma(__x + __y);
    }
    // lgamma is log|Gamma|, so restore the sign for negative arguments.
    double __r = exp(lgamma(__x) + lgamma(__y) - lgamma(__x + __y));
    return __sf_gamma_sign(__x) * __sf_gamma_sign(__y) * __sf_gamma_sign(__x + __y) * __r;
}

// ---- Exponential integral -------------------------------------------------

// Ei(x) for x > 0: series for moderate x, asymptotic tail beyond.
inline double __sf_ei(double __x) {
    const double __gamma = 0.577215664901532860606512090082402431;
    if (__x > 40.0) {
        double __term = 1, __sum = 1;
        for (unsigned __k = 1; __k < 12; ++__k) {
            __term *= __k / __x;
            __sum += __term;
        }
        return exp(__x) / __x * __sum;
    }
    double __term = 1, __sum = 0;
    for (unsigned __k = 1; __k < 200; ++__k) {
        __term *= __x / __k;
        double __add = __term / __k;
        __sum += __add;
        if (__sf_abs(__add) < 1e-18 * __sf_abs(__sum)) break;
    }
    return __gamma + log(__x) + __sum;
}

// E1(x) for x > 0: series near the origin, continued fraction beyond.
inline double __sf_e1(double __x) {
    const double __gamma = 0.577215664901532860606512090082402431;
    if (__x < 2.0) {
        double __term = 1, __sum = 0;
        for (unsigned __k = 1; __k < 200; ++__k) {
            __term *= -__x / __k;
            double __add = __term / __k;
            __sum += __add;
            if (__sf_abs(__add) < 1e-18 * __sf_abs(__sum)) break;
        }
        return -__gamma - log(__x) - __sum;
    }
    // Lentz's continued fraction for E1.
    double __b = __x + 1.0, __c = 1e300, __d = 1.0 / __b, __h = __d;
    for (unsigned __k = 1; __k < 200; ++__k) {
        double __a = -(double)(__k * __k);
        __b += 2.0;
        __d = 1.0 / (__a * __d + __b);
        __c = __b + __a / __c;
        double __delta = __c * __d;
        __h *= __delta;
        if (__sf_abs(__delta - 1.0) < 1e-16) break;
    }
    return exp(-__x) * __h;
}

inline double __sf_expint(double __x) {
    if (isnan(__x)) return __x;
    if (isinf(__x)) return __x < 0 ? -0.0 : __x - __x;
    if (__x > 0) return __sf_ei(__x);
    if (__x < 0) return -__sf_e1(-__x);
    return -__builtin_huge_val();
}

// ---- Riemann zeta ---------------------------------------------------------

inline double __sf_zeta(double __s) {
    if (isnan(__s)) return __s;
    if (__s == __builtin_huge_val()) return 1.0;
    if (__s == -__builtin_huge_val()) return __s - __s;
    if (__s == 1.0) return __builtin_huge_val();
    if (__s == 0.0) return -0.5;
    if (__s < 0.5) {
        // Reflection: zeta(s) = 2^s pi^(s-1) sin(pi s/2) Gamma(1-s) zeta(1-s).
        double __half = __s / 2;
        if (__s == floor(__half) * 2) return 0; // negative even integers
        return pow(2, __s) * pow(__sf_pi(), __s - 1) * sin(__sf_pi() * __half) *
               tgamma(1 - __s) * __sf_zeta(1 - __s);
    }
    if (__s > 60.0) return 1.0;
    // Euler-Maclaurin with N = 24 and eight Bernoulli corrections.
    const int __N = 24;
    double __sum = 0;
    for (int __n = 1; __n < __N; ++__n) __sum += pow((double)__n, -__s);
    double __np = pow((double)__N, -__s);
    __sum += __np * __N / (__s - 1) + 0.5 * __np;
    double __br[] = {1.0 / 6,  -1.0 / 30, 1.0 / 42, -1.0 / 30,
                     5.0 / 66, -691.0 / 2730, 7.0 / 6, -3617.0 / 510};
    double __kfact = 1; // (2k)! accumulated below
    double __coef = __s;
    for (int __k = 1; __k <= 8; ++__k) {
        // (s)_{2k-1} = s (s+1) ... (s+2k-2)
        if (__k > 1) __coef *= (__s + 2 * __k - 3) * (__s + 2 * __k - 2);
        __kfact *= (2.0 * __k - 1) * (2.0 * __k);
        __sum += __br[__k - 1] / __kfact * __coef * pow((double)__N, -__s - 2 * __k + 1);
    }
    return __sum;
}

// ---- Carlson symmetric elliptic integrals ---------------------------------

inline double __ellint_rc(double __x, double __y) {
    if (__y == 0) return __builtin_huge_val();
    if (__x == 0) return __sf_pi() / (2 * sqrt(__y));
    if (__x == __y) return 1 / sqrt(__x);
    if (__x < __y) {
        double __t = sqrt(1 - __x / __y);
        return acos(sqrt(__x / __y)) / (sqrt(__y) * __t);
    }
    double __t = sqrt(1 - __y / __x);
    return log((1 + __t) / sqrt(__y / __x)) / (sqrt(__x) * __t);
}

inline double __ellint_rf(double __x, double __y, double __z) {
    const double __errtol = 0.002;
    const double __c1 = 1.0 / 24, __c2 = 1.0 / 10, __c3 = 3.0 / 44, __c4 = 1.0 / 14;
    double __xn = __x, __yn = __y, __zn = __z;
    double __mu, __xd, __yd, __zd, __lam;
    for (int __iter = 0; __iter < 100; ++__iter) {
        __mu = (__xn + __yn + __zn) / 3;
        __xd = 2 - (__mu + __xn) / __mu;
        __yd = 2 - (__mu + __yn) / __mu;
        __zd = 2 - (__mu + __zn) / __mu;
        double __eps = __sf_max(__sf_abs(__xd), __sf_abs(__yd));
        __eps = __sf_max(__eps, __sf_abs(__zd));
        if (__eps < __errtol) break;
        double __xr = sqrt(__xn), __yr = sqrt(__yn), __zr = sqrt(__zn);
        __lam = __xr * (__yr + __zr) + __yr * __zr;
        __xn = (__xn + __lam) / 4;
        __yn = (__yn + __lam) / 4;
        __zn = (__zn + __lam) / 4;
    }
    double __e2 = __xd * __yd - __zd * __zd;
    double __e3 = __xd * __yd * __zd;
    double __s = 1 + (__c1 * __e2 - __c2 - __c3 * __e3) * __e2 + __c4 * __e3;
    return __s / sqrt(__mu);
}

inline double __ellint_rd(double __x, double __y, double __z) {
    const double __errtol = 0.002;
    const double __c1 = 3.0 / 14, __c2 = 1.0 / 6, __c3 = 9.0 / 22, __c4 = 3.0 / 26;
    double __xn = __x, __yn = __y, __zn = __z;
    double __sigma = 0, __power4 = 1;
    double __mu, __xd, __yd, __zd, __lam;
    for (int __iter = 0; __iter < 100; ++__iter) {
        __mu = (__xn + __yn + 3 * __zn) / 5;
        __xd = (__mu - __xn) / __mu;
        __yd = (__mu - __yn) / __mu;
        __zd = (__mu - __zn) / __mu;
        double __eps = __sf_max(__sf_abs(__xd), __sf_abs(__yd));
        __eps = __sf_max(__eps, __sf_abs(__zd));
        if (__eps < __errtol) break;
        double __xr = sqrt(__xn), __yr = sqrt(__yn), __zr = sqrt(__zn);
        __lam = __xr * (__yr + __zr) + __yr * __zr;
        __sigma += __power4 / (__zr * (__zn + __lam));
        __power4 *= 0.25;
        __xn = (__xn + __lam) / 4;
        __yn = (__yn + __lam) / 4;
        __zn = (__zn + __lam) / 4;
    }
    double __ea = __xd * __yd;
    double __eb = __zd * __zd;
    double __ec = __ea - __eb;
    double __ed = __ea - 6 * __eb;
    double __ef = __ed + __ec + __ec;
    double __s1 = __ed * (-__c1 + __c3 * __ed / 3 - 1.5 * __c4 * __zd * __ef);
    double __s2 = __zd * (__c2 * __ef + __zd * (-__c3 * __ec - __zd * __c4 - __ea));
    return 3 * __sigma + __power4 * (1 + __s1 + __s2) / (__mu * sqrt(__mu));
}

inline double __ellint_rj(double __x, double __y, double __z, double __p) {
    const double __errtol = 0.002;
    const double __c1 = 3.0 / 14, __c2 = 1.0 / 3, __c3 = 3.0 / 22, __c4 = 3.0 / 26;
    double __xn = __x, __yn = __y, __zn = __z, __pn = __p;
    double __sigma = 0, __power4 = 1;
    double __mu, __xd, __yd, __zd, __pd, __lam, __alpha1, __alpha2, __beta;
    for (int __iter = 0; __iter < 100; ++__iter) {
        __mu = (__xn + __yn + __zn + 2 * __pn) / 5;
        __xd = (__mu - __xn) / __mu;
        __yd = (__mu - __yn) / __mu;
        __zd = (__mu - __zn) / __mu;
        __pd = (__mu - __pn) / __mu;
        double __eps = __sf_max(__sf_abs(__xd), __sf_abs(__yd));
        __eps = __sf_max(__eps, __sf_abs(__zd));
        __eps = __sf_max(__eps, __sf_abs(__pd));
        if (__eps < __errtol) break;
        double __xr = sqrt(__xn), __yr = sqrt(__yn), __zr = sqrt(__zn);
        __lam = __xr * (__yr + __zr) + __yr * __zr;
        __alpha1 = __pn * (__xr + __yr + __zr) + __xr * __yr * __zr;
        __alpha2 = __alpha1 * __alpha1;
        __beta = __pn * (__pn + __lam) * (__pn + __lam);
        __sigma += __power4 * __ellint_rc(__alpha2, __beta);
        __power4 *= 0.25;
        __xn = (__xn + __lam) / 4;
        __yn = (__yn + __lam) / 4;
        __zn = (__zn + __lam) / 4;
        __pn = (__pn + __lam) / 4;
    }
    double __ea = __xd * (__yd + __zd) + __yd * __zd;
    double __eb = __xd * __yd * __zd;
    double __ec = __pd * __pd;
    double __e2 = __ea - 3 * __ec;
    double __e3 = __eb + 2 * __pd * (__ea - __ec);
    double __s1 = 1 + __e2 * (-__c1 + 0.75 * __c3 * __e2 - 1.5 * __c4 * __e3);
    double __s2 = __eb * (__c2 / 2 + __pd * (-2 * __c3 + __pd * __c4));
    double __s3 = __pd * __ea * (__c2 - __pd * __c3) - __c2 * __pd * __ec;
    return 3 * __sigma + __power4 * (__s1 + __s2 + __s3) / (__mu * sqrt(__mu));
}

// ---- Elliptic integrals ---------------------------------------------------

inline double __sf_comp_ellint_1(double __k) {
    if (__sf_abs(__k) > 1) return __builtin_nan("");
    if (__sf_abs(__k) == 1) return __builtin_huge_val();
    return __ellint_rf(0, 1 - __k * __k, 1);
}

inline double __sf_comp_ellint_2(double __k) {
    if (__sf_abs(__k) > 1) return __builtin_nan("");
    double __kk = __k * __k;
    if (__sf_abs(__k) == 1) return 1;
    return __ellint_rf(0, 1 - __kk, 1) - __kk * __ellint_rd(0, 1 - __kk, 1) / 3;
}

inline double __sf_comp_ellint_3(double __k, double __nu) {
    if (__sf_abs(__k) > 1 || __nu > 1) return __builtin_nan("");
    if (__nu == 1) return __builtin_huge_val();
    double __kk = __k * __k;
    return __ellint_rf(0, 1 - __kk, 1) + __nu * __ellint_rj(0, 1 - __kk, 1, 1 - __nu) / 3;
}

inline double __sf_ellint_1(double __k, double __phi) {
    if (__sf_abs(__k) > 1) return __builtin_nan("");
    double __n = floor(__phi / __sf_pi() + 0.5);
    double __red = __phi - __n * __sf_pi();
    double __s = sin(__red), __c = cos(__red);
    double __f = __s * __ellint_rf(__c * __c, 1 - __k * __k * __s * __s, 1);
    if (__n == 0) return __f;
    return __f + 2 * __n * __sf_comp_ellint_1(__k);
}

inline double __sf_ellint_2(double __k, double __phi) {
    if (__sf_abs(__k) > 1) return __builtin_nan("");
    double __n = floor(__phi / __sf_pi() + 0.5);
    double __red = __phi - __n * __sf_pi();
    double __s = sin(__red), __c = cos(__red);
    double __kk = __k * __k;
    double __e = __s * __ellint_rf(__c * __c, 1 - __kk * __s * __s, 1) -
                 __kk * __s * __s * __s * __ellint_rd(__c * __c, 1 - __kk * __s * __s, 1) / 3;
    if (__n == 0) return __e;
    return __e + 2 * __n * __sf_comp_ellint_2(__k);
}

inline double __sf_ellint_3(double __k, double __nu, double __phi) {
    if (__sf_abs(__k) > 1) return __builtin_nan("");
    double __n = floor(__phi / __sf_pi() + 0.5);
    double __red = __phi - __n * __sf_pi();
    double __s = sin(__red), __c = cos(__red);
    double __ss = __s * __s;
    double __p = 1 - __nu * __ss;
    if (__p <= 0) return __builtin_nan("");
    double __kk = __k * __k;
    double __pi = __s * __ellint_rf(__c * __c, 1 - __kk * __ss, 1) +
                  __nu * __s * __ss * __ellint_rj(__c * __c, 1 - __kk * __ss, 1, __p) / 3;
    if (__n == 0) return __pi;
    return __pi + 2 * __n * __sf_comp_ellint_3(__k, __nu);
}

// ---- Bessel, Neumann and modified Bessel functions ------------------------

// Asymptotic expansion coefficients a_k(nu) of A&S 9.2.9-9.2.10.
inline void __sf_bessel_ak(double __nu, double __x, double* __ak, int __n) {
    double __mu = 4 * __nu * __nu;
    __ak[0] = 1;
    for (int __k = 1; __k <= __n; ++__k) {
        __ak[__k] = __ak[__k - 1] * (__mu - (2.0 * __k - 1) * (2.0 * __k - 1)) /
                    (__k * 8 * __x);
    }
}

// A&S 9.2.9-9.2.10 combine the a_k into the even and odd sums p and q. The
// expansion is asymptotic and its terms eventually grow, so keep the partial
// sum at the smallest term seen and stop once a term is negligible.
inline void __sf_bessel_pq(double __nu, double __x, double* __pp, double* __qq) {
    double __p = 0, __q = 0, __pbest = 0, __qbest = 0;
    double __mu = 4 * __nu * __nu;
    double __ak = 1, __magmin = __builtin_huge_val();
    for (int __k = 0; __k < 200; ++__k) {
        if (__k > 0) {
            __ak *= (__mu - (2.0 * __k - 1) * (2.0 * __k - 1)) / (__k * 8 * __x);
        }
        double __mag = __sf_abs(__ak);
        if (__mag < __magmin) {
            __magmin = __mag;
            __pbest = __p;
            __qbest = __q;
        }
        if (__k > 0 && __mag < 1e-17 * (__sf_abs(__p) + __sf_abs(__q))) break;
        if (__k % 2 == 0) __p += ((__k / 2) % 2 ? -__ak : __ak);
        else __q += (((__k - 1) / 2) % 2 ? -__ak : __ak);
    }
    *__pp = __pbest;
    *__qq = __qbest;
}

inline double __sf_bessel_j(double __nu, double __x) {
    if (isnan(__x) || isnan(__nu)) return __x + __nu;
    if (__x == 0) return __nu == 0 ? 1 : 0;
    if (isinf(__x)) return 0;
    if (__x < 0) return __builtin_nan("");
    if (__x < 18) {
        double __half = __x / 2;
        double __term = __sf_gamma_sign(__nu + 1) * exp(__nu * log(__half) - lgamma(__nu + 1));
        double __sum = __term;
        for (int __m = 1; __m < 500; ++__m) {
            __term *= -(__half * __half) / (__m * (__nu + __m));
            __sum += __term;
            if (__sf_abs(__term) < 1e-17 * __sf_abs(__sum)) break;
        }
        return __sum;
    }
    double __chi = __x - __nu * __sf_pi() / 2 - __sf_pi() / 4;
    double __p, __q;
    __sf_bessel_pq(__nu, __x, &__p, &__q);
    return sqrt(2 / (__sf_pi() * __x)) * (cos(__chi) * __p - sin(__chi) * __q);
}

inline double __sf_bessel_y(double __nu, double __x) {
    if (isnan(__x) || isnan(__nu)) return __x + __nu;
    if (__nu < 0) return __builtin_nan("");
    if (__x < 0) return __builtin_nan("");
    if (__x == 0) return -__builtin_huge_val();
    if (isinf(__x)) return 0;
    if (__nu != floor(__nu) && __x < 24 + __nu * __nu) {
        double __c = cos(__sf_pi() * __nu), __s = sin(__sf_pi() * __nu);
        return (__c * __sf_bessel_j(__nu, __x) - __sf_bessel_j(-__nu, __x)) / __s;
    }
    if (__x >= 20) {
        double __chi = __x - __nu * __sf_pi() / 2 - __sf_pi() / 4;
        double __p, __q;
        __sf_bessel_pq(__nu, __x, &__p, &__q);
        return sqrt(2 / (__sf_pi() * __x)) * (sin(__chi) * __p + cos(__chi) * __q);
    }
    if (__nu != floor(__nu)) {
        // Large |nu| for a small argument: use the reflection relation.
        double __c = cos(__sf_pi() * __nu), __s = sin(__sf_pi() * __nu);
        return (__c * __sf_bessel_j(__nu, __x) - __sf_bessel_j(-__nu, __x)) / __s;
    }
    // Integer order, A&S 9.1.11.
    if (!(__nu < 4294967296.0)) return __builtin_nan("");
    unsigned __n = (unsigned)__nu;
    double __half = __x / 2;
    double __jn = __sf_bessel_j(__nu, __x);
    double __s1 = 0;
    double __p = pow(__half, -(int)__n);
    for (unsigned __k = 0; __k < __n; ++__k) {
        __s1 += __sf_factorial(__n - __k - 1) / __sf_factorial(__k) * __p;
        __p *= __half * __half;
    }
    double __s2 = 0, __pow = pow(__half, __nu), __fk = 1, __fnk = __sf_factorial(__n);
    for (int __k = 0; __k < 500; ++__k) {
        double __add = __pow * (__sf_digamma(__k + 1) + __sf_digamma(__n + __k + 1)) / (__fk * __fnk);
        if (__k % 2 == 1) __add = -__add;
        __s2 += __add;
        if (__k > 0 && __sf_abs(__add) < 1e-17 * __sf_abs(__s2)) break;
        __pow *= __half * __half;
        __fk *= __k + 1;
        __fnk *= __n + __k + 1;
    }
    return (2 / __sf_pi()) * log(__half) * __jn - __s1 / __sf_pi() - __s2 / __sf_pi();
}

inline double __sf_bessel_i(double __nu, double __x) {
    if (isnan(__x) || isnan(__nu)) return __x + __nu;
    if (__x == 0) return __nu == 0 ? 1 : 0;
    if (isinf(__x)) return __x;
    if (__x < 0) return __builtin_nan("");
    if (__x < 30 + __nu * __nu) {
        double __half = __x / 2;
        double __term = __sf_gamma_sign(__nu + 1) * exp(__nu * log(__half) - lgamma(__nu + 1));
        double __sum = __term;
        for (int __m = 1; __m < 500; ++__m) {
            __term *= (__half * __half) / (__m * (__nu + __m));
            __sum += __term;
            if (__sf_abs(__term) < 1e-17 * __sf_abs(__sum)) break;
        }
        return __sum;
    }
    double __ak[12];
    __sf_bessel_ak(__nu, __x, __ak, 11);
    double __s = 0;
    for (int __k = 11; __k >= 0; --__k) __s += (__k % 2 ? -__ak[__k] : __ak[__k]);
    return exp(__x) / sqrt(2 * __sf_pi() * __x) * __s;
}

inline double __sf_bessel_k(double __nu, double __x) {
    if (isnan(__x) || isnan(__nu)) return __x + __nu;
    if (__x == 0) return __builtin_huge_val();
    if (isinf(__x)) return 0;
    if (__x < 0 || __nu < 0) return __builtin_nan("");
    if (__x >= 8) {
        double __ak[12];
        __sf_bessel_ak(__nu, __x, __ak, 11);
        double __s = 0;
        for (int __k = 11; __k >= 0; --__k) __s += __ak[__k];
        return sqrt(__sf_pi() / (2 * __x)) * exp(-__x) * __s;
    }
    if (__nu != floor(__nu)) {
        double __s = sin(__sf_pi() * __nu);
        return __sf_pi() / 2 * (__sf_bessel_i(-__nu, __x) - __sf_bessel_i(__nu, __x)) / __s;
    }
    if (!(__nu < 4294967296.0)) return __builtin_nan("");
    unsigned __n = (unsigned)__nu;
    double __half = __x / 2;
    double __s1 = 0;
    if (__n > 0) {
        double __p = pow(__half, -(int)__n);
        for (unsigned __k = 0; __k < __n; ++__k) {
            __s1 += __sf_factorial(__n - __k - 1) / __sf_factorial(__k) * __p;
            __p *= -(__half * __half);
        }
        __s1 *= 0.5;
    }
    double __in = __sf_bessel_i(__nu, __x);
    double __s2 = 0, __t = pow(__half, __nu) / __sf_factorial(__n);
    for (int __k = 0; __k < 500; ++__k) {
        double __add = (__sf_digamma(__k + 1) + __sf_digamma(__n + __k + 1)) * __t;
        __s2 += __add;
        if (__k > 0 && __sf_abs(__add) < 1e-17 * __sf_abs(__s2)) break;
        __t *= (__half * __half) / ((__k + 1) * (__n + __k + 1));
    }
    __s2 *= 0.5;
    double __sign_log = (__n % 2 == 0) ? -1.0 : 1.0;
    double __sign_series = (__n % 2 == 0) ? 1.0 : -1.0;
    return __s1 + __sign_log * log(__half) * __in + __sign_series * __s2;
}

inline double __sf_sph_bessel(unsigned __n, double __x) {
    if (__x == 0) return __n == 0 ? 1 : 0;
    if (__x < 0) return __builtin_nan("");
    return sqrt(__sf_pi() / (2 * __x)) * __sf_bessel_j(__n + 0.5, __x);
}

inline double __sf_sph_neumann(unsigned __n, double __x) {
    if (__x == 0) return -__builtin_huge_val();
    if (__x < 0) return __builtin_nan("");
    return sqrt(__sf_pi() / (2 * __x)) * __sf_bessel_y(__n + 0.5, __x);
}

// ---- Public overloads -----------------------------------------------------

#define _MINI_STL_SF_UNARY(_Name, _Impl)                                                        \
    inline double _Name(double __x) { return _Impl(__x); }                                     \
    inline float _Name(float __x) { return (float)_Impl((double)__x); }                         \
    inline long double _Name(long double __x) { return (long double)_Impl((double)__x); }       \
    inline float _Name##f(float __x) { return (float)_Impl((double)__x); }                      \
    inline long double _Name##l(long double __x) { return (long double)_Impl((double)__x); }    \
    template<typename _Tp>                                                                     \
    inline typename enable_if<is_arithmetic<_Tp>::value, double>::type _Name(_Tp __x) {         \
        return _Impl((double)__x);                                                             \
    }

#define _MINI_STL_SF_BINARY(_Name, _Impl)                                                       \
    inline double _Name(double __x, double __y) { return _Impl(__x, __y); }                    \
    inline float _Name(float __x, float __y) { return (float)_Impl((double)__x, (double)__y); } \
    inline long double _Name(long double __x, long double __y) {                               \
        return (long double)_Impl((double)__x, (double)__y);                                   \
    }                                                                                          \
    inline float _Name##f(float __x, float __y) {                                               \
        return (float)_Impl((double)__x, (double)__y);                                          \
    }                                                                                          \
    inline long double _Name##l(long double __x, long double __y) {                             \
        return (long double)_Impl((double)__x, (double)__y);                                   \
    }                                                                                          \
    template<typename _Tp, typename _Up>                                                       \
    inline typename enable_if<is_arithmetic<_Tp>::value && is_arithmetic<_Up>::value,           \
                              __promote_t<_Tp, _Up> >::type                                     \
    _Name(_Tp __x, _Up __y) {                                                                   \
        return _Name((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);                   \
    }

#define _MINI_STL_SF_ORDER(_Name, _Impl)                                                        \
    inline double _Name(unsigned __n, double __x) { return _Impl(__n, __x); }                   \
    inline float _Name(unsigned __n, float __x) { return (float)_Impl(__n, (double)__x); }      \
    inline long double _Name(unsigned __n, long double __x) {                                  \
        return (long double)_Impl(__n, (double)__x);                                           \
    }                                                                                          \
    inline float _Name##f(unsigned __n, float __x) { return (float)_Impl(__n, (double)__x); }   \
    inline long double _Name##l(unsigned __n, long double __x) {                               \
        return (long double)_Impl(__n, (double)__x);                                           \
    }                                                                                          \
    template<typename _Tp>                                                                     \
    inline typename enable_if<is_arithmetic<_Tp>::value, double>::type _Name(unsigned __n,      \
                                                                            _Tp __x) {         \
        return _Impl(__n, (double)__x);                                                         \
    }

_MINI_STL_SF_ORDER(hermite, __sf_hermite)
_MINI_STL_SF_ORDER(laguerre, __sf_laguerre)
_MINI_STL_SF_ORDER(legendre, __sf_legendre)
_MINI_STL_SF_BINARY(beta, __sf_beta)
_MINI_STL_SF_UNARY(expint, __sf_expint)
_MINI_STL_SF_UNARY(riemann_zeta, __sf_zeta)
_MINI_STL_SF_UNARY(comp_ellint_1, __sf_comp_ellint_1)
_MINI_STL_SF_UNARY(comp_ellint_2, __sf_comp_ellint_2)
_MINI_STL_SF_BINARY(comp_ellint_3, __sf_comp_ellint_3)
_MINI_STL_SF_BINARY(ellint_1, __sf_ellint_1)
_MINI_STL_SF_BINARY(ellint_2, __sf_ellint_2)
_MINI_STL_SF_BINARY(cyl_bessel_j, __sf_bessel_j)
_MINI_STL_SF_BINARY(cyl_neumann, __sf_bessel_y)
_MINI_STL_SF_BINARY(cyl_bessel_i, __sf_bessel_i)
_MINI_STL_SF_BINARY(cyl_bessel_k, __sf_bessel_k)
_MINI_STL_SF_ORDER(sph_bessel, __sf_sph_bessel)
_MINI_STL_SF_ORDER(sph_neumann, __sf_sph_neumann)

inline double ellint_3(double __k, double __nu, double __phi) { return __sf_ellint_3(__k, __nu, __phi); }
inline float ellint_3(float __k, float __nu, float __phi) {
    return (float)__sf_ellint_3((double)__k, (double)__nu, (double)__phi);
}
inline long double ellint_3(long double __k, long double __nu, long double __phi) {
    return (long double)__sf_ellint_3((double)__k, (double)__nu, (double)__phi);
}
inline float ellint_3f(float __k, float __nu, float __phi) {
    return (float)__sf_ellint_3((double)__k, (double)__nu, (double)__phi);
}
inline long double ellint_3l(long double __k, long double __nu, long double __phi) {
    return (long double)__sf_ellint_3((double)__k, (double)__nu, (double)__phi);
}
template<typename _Tp, typename _Up, typename _Vp>
inline typename enable_if<is_arithmetic<_Tp>::value && is_arithmetic<_Up>::value &&
                              is_arithmetic<_Vp>::value,
                          __promote3_t<_Tp, _Up, _Vp> >::type
ellint_3(_Tp __k, _Up __nu, _Vp __phi) {
    return ellint_3((__promote3_t<_Tp, _Up, _Vp>)__k, (__promote3_t<_Tp, _Up, _Vp>)__nu,
                    (__promote3_t<_Tp, _Up, _Vp>)__phi);
}

inline double assoc_laguerre(unsigned __n, unsigned __m, double __x) {
    return __sf_assoc_laguerre(__n, __m, __x);
}
inline float assoc_laguerre(unsigned __n, unsigned __m, float __x) {
    return (float)__sf_assoc_laguerre(__n, __m, (double)__x);
}
inline long double assoc_laguerre(unsigned __n, unsigned __m, long double __x) {
    return (long double)__sf_assoc_laguerre(__n, __m, (double)__x);
}
inline float assoc_laguerref(unsigned __n, unsigned __m, float __x) {
    return (float)__sf_assoc_laguerre(__n, __m, (double)__x);
}
inline long double assoc_laguerrel(unsigned __n, unsigned __m, long double __x) {
    return (long double)__sf_assoc_laguerre(__n, __m, (double)__x);
}
template<typename _Tp>
inline typename enable_if<is_arithmetic<_Tp>::value, double>::type assoc_laguerre(
    unsigned __n, unsigned __m, _Tp __x) {
    return __sf_assoc_laguerre(__n, __m, (double)__x);
}

inline double assoc_legendre(unsigned __l, unsigned __m, double __x) {
    return __sf_assoc_legendre(__l, __m, __x);
}
inline float assoc_legendre(unsigned __l, unsigned __m, float __x) {
    return (float)__sf_assoc_legendre(__l, __m, (double)__x);
}
inline long double assoc_legendre(unsigned __l, unsigned __m, long double __x) {
    return (long double)__sf_assoc_legendre(__l, __m, (double)__x);
}
inline float assoc_legendref(unsigned __l, unsigned __m, float __x) {
    return (float)__sf_assoc_legendre(__l, __m, (double)__x);
}
inline long double assoc_legendrel(unsigned __l, unsigned __m, long double __x) {
    return (long double)__sf_assoc_legendre(__l, __m, (double)__x);
}
template<typename _Tp>
inline typename enable_if<is_arithmetic<_Tp>::value, double>::type assoc_legendre(
    unsigned __l, unsigned __m, _Tp __x) {
    return __sf_assoc_legendre(__l, __m, (double)__x);
}

inline double sph_legendre(unsigned __l, unsigned __m, double __theta) {
    return __sf_sph_legendre(__l, __m, __theta);
}
inline float sph_legendre(unsigned __l, unsigned __m, float __theta) {
    return (float)__sf_sph_legendre(__l, __m, (double)__theta);
}
inline long double sph_legendre(unsigned __l, unsigned __m, long double __theta) {
    return (long double)__sf_sph_legendre(__l, __m, (double)__theta);
}
inline float sph_legendref(unsigned __l, unsigned __m, float __theta) {
    return (float)__sf_sph_legendre(__l, __m, (double)__theta);
}
inline long double sph_legendrel(unsigned __l, unsigned __m, long double __theta) {
    return (long double)__sf_sph_legendre(__l, __m, (double)__theta);
}
template<typename _Tp>
inline typename enable_if<is_arithmetic<_Tp>::value, double>::type sph_legendre(
    unsigned __l, unsigned __m, _Tp __theta) {
    return __sf_sph_legendre(__l, __m, (double)__theta);
}

#undef _MINI_STL_SF_UNARY
#undef _MINI_STL_SF_BINARY
#undef _MINI_STL_SF_ORDER

}

#endif
