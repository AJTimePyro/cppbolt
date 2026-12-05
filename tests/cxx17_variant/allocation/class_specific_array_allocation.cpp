#include <cstdio>
#include <cstdlib>
#include <new>
struct alignas(64) Aligned {
    static void* operator new(std::size_t n, std::align_val_t a) {
        std::printf("class aligned new\n");
        return ::operator new(n, a);
    }
    static void operator delete(void* p, std::align_val_t a) {
        std::printf("class aligned delete\n");
        ::operator delete(p, a);
    }
};
struct Element {
    int value;
    ~Element() { std::printf("destroy %d\n", value); }
    static void operator delete[](void* p) {
        std::printf("class delete[]\n");
        std::free(p);
    }
};
void* operator new[](std::size_t n) { return std::malloc(n); }
void operator delete[](void* p) noexcept {
    std::printf("global delete[]\n");
    std::free(p);
}
struct Placement {
    long value = 5;
    static void* operator new[](size_t n, const int& tag, double ratio) {
        return tag == 8 && ratio == 1.25 ? malloc(n) : nullptr;
    }
    static void operator delete[](void* p) noexcept { free(p); }
};
static bool placement_unwind();
int main() {
    int tag = 8;
    Placement* p = new (tag, 1.25) Placement[2];
    if (!p || p[1].value != 5) return 1;
    delete[] p;
    Aligned* a = new Aligned;
    delete a;
    Element* e = ::new Element[2];
    e[0].value = 1;
    e[1].value = 2;
    ::delete[] e;
    return placement_unwind() ? 0 : 1;
}

struct PlacementTag {
    int* value;
    PlacementTag(int v) : value(new int(v)) {}
    PlacementTag(const PlacementTag& tag) : value(new int(*tag.value)) {}
    ~PlacementTag() { *value = 0; delete value; }
};
static bool placement_deleted;
static void* placement_storage;

void* operator new[](std::size_t n, PlacementTag tag) {
    if (*tag.value != 12) throw 3;
    placement_storage = std::malloc(n);
    return placement_storage;
}
void operator delete[](void* p, PlacementTag tag) noexcept {
    placement_deleted = p == placement_storage && *tag.value == 12;
    std::free(p);
}

struct GlobalPlacement {
    GlobalPlacement() { throw 1; }
    static void operator delete[](void*, PlacementTag) noexcept {}
};

struct UnmatchedPlacement {
    UnmatchedPlacement() { throw 2; }
    static void* operator new[](std::size_t n, int) {
        placement_storage = std::malloc(n);
        return placement_storage;
    }
    static void operator delete[](void*, long) noexcept { placement_deleted = true; }
};

static bool placement_unwind() {
    PlacementTag tag(12);
    try {
        ::new (tag) GlobalPlacement[1];
    } catch (int code) {
        if (code != 1 || !placement_deleted || *tag.value != 12) return false;
    }
    placement_deleted = false;
    try {
        new (7) UnmatchedPlacement[1];
    } catch (int code) {
        std::free(placement_storage);
        return code == 2 && !placement_deleted;
    }
    return false;
}
