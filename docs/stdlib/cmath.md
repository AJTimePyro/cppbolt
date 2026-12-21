# `<cmath>` / `<math.h>`

cppbolt provides the full C++17 `<cmath>` on top of an embedded `<math.h>`:
all 57 ordinary C math families and all 21 `[sf.cmath]` mathematical special
functions, scoped to C++17. The C names live in the global namespace;
`<cmath>` adds the `std::` overloads. The embedded `<math.h>` is a C++ header
for cppbolt's C++ frontend, which is also how cppbolt compiles C sources; it is
not a standalone C11 `<math.h>`.

## Supported surface

### Constants and types

- `float_t` (`float`) and `double_t` (`double`).
- `HUGE_VAL`, `HUGE_VALF`, `HUGE_VALL`, `INFINITY`, `NAN`, usable in constant
  expressions.
- `FP_NAN`, `FP_INFINITE`, `FP_ZERO`, `FP_SUBNORMAL`, `FP_NORMAL`.
- `FP_ILOGB0` and `FP_ILOGBNAN` (both `INT_MIN`, matching glibc).
- `MATH_ERRNO`, `MATH_ERREXCEPT`, and `math_errhandling == MATH_ERRNO`.
- `__cpp_lib_hypot` and `__cpp_lib_math_special_functions` (`201603L` each),
  defined by `<cmath>`.

### Classification and comparison

`fpclassify`, `isfinite`, `isinf`, `isnan`, `isnormal`, `signbit`, `isgreater`,
`isgreaterequal`, `isless`, `islessequal`, `islessgreater`, `isunordered`.

The classification functions inspect the IEEE-754 bit patterns of `float`,
`double` and `long double` (binary64 here). `fpclassify` returns `int`;
`isfinite`, `isinf`, `isnan`, `isnormal`, `signbit` and the six comparison
predicates return `bool`. Integral arguments convert to `double`, and the
forwarding templates accept only arithmetic types. Comparisons follow C++17
`[c.math]` promotion: two `float` operands compare in `float`, a `long double`
operand promotes the computation to `long double`, and otherwise any integer
or `double` operand promotes it to `double`. Ordered comparisons return false
for NaN operands, and `isunordered` returns true if either operand is NaN.

### Elementary functions

`sqrt`, `fabs`, `floor`, `ceil` with `float`, `double` and `long double`
overloads, their `f`/`l` suffixes in `<math.h>` (`sqrtf`, `sqrtl`, ...), and
integral arguments promoted to `double`.

### Transcendental functions

`sin`, `cos`, `tan`, `pow`, `exp`, and `log` have `float`, `double` and
`long double` overloads, with `sinf`, `sinl`, `powf`, `powl` and the other
suffixed names in `<math.h>`. Two `float` arguments return `float`; a
`long double` argument returns `long double`; integral or other mixed
arguments promote to `double` per C++17 `[c.math]`.

### Rounding, scaling and norms

`round`, `trunc` (plus their `f`/`l` suffixes), `frexp` with `int*` exponents,
`ldexp`, two- and three-argument `hypot`, each with `float`, `double` and
`long double` overloads.

`nearbyint`, `rint`, `lrint`, `llrint`, `lround` and `llround` are provided
with `float`, `double` and `long double` overloads, `f`/`l` suffixes and
integral-argument overloads. `nearbyint`, `rint`, `lrint` and `llrint` follow
the rounding mode set with `fesetround` (`FE_TONEAREST` rounds to nearest with
ties to even, `FE_DOWNWARD` floors, `FE_UPWARD` ceils and `FE_TOWARDZERO`
truncates); `lround` and `llround` always round halfway cases away from zero.
`rint` cannot raise `FE_INEXACT` here, so it behaves exactly like
`nearbyint`. Integer conversions are range-checked before the cast: a NaN,
infinity or out-of-range value yields the minimum value of the return type and
sets `errno` to `EDOM` instead of trapping.

### Bit-manipulation families

`copysign`, `fdim`, `fmax`, `fmin`, `fmod`, `modf`, `ilogb`, `logb`, `scalbn`,
`scalbln`, `nextafter`, `nexttoward`, `nan`, with `f`/`l` suffixes,
`float`/`double`/`long double` overloads and promoted templates. `copysign` uses the
WebAssembly sign-copy instruction. `fmax`/`fmin` return the non-NaN argument
when exactly one is NaN and follow the signed-zero rules of C11 Annex F.
`ilogb(0)` returns `FP_ILOGB0`, `ilogb(NaN)` returns `FP_ILOGBNAN` and
`ilogb(inf)` returns `INT_MAX`, each with `EDOM`. `modf` writes through
`float*`, `double*` or `long double*`, preserving the sign of zero parts.
`nexttoward` takes a `long double` direction argument, as C11 requires.
`nan(tag)` returns a quiet NaN; cppbolt has one NaN payload per width, so the
tag string is ignored.

