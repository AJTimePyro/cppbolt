#include <cstdio>

struct BoolProxy {
    bool* p;
    BoolProxy& operator=(bool v) {
        *p = v;
        return *this;
    }
    operator bool() const { return *p; }
};

struct FreeIt {
    bool* p;
};
BoolProxy operator*(FreeIt it) { return BoolProxy{it.p}; }

struct MemberIt {
    bool* p;
    BoolProxy operator*() { return BoolProxy{p}; }
};

int main() {
    bool b = false;
    FreeIt it{&b};
    *it = true;
    std::printf("free_assign=%d\n", (int)b);

    bool v = *it;
    std::printf("free_read=%d\n", (int)v);

    bool b2 = false;
    MemberIt im{&b2};
    *im = true;
    std::printf("member_assign=%d\n", (int)b2);

    for (int i = 0; i < 20000000; ++i) {
        *it = (i & 1) != 0;
        bool t = *it;
        if ((i & 1) != 0 && !t) {
            std::printf("loop_mismatch=%d\n", i);
            return 1;
        }
    }
    std::printf("loop_done=%d\n", (int)b);
    return 0;
}
