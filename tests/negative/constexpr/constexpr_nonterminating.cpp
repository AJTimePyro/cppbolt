constexpr int never_ends(int n) { return never_ends(n + 1); }
static_assert(never_ends(0) == 0, "must be rejected");
int main() {}
