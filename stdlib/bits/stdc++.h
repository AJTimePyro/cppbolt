#ifndef _MINI_STL_BITS_STDCPP_H_
#define _MINI_STL_BITS_STDCPP_H_

// GCC convenience header adapted for cppbolt: includes all C++17 headers
// currently implemented in cppbolt. Unimplemented headers are commented out
// below with the reason they are excluded.

// C compatibility headers
// #include <cassert>   // Not yet implemented in cppbolt
// #include <cctype>    // Not yet implemented in cppbolt
#include <cerrno>
#include <cfenv>
#include <cfloat>
// #include <cinttypes> // Not yet implemented in cppbolt (requires <cstdint>)
// #include <ciso646>   // Not yet implemented in cppbolt (no-op in C++)
#include <climits>
// #include <clocale>   // Not yet implemented in cppbolt (no locale runtime)
#include <cmath>
// #include <csetjmp>   // Not yet implemented in cppbolt (no setjmp/longjmp in Wasm)
// #include <csignal>   // Not yet implemented in cppbolt (no POSIX signals in Wasm)
// #include <cstdalign> // Not yet implemented in cppbolt
// #include <cstdarg>   // Not yet implemented in cppbolt (<stdarg.h> exists, no <cstdarg> wrapper)
// #include <cstdbool>  // Not yet implemented in cppbolt
#include <cstddef>
// #include <cstdint>   // Not yet implemented in cppbolt
#include <cstdio>
#include <cstdlib>
// #include <cstring>   // Not yet implemented in cppbolt (<string.h> exists, no <cstring> wrapper)
// #include <ctgmath>   // Not yet implemented in cppbolt
// #include <ctime>     // Not yet implemented in cppbolt (no clock/time runtime)
// #include <cuchar>    // Not yet implemented in cppbolt (no char16_t/char32_t runtime)
// #include <cwchar>    // Not yet implemented in cppbolt (_LIBCPP_HAS_WIDE_CHARACTERS == 0)
// #include <cwctype>   // Not yet implemented in cppbolt (_LIBCPP_HAS_WIDE_CHARACTERS == 0)

// C++ headers
#include <algorithm>
// #include <any>              // Not yet implemented in cppbolt
#include <array>
// #include <atomic>           // Not yet implemented in cppbolt (single-threaded Wasm)
// #include <bitset>           // Not yet implemented in cppbolt
// #include <chrono>           // Not yet implemented in cppbolt
// #include <codecvt>          // Not yet implemented in cppbolt (no wide-char/locale runtime)
// #include <complex>          // Not yet implemented in cppbolt
// #include <condition_variable> // Not yet implemented in cppbolt (single-threaded Wasm)
// #include <deque>            // Not yet implemented in cppbolt
#include <exception>
// #include <filesystem>       // Not yet implemented in cppbolt (no filesystem runtime)
// #include <forward_list>     // Not yet implemented in cppbolt
// #include <fstream>          // Not yet implemented in cppbolt (no filesystem runtime)
#include <functional>
// #include <future>           // Not yet implemented in cppbolt (single-threaded Wasm)
#include <initializer_list>
#include <iomanip>
// #include <ios>              // Not yet implemented in cppbolt (bundled inside <iostream>)
// #include <iosfwd>           // Not yet implemented in cppbolt (bundled inside <iostream>)
#include <iostream>
// #include <istream>          // Not yet implemented in cppbolt (bundled inside <iostream>)
#include <iterator>
#include <limits>
// #include <list>             // Not yet implemented in cppbolt
// #include <locale>           // Not yet implemented in cppbolt (no locale runtime)
#include <map>
#include <memory>
#include <memory_resource>
// #include <mutex>            // Not yet implemented in cppbolt (single-threaded Wasm)
#include <new>
// #include <numeric>          // Not yet implemented in cppbolt
// #include <optional>         // Not yet implemented in cppbolt
// #include <ostream>          // Not yet implemented in cppbolt (bundled inside <iostream>)
// #include <queue>            // Not yet implemented in cppbolt
// #include <random>           // Not yet implemented in cppbolt
// #include <ratio>            // Not yet implemented in cppbolt
// #include <regex>            // Not yet implemented in cppbolt
// #include <scoped_allocator> // Not yet implemented in cppbolt
#include <set>
// #include <shared_mutex>     // Not yet implemented in cppbolt (single-threaded Wasm)
// #include <sstream>          // Not yet implemented in cppbolt
// #include <stack>            // Not yet implemented in cppbolt
#include <stdexcept>
// #include <streambuf>        // Not yet implemented in cppbolt
#include <string>
// #include <string_view>      // Not yet implemented in cppbolt
// #include <system_error>     // Not yet implemented in cppbolt
// #include <thread>           // Not yet implemented in cppbolt (single-threaded Wasm)
#include <tuple>
#include <type_traits>
// #include <typeindex>        // Not yet implemented in cppbolt
// #include <typeinfo>         // Not yet implemented in cppbolt
// #include <unordered_map>    // Not yet implemented in cppbolt
// #include <unordered_set>    // Not yet implemented in cppbolt
#include <utility>
// #include <valarray>         // Not yet implemented in cppbolt
// #include <variant>          // Not yet implemented in cppbolt
#include <vector>

#endif
