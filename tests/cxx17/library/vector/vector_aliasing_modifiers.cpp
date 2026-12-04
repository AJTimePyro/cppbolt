#include <cstdio>
#include <vector>

struct T {
    int v;
    T(int x = 0) : v(x) {}
    T(const T& o) : v(o.v) {}
    T(T&& o) : v(o.v) { o.v = -1; }
    T& operator=(const T& o) { v = o.v; return *this; }
    T& operator=(T&& o) { v = o.v; o.v = -1; return *this; }
    ~T() { v = -99; }
};

int main() {
    {
        std::vector<T> v;
        v.push_back(T(7));
        v.push_back(T(8));
        v.assign(20, v[0]);
        std::printf("assign=%d %d %d\n", (int)v.size(), v[0].v, v[19].v);
    }
    {
        std::vector<T> v;
        v.push_back(T(7));
        v.push_back(T(8));
        v.reserve(2);
        v.resize(20, v[0]);
        std::printf("resize=%d %d %d\n", (int)v.size(), v[2].v, v[19].v);
    }
    {
        std::vector<T> v;
        v.push_back(T(7));
        v.push_back(T(8));
        v.reserve(8);
        v.insert(v.begin(), v[1]);
        std::printf("insert=%d %d %d\n", (int)v.size(), v[0].v, v[2].v);
    }
}
