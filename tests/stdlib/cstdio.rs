//! `<cstdio>` `std::snprintf` and `std::vsnprintf` tests on WebAssembly.

use crate::common::run;

#[test]
fn cstdio_snprintf_and_vsnprintf() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
#include <cstdarg>
#include <climits>

static int my_vsnprintf(char* buf, std::size_t n, const char* fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = std::vsnprintf(buf, n, fmt, ap);
    va_end(ap);
    return r;
}

static void check(const char* label, int ret, const char* buf) {
    std::printf("%s:%d:%s\n", label, ret, buf);
}

int main() {
    char buf[128];
    int r;

    r = std::snprintf(nullptr, 0, "hello %d", 42);
    std::printf("null0:%d\n", r);

    char small[4];
    small[0] = 'X';
    small[1] = 'X';
    small[2] = 'X';
    small[3] = 'X';
    r = std::snprintf(small, 4, "abcdef");
    std::printf("trunc:%d:%s:%d\n", r, small, (int)small[3]);

    r = std::snprintf(small, 1, "abcdef");
    std::printf("trunc1:%d:%d\n", r, (int)small[0]);

    r = std::snprintf(buf, sizeof(buf), "%d %i %u %o %x %X %c %s %%",
                      -7, 12, 3000000000u, 63u, 0xdeadbeefu, 0x2fau, 'Z', "ok");
    check("specs", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%p", (void*)0);
    check("ptr0", r, buf);
    r = std::snprintf(buf, sizeof(buf), "%p", (void*)0x1234);
    check("ptr", r, buf);

    r = std::snprintf(buf, sizeof(buf), "[%5d][%-5d][%05d][%+d][% d][%#x][%#X][%#o][%#x]",
                      42, 42, 42, 42, 42, 26, 26, 8, 0);
    check("flags", r, buf);

    r = std::snprintf(buf, sizeof(buf), "[%*.*s][%*d][%.4d][%.0d]",
                      6, 3, "abcdef", -4, 9, 7, 0);
    check("wp", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%hhd %hhu %hd %hu %ld %lu %lld %llu",
                      (int)(signed char)-5, (int)(unsigned char)250,
                      (int)(short)-1234, (int)(unsigned short)65000,
                      -100000L, 100000UL,
                      -9000000000LL, 9000000000ULL);
    check("len", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%d", INT_MIN);
    check("intmin", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%.2f %.2f %.2f", 3.14159, -0.5, 0.0);
    check("flt_f", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%.2e %.2E", 1234.5, -0.0025);
    check("flt_e", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%g %G %g %g", 12.5, 1000000.0, 0.00001, 0.0);
    check("flt_g", r, buf);

    double zero = 0.0;
    double one = 1.0;
    double pos_inf = one / zero;
    double neg_inf = -one / zero;
    double nan_val = zero / zero;
    r = std::snprintf(buf, sizeof(buf), "%f %F %f", pos_inf, neg_inf, nan_val);
    check("flt_sp", r, buf);

    r = my_vsnprintf(buf, sizeof(buf), "v:%d:%s:%.1f", 99, "hi", 2.5);
    check("vsn", r, buf);

    double sub = 1e-310;
    r = std::snprintf(buf, sizeof(buf), "%.2e %g", sub, sub);
    std::printf("sub:%d:%s\n", r, buf);

    r = std::snprintf(nullptr, 0, "%.200f", 1.5);
    std::printf("f200:%d\n", r);

    char non_nul[3] = { 'A', 'B', 'C' };
    r = std::snprintf(buf, sizeof(buf), "%.3s", non_nul);
    check("s3", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%.2g", 99.9);
    check("g99", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%#.4o", 8u);
    check("o4", r, buf);

    std::size_t sz = 12345;
    r = std::snprintf(buf, sizeof(buf), "%zu", sz);
    check("zu", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%.2e", 1.23e20);
    check("big_e", r, buf);

    r = std::snprintf(nullptr, 0, "%.150g", 1.5);
    std::printf("g150:%d\n", r);

    r = std::snprintf(buf, sizeof(buf), "%*d", -2147483647 - 1, 7);
    check("wmin", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%.2f", 1.23e20);
    check("big_f", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%.2g %.2g %.1g", 1.29, 9.99, 0.000099);
    check("g_round", r, buf);

    r = std::snprintf(buf, sizeof(buf), "%06.1f %#.0f %#.0o %.0e", -1.2, 3.0, 0u, 0.0);
    check("fmt_edge", r, buf);

    long long llmin = -9223372036854775807LL - 1LL;
    r = std::snprintf(buf, sizeof(buf), "%lld", llmin);
    check("llmin", r, buf);

    r = std::snprintf(nullptr, 0, "%9999999999.9999999999d", 5);
    std::printf("wsat:%d\n", r);

    r = std::snprintf(nullptr, 0, "%*d", 2147483647, 7);
    std::printf("wmax:%d\n", r);

    r = std::snprintf(nullptr, 0, "%.*f", 2147483647, 1.5);
    std::printf("pmax:%d\n", r);

    r = std::snprintf(buf, sizeof(buf), "%#.2g %#.1g", 1.0, 2.0);
    check("galt", r, buf);

    return 0;
}"#)?;
    assert_eq!(
        out,
        "null0:8\n\
         trunc:6:abc:0\n\
         trunc1:6:0\n\
         specs:39:-7 12 3000000000 77 deadbeef 2FA Z ok %\n\
         ptr0:5:(nil)\n\
         ptr:6:0x1234\n\
         flags:51:[   42][42   ][00042][+42][ 42][0x1a][0X1A][010][0]\n\
         wp:22:[   abc][9   ][0007][]\n\
         len:56:-5 250 -1234 65000 -100000 100000 -9000000000 9000000000\n\
         intmin:11:-2147483648\n\
         flt_f:15:3.14 -0.50 0.00\n\
         flt_e:18:1.23e+03 -2.50E-03\n\
         flt_g:18:12.5 1E+06 1e-05 0\n\
         flt_sp:12:inf -INF nan\n\
         vsn:11:v:99:hi:2.5\n\
         sub:16:1.00e-310 1e-310\n\
         f200:202\n\
         s3:3:ABC\n\
         g99:5:1e+02\n\
         o4:4:0010\n\
         zu:5:12345\n\
         big_e:8:1.23e+20\n\
         g150:3\n\
         wmin:1:7\n\
         big_f:8:1.23e+20\n\
         g_round:13:1.3 10 0.0001\n\
         fmt_edge:17:-001.2 3. 0 0e+00\n\
         llmin:20:-9223372036854775808\n\
         wsat:100000\n\
         wmax:100000\n\
         pmax:100002\n\
         galt:6:1.0 2.\n"
    );
    Ok(())
}
