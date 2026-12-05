template <auto Value>
struct Any {};

template <template <int> class Family>
struct Use {
    using type = Family<(1LL << 40)>;
};

Use<Any> instantiated;

int main() {}
