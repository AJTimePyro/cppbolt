#include <cstdio>

// A repeated diamond: every level inherits the previous one twice, so L0 has
// 2^16 subobjects. Lifecycle and base-path walks must stay memoized.
struct L0 {
    int v;
};
struct L1a : L0 {};
struct L1b : L0 {};
struct L1 : L1a, L1b {};
struct L2a : L1 {};
struct L2b : L1 {};
struct L2 : L2a, L2b {};
struct L3a : L2 {};
struct L3b : L2 {};
struct L3 : L3a, L3b {};
struct L4a : L3 {};
struct L4b : L3 {};
struct L4 : L4a, L4b {};
struct L5a : L4 {};
struct L5b : L4 {};
struct L5 : L5a, L5b {};
struct L6a : L5 {};
struct L6b : L5 {};
struct L6 : L6a, L6b {};
struct L7a : L6 {};
struct L7b : L6 {};
struct L7 : L7a, L7b {};
struct L8a : L7 {};
struct L8b : L7 {};
struct L8 : L8a, L8b {};
struct L9a : L8 {};
struct L9b : L8 {};
struct L9 : L9a, L9b {};
struct L10a : L9 {};
struct L10b : L9 {};
struct L10 : L10a, L10b {};
struct L11a : L10 {};
struct L11b : L10 {};
struct L11 : L11a, L11b {};
struct L12a : L11 {};
struct L12b : L11 {};
struct L12 : L12a, L12b {};
struct L13a : L12 {};
struct L13b : L12 {};
struct L13 : L13a, L13b {};
struct L14a : L13 {};
struct L14b : L13 {};
struct L14 : L14a, L14b {};
struct L15a : L14 {};
struct L15b : L14 {};
struct L15 : L15a, L15b {};
struct L16a : L15 {};
struct L16b : L15 {};
struct L16 : L16a, L16b {};

int main() {
    L16 x;
    L16 y = x;
    L16 *p = &y;
    std::printf("%d\n", p == nullptr ? 1 : 0);
}
