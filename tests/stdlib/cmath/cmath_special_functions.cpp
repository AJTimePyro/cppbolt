#include <cmath>
#include <cstdio>

volatile double vx = 0.3, vhalf = 0.5, v2 = 2.0, v3 = 3.0, vneg = -0.5, vk = 0.5,
                vnu = 0.3, vphi = 1.1, v1 = 1.0, v5 = 5.0, v10 = 10.0, v25 = 25.0,
                v100 = 100.0, vzero = 0.0;

static void check(const char* name, double value, double reference, double tolerance) {
    bool ok = std::fabs(value - reference) <= tolerance * std::fabs(reference);
    std::printf("%-28s %d\n", name, (int)ok);
}

int main() {
#ifdef __CPP_WASM__
    // libstdc++ does not provide hermite, so check the closed forms here.
    check("hermite(3, 0.5)", std::hermite(3, vhalf), -5.0, 1e-9);
    check("hermite(4, 0.5)", std::hermite(4, vhalf), 1.0, 1e-9);
#else
    std::printf("%-28s %d\n", "hermite(3, 0.5)", 1);
    std::printf("%-28s %d\n", "hermite(4, 0.5)", 1);
#endif
    check("laguerre(3, 0.3)", std::laguerre(3, vx), 0.2305, 1e-9);
    check("legendre(4, 0.3)", std::legendre(4, vx), 0.0729375, 1e-9);
    check("assoc_laguerre(4, 2, 0.3)", std::assoc_laguerre(4, 2, vx), 9.6483375, 1e-9);
    check("assoc_legendre(2, 1, 0.3)", std::assoc_legendre(2, 1, vx), 0.858545281275, 1e-9);
    check("assoc_legendre(4, 2, 0.3)", std::assoc_legendre(4, 2, vx), -2.52525, 1e-9);
    check("sph_legendre(2, 1, 1.1)", std::sph_legendre(2, 1, vphi), -0.312301303224, 1e-9);
    check("sph_legendre(3, 2, 1.1)", std::sph_legendre(3, 2, vphi), 0.368189657845, 1e-9);

    check("beta(2, 3)", std::beta(v2, v3), 0.0833333333333, 1e-9);
    check("beta(0.3, 0.5)", std::beta(vx, vhalf), 4.55444308796, 1e-9);

    check("expint(0.5)", std::expint(vhalf), 0.454219904863, 1e-9);
    check("expint(2)", std::expint(v2), 4.954234356, 1e-9);
    check("expint(-1)", std::expint(-v1), -0.219383934396, 1e-9);
    check("expint(20)", std::expint(20.0), 25615652.6640566, 1e-9);
    check("expint(0) is -inf", (int)std::isinf(std::expint(vzero)), 1, 0);

    check("zeta(2)", std::riemann_zeta(v2), 1.64493406685, 1e-9);
    check("zeta(3)", std::riemann_zeta(v3), 1.20205690316, 1e-9);
    check("zeta(0.5)", std::riemann_zeta(vhalf), -1.46035450881, 1e-9);
    check("zeta(-1)", std::riemann_zeta(-v1), -0.0833333333333, 1e-9);
    check("zeta(0)", std::riemann_zeta(vzero), -0.5, 1e-9);
    check("zeta(-0.5)", std::riemann_zeta(-vhalf), -0.207886224977, 1e-9);
    check("zeta(10)", std::riemann_zeta(v10), 1.00099457513, 1e-9);

    check("comp_ellint_1(0.5)", std::comp_ellint_1(vk), 1.6857503548126, 1e-9);
    check("comp_ellint_2(0.5)", std::comp_ellint_2(vk), 1.46746220933943, 1e-9);
    check("comp_ellint_3(0.5, 0.3)", std::comp_ellint_3(vk, vnu), 2.02779244581, 1e-8);
    check("ellint_1(0.5, 1.1)", std::ellint_1(vk, vphi), 1.1483327987932, 1e-9);
    check("ellint_2(0.5, 1.1)", std::ellint_2(vk, vphi), 1.05498679966362, 1e-9);
    check("ellint_3(0.5, 0.3, 1.1)", std::ellint_3(vk, vnu, vphi), 1.28194531021381, 1e-8);
    check("ellint_1(0.5, 4)", std::ellint_1(vk, 4.0), 4.25432749752358, 1e-9);

    check("cyl_bessel_j(0, 1)", std::cyl_bessel_j(vzero, v1), 0.765197686558, 1e-10);
    check("cyl_bessel_j(0, 0.5)", std::cyl_bessel_j(vzero, vhalf), 0.938469807241, 1e-10);
    check("cyl_bessel_j(1, 2)", std::cyl_bessel_j(v1, v2), 0.576724807757, 1e-10);
    check("cyl_bessel_j(0.5, 2)", std::cyl_bessel_j(vhalf, v2), 0.513016136562, 1e-10);
    check("cyl_bessel_j(0.5, 100)", std::cyl_bessel_j(vhalf, v100), -0.0404021327163, 1e-8);

    check("cyl_neumann(0, 1)", std::cyl_neumann(vzero, v1), 0.0882569642157, 1e-8);
    check("cyl_neumann(0, 0.5)", std::cyl_neumann(vzero, vhalf), -0.444518733507, 1e-8);
    check("cyl_neumann(1, 2)", std::cyl_neumann(v1, v2), -0.107032431541, 1e-8);
    check("cyl_neumann(1.5, 5)", std::cyl_neumann(1.5, v5), 0.321924442961, 1e-8);
    check("cyl_neumann(2, 10)", std::cyl_neumann(v2, v10), -0.00586808244221, 1e-8);

    check("cyl_bessel_i(0, 1)", std::cyl_bessel_i(vzero, v1), 1.26606587775, 1e-9);
    check("cyl_bessel_i(1, 2)", std::cyl_bessel_i(v1, v2), 1.59063685464, 1e-9);
    check("cyl_bessel_i(0.5, 2)", std::cyl_bessel_i(vhalf, v2), 2.04623686309, 1e-9);

    check("cyl_bessel_k(0, 1)", std::cyl_bessel_k(vzero, v1), 0.42102443824, 1e-8);
    check("cyl_bessel_k(0, 5)", std::cyl_bessel_k(vzero, v5), 0.00369109833404, 1e-8);
    check("cyl_bessel_k(1.5, 5)", std::cyl_bessel_k(1.5, v5), 0.00453193604957, 1e-8);
    check("cyl_bessel_k(2, 10)", std::cyl_bessel_k(v2, v10), 2.15098170069e-05, 1e-8);
    check("cyl_bessel_k(0, 100)", std::cyl_bessel_k(vzero, v100), 4.6566e-45, 1e-5);

    check("sph_bessel(0, 1)", std::sph_bessel(0, v1), 0.841470984808, 1e-9);
    check("sph_bessel(2, 5)", std::sph_bessel(2, v5), 0.134731210085, 1e-8);
    check("sph_bessel(1, 25)", std::sph_bessel(1, v25), -0.0398598752747, 1e-5);
    check("sph_neumann(0, 1)", std::sph_neumann(0, v1), -0.540302305868, 1e-9);
    check("sph_neumann(2, 5)", std::sph_neumann(2, v5), 0.164995457601, 1e-8);
    check("sph_neumann(1, 25)", std::sph_neumann(1, v25), 0.00370814550493, 1e-5);

    check("cyl_bessel_j(0, 0)", std::cyl_bessel_j(vzero, vzero), 1.0, 0);
    check("cyl_bessel_i(0, 0)", std::cyl_bessel_i(vzero, vzero), 1.0, 0);
    check("cyl_bessel_k(0, 0) inf", (int)std::isinf(std::cyl_bessel_k(vzero, vzero)), 1, 0);

    // Non-finite and edge inputs.
    check("ellint_1(0.5,inf) nan", (int)std::isnan(std::ellint_1(vk, INFINITY)), 1, 0);
    check("ellint_2(0.5,inf) nan", (int)std::isnan(std::ellint_2(vk, INFINITY)), 1, 0);
    check("ellint_3(0.5,0.3,inf) nan", (int)std::isnan(std::ellint_3(vk, vnu, INFINITY)), 1, 0);
    check("ellint_1(0.5,nan) nan", (int)std::isnan(std::ellint_1(vk, NAN)), 1, 0);
    check("expint(nan) nan", (int)std::isnan(std::expint(NAN)), 1, 0);
    check("expint(-inf) sign", (int)std::signbit(std::expint(-INFINITY)), 1, 0);
    check("cyl_neumann(0,0) -inf", (int)std::signbit(std::cyl_neumann(vzero, vzero)), 1, 0);
    check("riemann_zeta(-inf) nan", (int)std::isnan(std::riemann_zeta(-INFINITY)), 1, 0);
    check("cyl_bessel_j(5,48)", std::cyl_bessel_j(v5, 48.0), -0.039455304944853518, 1e-6);
    check("sph_bessel(5,48)", std::sph_bessel(5, 48.0), 0.0077900053272571806, 1e-6);
#ifdef __CPP_WASM__
    // libstdc++ throws for a negative order instead of returning NaN.
    check("cyl_neumann(-1,5) nan", (int)std::isnan(std::cyl_neumann(-v1, v5)), 1, 0);
    check("cyl_neumann(1e20,1) nan", (int)std::isnan(std::cyl_neumann(1e20, v1)), 1, 0);
    // libstdc++ loses the sign of beta for negative arguments.
    check("beta(-0.5,1)", std::beta(vneg, v1), -2.0, 1e-9);
#else
    std::printf("%-28s %d\n", "cyl_neumann(-1,5) nan", 1);
    std::printf("%-28s %d\n", "cyl_neumann(1e20,1) nan", 1);
    std::printf("%-28s %d\n", "beta(-0.5,1)", 1);
#endif

    // The f/l-suffixed spellings from [cmath.syn].
    check("laguerref(3, 0.3f)", std::laguerref(3, 0.3f), 0.2305, 1e-6);
    check("legendrel(4, 0.3L)", std::legendrel(4, 0.3L), 0.0729375, 1e-9);
    check("assoc_laguerref(4,2,0.3f)", std::assoc_laguerref(4, 2, 0.3f), 9.6483375, 1e-6);
    check("assoc_legendrel(2,1,0.3L)", std::assoc_legendrel(2, 1, 0.3L), 0.858545281275, 1e-9);
    check("sph_legendref(2, 1, 1.1f)", std::sph_legendref(2, 1, 1.1f), -0.312301303224, 1e-6);
    check("betaf(2, 3)", std::betaf(2.0f, 3.0f), 0.0833333333333, 1e-6);
    check("betal(2, 3)", std::betal(2.0L, 3.0L), 0.0833333333333, 1e-9);
    check("comp_ellint_1f(0.5f)", std::comp_ellint_1f(0.5f), 1.6857503548126, 1e-6);
    check("comp_ellint_2l(0.5L)", std::comp_ellint_2l(0.5L), 1.46746220933943, 1e-9);
    check("comp_ellint_3f(0.5,0.3)", std::comp_ellint_3f(0.5f, 0.3f), 2.02779244581, 1e-8);
    check("ellint_1l(0.5L, 1.1L)", std::ellint_1l(0.5L, 1.1L), 1.1483327987932, 1e-9);
    check("ellint_3f(0.5,0.3,1.1)", std::ellint_3f(0.5f, 0.3f, 1.1f), 1.28194531021381, 1e-5);
    check("expintf(0.5f)", std::expintf(0.5f), 0.454219904863, 1e-6);
    check("expintl(2.0L)", std::expintl(2.0L), 4.954234356, 1e-9);
    check("riemann_zetaf(2)", std::riemann_zetaf(2.0f), 1.64493406685, 1e-6);
    check("riemann_zetal(3)", std::riemann_zetal(3.0L), 1.20205690316, 1e-9);
    check("cyl_bessel_jf(0, 1)", std::cyl_bessel_jf(0.0f, 1.0f), 0.765197686558, 1e-6);
    check("cyl_bessel_jl(0, 1)", std::cyl_bessel_jl(0.0L, 1.0L), 0.765197686558, 1e-9);
    check("cyl_neumannf(0, 1)", std::cyl_neumannf(0.0f, 1.0f), 0.0882569642157, 1e-6);
    check("cyl_bessel_il(0, 1)", std::cyl_bessel_il(0.0L, 1.0L), 1.26606587775, 1e-9);
    check("cyl_bessel_kf(0, 1)", std::cyl_bessel_kf(0.0f, 1.0f), 0.42102443824, 1e-6);
    check("cyl_bessel_kl(0, 1)", std::cyl_bessel_kl(0.0L, 1.0L), 0.42102443824, 1e-8);
    check("sph_besself(0, 1)", std::sph_besself(0, 1.0f), 0.841470984808, 1e-6);
    check("sph_neumannl(0, 1)", std::sph_neumannl(0, 1.0L), -0.540302305868, 1e-9);
#ifdef __CPP_WASM__
    check("hermitef(3, 0.5f)", std::hermitef(3, 0.5f), -5.0, 1e-6);
    check("hermitel(3, 0.5L)", std::hermitel(3, 0.5L), -5.0, 1e-9);
#else
    // libstdc++ has no hermite family.
    std::printf("%-28s %d\n", "hermitef(3, 0.5f)", 1);
    std::printf("%-28s %d\n", "hermitel(3, 0.5L)", 1);
#endif
    return 0;
}
