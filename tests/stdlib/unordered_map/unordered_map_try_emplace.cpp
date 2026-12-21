#include <cstdio>
#include <string>
#include <unordered_map>
#include <utility>

struct Counted {
    static int def;
    static int copy;
    static int move;
    static int arg;
    int v;

    Counted() : v(-1) { ++def; }
    Counted(const Counted& o) : v(o.v) { ++copy; }
    Counted(Counted&& o) : v(o.v) {
        ++move;
        o.v = -2;
    }
    Counted(int x) : v(x) { ++arg; }
    Counted(int x, int y) : v(x * 10 + y) { ++arg; }
    Counted& operator=(const Counted& o) {
        v = o.v;
        return *this;
    }
    static void reset() { def = copy = move = arg = 0; }
};
int Counted::def = 0;
int Counted::copy = 0;
int Counted::move = 0;
int Counted::arg = 0;

struct Fixed {
    int v;
    Fixed(int x) : v(x) {}
    Fixed(const Fixed&) = delete;
    Fixed(Fixed&&) = delete;
};

int main() {
    std::unordered_map<int, Counted> m;
    m.try_emplace(1, 5);
    std::printf("first=%d\n", m.at(1).v);

    Counted::reset();
    m.try_emplace(1, 9);
    std::printf("hit=%d %d %d %d %d\n", m.at(1).v, Counted::def, Counted::copy,
                Counted::move, Counted::arg);

    m.try_emplace(2, 3, 4);
    std::printf("multi=%d\n", m.at(2).v);

    Counted::reset();
    Counted& ref = m[1];
    std::printf("index=%d %d %d %d %d\n", ref.v, Counted::def, Counted::copy,
                Counted::move, Counted::arg);

    m.insert_or_assign(1, 8);
    std::printf("assign=%d\n", m.at(1).v);
    m.insert_or_assign(3, 6);
    std::printf("assign-new=%d\n", m.at(3).v);

    std::unordered_map<int, Fixed> fixed;
    fixed.try_emplace(1, 7);
    std::printf("fixed=%d\n", fixed.at(1).v);

    std::unordered_map<int, Counted> dup;
    dup.insert(std::pair<const int, Counted>(4, Counted(11)));
    std::pair<const int, Counted> p(4, Counted(22));
    dup.insert(static_cast<std::pair<const int, Counted>&&>(p));
    std::printf("dup=%d kept=%d\n", dup.at(4).v, p.second.v);

    std::unordered_map<std::string, int> names;
    names.try_emplace("one", 1);
    std::printf("string=%d\n", names.at(std::string("one")));
    return 0;
}
