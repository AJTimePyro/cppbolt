#include <cstdio>

struct It {
    int* p;
    int operator*() const { return *p; }
};
struct Payload {
    int marker;
    int* ptr;
    operator int() const { return marker; }
};
struct ItPayload {
    int* p;
    Payload operator*() const { return Payload{*p, p}; }
};

static bool by_value(int a, int b) { return a == b; }
static bool by_ref(int a, const int& b) { return a == b; }
struct Reader {
    template <class T> bool operator()(int a, const T& b) const { return a == b; }
};
template <class I> static bool through(I it, Reader f) { return f(73, *it); }
template <class I> static bool payload_marker(I it) {
    Payload p = *it;
    static_cast<void>(p);
    return static_cast<int>(*it) == 73;
}

int main() {
    int v = 73;
    It it{&v};
    Reader r;
    bool basic = by_value(73, *it) && by_ref(73, *it)
        && r(73, *it) && through(it, r);
    ItPayload pit{&v};
    bool object = payload_marker(pit) && (static_cast<int>(*pit) == 73);
    std::printf("prvalue_ref=%d%d\n", basic ? 1 : 0, object ? 1 : 0);
    return 0;
}
