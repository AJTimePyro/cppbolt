#include <cstdio>
#include <vector>
#include <stdexcept>
#include <type_traits>

int live = 0;
int throw_at = -1;

struct Fragile {
    int id;
    Fragile(int v = 0) : id(v) {
        if (throw_at == 0) throw std::runtime_error("ctor");
        if (throw_at > 0) --throw_at;
        ++live;
    }
    Fragile(const Fragile& o) : id(o.id) {
        if (throw_at == 0) throw std::runtime_error("copy");
        if (throw_at > 0) --throw_at;
        ++live;
    }
    Fragile(Fragile&& o) noexcept : id(o.id) {
        o.id = -1;
        ++live;
    }
    ~Fragile() { --live; }
};

// A copyable type with a throwing move: reallocation must copy, not move.
bool throw_on_move = false;
struct CopyOnRealloc {
    int id;
    explicit CopyOnRealloc(int v) : id(v) {}
    CopyOnRealloc(const CopyOnRealloc& o) : id(o.id) {}
    CopyOnRealloc(CopyOnRealloc&& o) : id(o.id) {
        if (throw_on_move) throw std::runtime_error("move");
    }
    ~CopyOnRealloc() {}
};

// A move-only type whose move throws on the second relocation: reallocation
// fails part way through and must clean up the temporary buffer.
int moves = 0;
bool track_moves = false;
struct ThrowingMoveOnly {
    int id;
    explicit ThrowingMoveOnly(int v) : id(v) { ++live; }
    ThrowingMoveOnly(const ThrowingMoveOnly&) = delete;
    ThrowingMoveOnly(ThrowingMoveOnly&& o) : id(o.id) {
        if (track_moves && ++moves == 2)
            throw std::runtime_error("move");
        ++live;
        o.id = -1;
    }
    ~ThrowingMoveOnly() { --live; }
};

static_assert(!std::is_nothrow_move_constructible<CopyOnRealloc>::value, "move must throw");
static_assert(std::is_copy_constructible<CopyOnRealloc>::value, "copy must work");

int main() {
    std::vector<int> v;
    v.push_back(1);
    try {
        v.at(5);
        printf("at: NO THROW\n");
    } catch (const std::out_of_range& e) {
        printf("at: caught out_of_range\n");
    }

    // A throw part way through vector(n) must destroy the objects built so far.
    throw_at = 2;
    try {
        std::vector<Fragile> a((size_t)5);
        printf("ctor: NO THROW\n");
    } catch (const std::runtime_error& e) {
        printf("ctor: caught %s live=%d\n", e.what(), live);
    }
    throw_at = -1;

    // A copy that throws while growing the vector leaves the original intact.
    {
        std::vector<Fragile> a;
        a.reserve(2);
        a.push_back(Fragile(1));
        a.push_back(Fragile(2));
        Fragile tmp(3);
        throw_at = 0;
        try {
            a.push_back(tmp);
            printf("realloc: NO THROW\n");
        } catch (const std::runtime_error& e) {
            printf("realloc: caught %s size=%d cap=%d id0=%d id1=%d\n", e.what(),
                   (int)a.size(), (int)a.capacity(), a[0].id, a[1].id);
        }
        throw_at = -1;
    }

    // move_if_noexcept must choose the copy constructor here.
    {
        std::vector<CopyOnRealloc> a;
        a.reserve(2);
        a.push_back(CopyOnRealloc(1));
        a.push_back(CopyOnRealloc(2));
        throw_on_move = true;
        a.reserve(8);
        throw_on_move = false;
        printf("copy fallback: size=%d cap=%d id0=%d id1=%d\n",
               (int)a.size(), (int)a.capacity(), a[0].id, a[1].id);
    }

    // A throw in the middle of relocation cleans up and keeps a valid vector.
    {
        std::vector<ThrowingMoveOnly> a;
        a.reserve(2);
        a.push_back(ThrowingMoveOnly(1));
        a.push_back(ThrowingMoveOnly(2));
        int before = live;
        moves = 0;
        track_moves = true;
        try {
            a.reserve(8);
            printf("relocation: NO THROW\n");
        } catch (const std::runtime_error& e) {
            printf("relocation: caught %s live=%d before=%d\n", e.what(), live, before);
        }
        track_moves = false;
        printf("after relocation: size=%d cap=%d\n", (int)a.size(), (int)a.capacity());
        a.clear();
    }
    printf("final live=%d\n", live);
    return 0;
}