### Further elementary families

`acos`, `asin`, `atan`, `atan2`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh`,
`atanh`, `exp2`, `expm1`, `log10`, `log2`, `log1p`, `cbrt`, `erf`, `erfc`,
`tgamma` and `lgamma`, with `f`/`l` suffixes, `float`/`double`/`long double`
overloads and promoted templates. These use pure-WebAssembly ports of musl 1.2.5
algorithms (MIT) rather than new host imports, so modules stay portable across
WebAssembly runtimes. `exp2` and `log2` reuse the existing `pow`/`log`
imports. `acosh` below 1, `atanh` outside `[-1, 1]`, `asin`/`acos` outside
`[-1, 1]` and `log1p` below -1 set `EDOM`; `atanh(±1)` and `log1p(-1)` set
`ERANGE`.

### Special functions

The C++17 `[sf.cmath]` mathematical special functions are all provided:
`assoc_laguerre`, `assoc_legendre`, `beta`, `comp_ellint_1`, `comp_ellint_2`,
`comp_ellint_3`, `cyl_bessel_i`, `cyl_bessel_j`, `cyl_bessel_k`,
`cyl_neumann`, `ellint_1`, `ellint_2`, `ellint_3`, `expint`, `hermite`,
`laguerre`, `legendre`, `riemann_zeta`, `sph_bessel`, `sph_legendre` and
`sph_neumann`, so `<cmath>` defines
`__cpp_lib_math_special_functions == 201603L`. Each family has `float`,
`double` and `long double` overloads, the `f`/`l`-suffixed spellings from
`[cmath.syn]` (`hermitef`, `betal`, ...) and the `[sf.cmath]` promotion
template; order and degree parameters are `unsigned int`. The algorithms are
series, continued fractions, Euler-Maclaurin sums and Carlson symmetric
elliptic integrals, computed in `double`. `expint(x)` is the exponential integral
`Ei(x)` (negative for negative arguments, `-inf` at zero), matching
libstdc++.

### Error reporting and floating-point environment

`<errno.h>` / `<cerrno>` provide `errno`, `EDOM`, `ERANGE` and `EILSEQ`, and
`<fenv.h>` / `<cfenv>` provide the rounding-mode and exception-flag interface
(`fegetround`, `fesetround`, `fegetenv`, `fesetenv`, `feholdexcept`,
`feupdateenv`, `feclearexcept`, `fetestexcept`, `feraiseexcept`,
`fegetexceptflag`, `fesetexceptflag`, `FE_TONEAREST`, `FE_DOWNWARD`,
`FE_UPWARD`, `FE_TOWARDZERO`, `FE_ALL_EXCEPT` and `FE_DFL_ENV`).

The math functions report domain, pole and range errors through `errno`, as
C11 §7.12.1 specifies: `sqrt` of a negative value, `log` of a negative value,
`pow` of a negative base with a non-integer exponent, and `sin`/`cos`/`tan` of
an infinity set `EDOM`; `log(0)`, `exp` overflow or underflow to zero, `pow`
pole/overflow/underflow, `ldexp` overflow or underflow to zero, and `hypot`
overflow set `ERANGE`. Results keep their IEEE-754 values (NaN, infinity,
zero). WebAssembly has no floating-point exception status register, so
`MATH_ERREXCEPT` is not advertised, every `FE_*` exception flag is zero, and
`fetestexcept` always returns zero.

### Absolute value

Integer `std::abs` overloads (`int`, `long`, `long long`) come from
`<cstdlib>`, together with `labs` and `llabs`; `<cmath>` adds `float`, `double`
and `long double`, and `<math.h>` provides `abs(float)`, `abs(double)` and
`abs(long double)` in the global namespace. Calling `std::abs` with
`unsigned int` remains ambiguous, as the C++ standard requires. Floating
results come from `fabs`, so `abs(-0.0)` is positive zero.

## Backend and provenance

- `sqrt`, `fabs`, `floor` and `ceil` lower directly to the WebAssembly float
  instructions (`f32`/`f64` variants).
- Classification and scaling use WebAssembly reinterpret instructions to read
  or write IEEE-754 bit patterns. Native builds of the embedded header use
  `__builtin_bit_cast` for these conversions.
- `sin`, `cos`, `tan`, `pow`, `exp` and `log` are narrow host imports
  (`math_sin`, `math_cos`, `math_tan`, `math_pow`, `math_exp`, `math_log`)
  that the shared TypeScript host in `npm/src/host.ts` binds directly to
  JavaScript `Math` functions. The C++ `pow` wrapper returns `1` for
  `pow(1, y)` and `pow(-1, ±inf)`.
  The `float` variants reuse these imports and round once when the `double`
  result converts to `float`, and the `long double` overloads narrow to
  `double`; a dedicated `f32` import would perform the same operations because
  the JavaScript `Math` functions compute in `double`. A program that uses
  none of these functions imports nothing new, so the baseline host ABI is
  unchanged. Running a program that uses them requires a host that provides
  these imports.
- The remaining ordinary families (`fmod`, `fma`, `remainder`, `erf`,
  `tgamma`, `acos`, `sinh`, `expm1`, `cbrt`, ...) are pure-WebAssembly ports of
  musl 1.2.5 and fdlibm algorithms in `stdlib/detail/math/`, with the upstream
  notices kept. They add no host imports. Every `float`/`long double` variant
  computes through the `double` implementation, so a `long double` result has
  binary64 precision.
- For finite nonzero inputs, `roundf` uses `round(double)` and `frexpf` uses
  `frexp(double, int*)`. The rounded integer and normalized fraction each fit
  exactly in a `float`. For zero, infinity, and NaN, each function returns its
  input, and `frexpf` also writes an exponent of zero.
- Two-argument `hypot` scales by the larger magnitude before squaring.
  Three-argument `hypot` scales all arguments by the exponent of the largest,
  so the sum of squares cannot overflow or underflow, and rescales with a
  single rounding. Its mixed-type overload promotes all three arguments per
  `[c.math]`.
- `ldexp` adjusts the exponent of the bit pattern directly. Results in the
  subnormal range come from one multiplication by `2^-1022`, so they round
  exactly once.
- The rounding mode is software state: WebAssembly arithmetic always rounds
  to nearest, so `fesetround` only affects the library rounding functions,
  not the `+`, `-`, `*`, `/` operators. `floor` and `ceil` normalize the sign
  of a zero result to the sign of the operand, so they stay independent of
  the rounding mode.

## Numerical and error behavior

- NaN, infinity and signed-zero results follow IEEE-754, matching native
  C++17 for the tested cases.
- Differential fixtures compare against `g++`/`clang++` output. Exact-value
  cases cover special values; finite transcendental results are compared at
  printed precision because libm implementations may differ in the last unit
  in the last place.
- cppbolt reports errors through `errno` (`math_errhandling` is
  `MATH_ERRNO`) and cannot raise floating-point exceptions. Domain and range
  errors still produce NaN or infinity as IEEE-754 specifies.

## Target limitations

Standalone C11 `<math.h>` is not a target. The embedded header is a C++
header with overloads, templates and `bool`, and cppbolt compiles C sources
through its C++ frontend.

`long double` has the same binary64 representation as `double`, so its
overloads, `l` suffixes and constants (`HUGE_VALL`) are provided but add no
precision. `fma` computes one correctly rounded product-sum for `double` and
`float`; the `long double` form narrows to `double`. Bessel and spherical
functions are accurate to roughly `1e-6` relative for ordinary orders and
arguments; for very large orders near `x ~ nu`, where the asymptotic
expansion is marginal, the error can reach about `1e-3`. Elliptic integrals
of the third kind are accurate to roughly `1e-9`. Tests use documented
tolerances rather than bit-exact comparisons. `hermite` is not provided by
libstdc++, so its differential tests check closed forms in guest code only.

## Tests

- `tests/stdlib/cmath/cmath_abs_headers.cpp`
- `tests/stdlib/cmath/cmath_basic.cpp`
- `tests/stdlib/cmath/cmath_classify.cpp`
- `tests/stdlib/cmath/cmath_core.cpp`
- `tests/stdlib/cmath/cmath_errno.cpp`
- `tests/stdlib/cmath/cmath_errno_float.cpp`
- `tests/stdlib/cmath/cmath_fenv.cpp`
- `tests/stdlib/cmath/cmath_float_transcendental.cpp`
- `tests/stdlib/cmath/cmath_libm.cpp`
- `tests/stdlib/cmath/cmath_limits.cpp`
- `tests/stdlib/cmath/cmath_lookup.cpp`
- `tests/stdlib/cmath/cmath_long_double.cpp`
- `tests/stdlib/cmath/cmath_more_bits.cpp`
- `tests/stdlib/cmath/cmath_promote.cpp`
- `tests/stdlib/cmath/cmath_round_int.cpp`
- `tests/stdlib/cmath/cmath_round_modes.cpp`
- `tests/stdlib/cmath/cmath_round_scale.cpp`
- `tests/stdlib/cmath/cmath_shadow.cpp`
- `tests/stdlib/cmath/cmath_special_functions.cpp`
- `tests/stdlib/cmath/cmath_transcendental.cpp`
- `tests/stdlib/cmath/cmath_transcendental_more.cpp`
- `tests/stdlib/cmath/rounding_evidence.cpp`

Matching structural variants live under `tests/stdlib_variant/cmath/`.
