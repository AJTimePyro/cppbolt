constexpr int bad() { return 1 / 0; }

template<int N>
struct T {
    int member = N;
};

// The argument is invalid even though the specialization is never used.
T<bad()> x;

int main() {}
