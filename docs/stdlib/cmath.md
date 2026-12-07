# `<cmath>` / `<math.h>`

cppbolt provides a C++17 subset of `<cmath>` on top of an embedded `<math.h>`.
The C names live in the global namespace; `<cmath>` adds the `std::` overloads.

## Supported surface

### Constants and types

- `float_t` (`float`) and `double_t` (`double`).
- `HUGE_VAL`, `HUGE_VALF`, `INFINITY`, `NAN`, usable in constant expressions.
- `FP_NAN`, `FP_INFINITE`, `FP_ZERO`, `FP_SUBNORMAL`, `FP_NORMAL`.
- `MATH_ERRNO`, `MATH_ERREXCEPT`, and `math_errhandling == 0`.

### Classification and comparison

`fpclassify`, `isfinite`, `isinf`, `isnan`, `isnormal`, `signbit`, `isgreater`,
`isgreaterequal`, `isless`, `islessequal`, `islessgreater`, `isunordered`.

The classification functions inspect the IEEE-754 bit patterns of `float`
and `double`. `fpclassify` returns `int`; `isfinite`, `isinf`, `isnan`,
`isnormal`, `signbit` and the six comparison predicates return `bool`.
Integral arguments convert to `double`, and the forwarding templates accept
only arithmetic types. Comparisons follow C++17 `[c.math]` promotion: two
`float` operands compare in `float`, while any integer or `double` operand
promotes the computation to `double`. Ordered comparisons return false for
NaN operands, and `isunordered` returns true if either operand is NaN.

### Elementary functions

`sqrt`, `fabs`, `floor`, `ceil` with `float`/`double` overloads, their `f`
suffixes in `<math.h>`, and integral arguments promoted to `double`.

### Transcendental functions

`sin`, `cos`, `tan`, `pow`, `exp`, and `log` have `float` and `double`
overloads, with `sinf`, `cosf`, `tanf`, `powf`, `expf`, and `logf` in
`<math.h>`. Two `float` arguments return `float`; integral or mixed arguments
promote to `double` per C++17 `[c.math]`.

### Rounding, scaling and norms

`round`, `trunc` (plus `roundf`, `truncf`), `frexp`/`frexpf` with `int*`
exponents, `ldexp`/`ldexpf`, two- and three-argument `hypot`, and `hypotf`.

### Absolute value

Integer `std::abs` overloads (`int`, `long`, `long long`) come from
`<cstdlib>`, together with `labs` and `llabs`; `<cmath>` adds `float` and
`double`, and `<math.h>` provides `abs(float)` and `abs(double)` in the global
namespace. Calling `std::abs` with `unsigned int` remains ambiguous, as the
C++ standard requires. Floating results come from `fabs`, so `abs(-0.0)` is
positive zero.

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
  result converts to `float`; a dedicated `f32` import would perform the same
  operations because the JavaScript `Math` functions compute in `double`.
  A program that uses none of these functions imports nothing new, so the
  baseline host ABI is unchanged. Running a program that uses them requires a
  host that provides these imports.
- For finite nonzero inputs, `roundf` uses `round(double)` and `frexpf` uses
  `frexp(double, int*)`. The rounded integer and normalized fraction each fit
  exactly in a `float`. For zero, infinity, and NaN, each function returns its
  input, and `frexpf` also writes an exponent of zero.
- Two-argument `hypot` scales by the larger magnitude before squaring.
  Three-argument `hypot` scales all arguments by the exponent of the largest,
  so the sum of squares cannot overflow or underflow, and rescales with a
  single rounding. Its mixed-type overload converts all three arguments to
  `double`.
- `ldexp` adjusts the exponent of the bit pattern directly. Results in the
  subnormal range come from one multiplication by `2^-1022`, so they round
  exactly once.

## Numerical and error behavior

- NaN, infinity and signed-zero results follow IEEE-754, matching native
  C++17 for the tested cases.
- Differential fixtures compare against `g++`/`clang++` output. Exact-value
  cases cover special values; finite transcendental results are compared at
  printed precision because libm implementations may differ in the last unit
  in the last place.
- cppbolt does not set `errno` and does not raise floating-point exceptions.
  Domain and range errors produce NaN or infinity as IEEE-754 specifies, and
  `math_errhandling` is `0` to agree with that behavior.

## Target limitations

`long double` has the same binary64 representation as `double`, so its
overloads, `l` suffixes and constants (`HUGE_VALL`) are provided but add no
precision. Deferred or unsupported:
`fma`, C++17 special functions, and the rest of the C math families (`acos`,
`asin`, `atan`, `atan2`, `sinh`, `cosh`, `tanh`, `log10`, `log2`, `cbrt`,
`expm1`, `log1p`, and others). `__cpp_lib_math_special_functions` stays
undefined.

## Tests

- `tests/stdlib/cmath/cmath_abs_headers.cpp`
- `tests/stdlib/cmath/cmath_basic.cpp`
- `tests/stdlib/cmath/cmath_classify.cpp`
- `tests/stdlib/cmath/cmath_core.cpp`
- `tests/stdlib/cmath/cmath_float_transcendental.cpp`
- `tests/stdlib/cmath/cmath_lookup.cpp`
- `tests/stdlib/cmath/cmath_long_double.cpp`
- `tests/stdlib/cmath/cmath_promote.cpp`
- `tests/stdlib/cmath/cmath_round_scale.cpp`
- `tests/stdlib/cmath/cmath_shadow.cpp`
- `tests/stdlib/cmath/cmath_transcendental.cpp`

Matching structural variants live under `tests/stdlib_variant/cmath/`.
