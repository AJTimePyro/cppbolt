#include <cmath>
#include <cstdio>

static void check(const char* name, double value, double reference, double tolerance) {
    bool ok = std::fabs(value - reference) <= tolerance * std::fabs(reference);
    std::printf("%-26s %d\n", name, (int)ok);
}

int main() {
    // The f/l-suffixed spellings and different orders than the main fixture.
    check("betaf(0.5, 1.5)", std::betaf(0.5f, 1.5f), 1.57079632679, 1e-6);
    check("betal(3, 0.5)", std::betal(3.0L, 0.5L), 1.06666666667, 1e-9);
    check("laguerref(4, 0.5f)", std::laguerref(4, 0.5f), 0.3984375, 1e-6);
    check("legendrel(5, 0.5L)", std::legendrel(5, 0.5L), -0.08984375, 1e-9);
    check("assoc_laguerrel(3,1,0.5)", std::assoc_laguerrel(3, 1, 0.5L), -0.578125, 1e-9);
    check("assoc_legendref(3,1,0.5f)", std::assoc_legendref(3, 1, 0.5f), -1.29903810568, 1e-6);
    check("sph_legendrel(1,1,0.5)", std::sph_legendrel(1, 1, 0.5L), -0.276944190393, 1e-9);

    check("comp_ellint_1f(0.25f)", std::comp_ellint_1f(0.25f), 1.59624222213, 1e-6);
    check("comp_ellint_2f(0.25f)", std::comp_ellint_2f(0.25f), 1.53075714399, 1e-6);
    check("comp_ellint_3l(0.25,0.5)", std::comp_ellint_3l(0.25L, 0.5L), 2.02361207483, 1e-8);
    check("ellint_1f(0.25,0.5)", std::ellint_1f(0.25f, 0.5f), 0.505086901872, 1e-6);
    check("ellint_2f(0.25,0.5)", std::ellint_2f(0.25f, 0.5f), 0.496891299651, 1e-6);
    check("ellint_3l(0.25,0.5,0.5)", std::ellint_3l(0.25L, 0.5L, 0.5L), 0.522401252879, 1e-8);

    check("expintf(1)", std::expintf(1.0f), 1.89511781636, 1e-6);
    check("expintl(-0.5)", std::expintl(-0.5L), -0.559773594776, 1e-9);
    check("riemann_zetaf(4)", std::riemann_zetaf(4.0f), 1.08232323371, 1e-6);
    check("riemann_zetal(-3)", std::riemann_zetal(-3.0L), 0.00833333333333, 1e-9);
    check("riemann_zetal(1.5)", std::riemann_zetal(1.5L), 2.61237534869, 1e-9);

    check("cyl_bessel_jf(1, 1)", std::cyl_bessel_jf(1.0f, 1.0f), 0.440050585745, 1e-6);
    check("cyl_bessel_jl(2, 3)", std::cyl_bessel_jl(2.0L, 3.0L), 0.486091260586, 1e-8);
    check("cyl_neumannf(1, 1)", std::cyl_neumannf(1.0f, 1.0f), -0.781212821301, 1e-6);
    check("cyl_neumannl(2, 3)", std::cyl_neumannl(2.0L, 3.0L), -0.160400393485, 1e-8);
    check("cyl_bessel_if(1, 1)", std::cyl_bessel_if(1.0f, 1.0f), 0.565159103992, 1e-6);
    check("cyl_bessel_il(2, 3)", std::cyl_bessel_il(2.0L, 3.0L), 2.24521244093, 1e-9);
    check("cyl_bessel_kf(1, 1)", std::cyl_bessel_kf(1.0f, 1.0f), 0.601907230198, 1e-6);
    check("cyl_bessel_kl(2, 3)", std::cyl_bessel_kl(2.0L, 3.0L), 0.0615104584717, 1e-8);
    check("sph_besself(1, 2)", std::sph_besself(1, 2.0f), 0.43539777498, 1e-6);
    check("sph_bessell(3, 2)", std::sph_bessell(3, 2.0L), 0.189429914539, 1e-8);
    check("sph_neumannf(1, 2)", std::sph_neumannf(1, 2.0f), -0.350612004277, 1e-6);
    check("sph_neumannl(3, 2)", std::sph_neumannl(3, 2.0L), -2.44102915035, 1e-8);

    return 0;
}
