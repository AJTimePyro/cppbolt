#include <cstdio>
#include <new>

int g_class_allocs = 0;
int g_class_frees = 0;
int g_arena_allocs = 0;
int g_fail_frees = 0;

struct Arena {
    unsigned char buf[64];
    int offset;
};

void* operator new(size_t sz, Arena& a) {
    g_arena_allocs += 1;
    void* p = a.buf + a.offset;
    a.offset += static_cast<int>(sz);
    return p;
}

void operator delete(void*, Arena&) noexcept {}

struct Custom {
    int v;
    Custom(int x = 0) : v(x) {}
    void* operator new(size_t sz) {
        g_class_allocs += 1;
        return ::operator new(sz);
    }
    void operator delete(void* p) noexcept {
        g_class_frees += 1;
        ::operator delete(p);
    }
    void* operator new[](size_t sz) {
        g_class_allocs += 10;
        return ::operator new[](sz);
    }
    void operator delete[](void* p) noexcept {
        g_class_frees += 10;
        ::operator delete[](p);
    }
};

struct ThrowingCtor {
    int x;
    ThrowingCtor(int v) : x(v) { throw 1; }
    void* operator new(size_t sz) { return ::operator new(sz); }
    void operator delete(void* p) noexcept {
        g_fail_frees += 1;
        ::operator delete(p);
    }
};

int main() {
    int* p = ::new int(42);
    int buf = 0;
    int* q = ::new (static_cast<void*>(&buf)) int(99);
    int* arr = ::new int[3]{1, 2, 3};
    void* raw = ::operator new(16);
    ::operator delete(raw);
    void* raw_arr = ::operator new[](16);
    ::operator delete[](raw_arr);

    Custom* c1 = new Custom(7);
    delete c1;
    Custom* c2 = ::new Custom(8);
    ::delete c2;

    Custom* ca = new Custom[2];
    delete[] ca;

    Arena arena{{}, 0};
    int* ap = new (arena) int(55);

    try {
        ThrowingCtor* tc = new ThrowingCtor(1);
        (void)tc;
    } catch (int) {
    }

    std::printf("%d %d %d %d %d %d %d %d\n",
                *p,
                *q,
                arr[2],
                g_class_allocs,
                g_class_frees,
                g_arena_allocs,
                *ap,
                g_fail_frees);

    ::delete[] arr;
    ::delete p;
    return 0;
}
