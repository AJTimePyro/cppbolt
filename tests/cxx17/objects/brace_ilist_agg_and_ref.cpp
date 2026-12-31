#include <initializer_list>
#include <iostream>
#include <string>
#include <vector>

struct B {
    int n;
    std::string a;
    std::string b;
    B(std::initializer_list<std::string> il) : n((int)il.size()) {
        int i = 0;
        for (auto& s : il) {
            if (i == 0) a = s;
            else if (i == 1) b = s;
            ++i;
        }
    }
};

struct Wrap {
    B inner;
};

struct Outer {
    Wrap w;
};

struct Base : B {
    Base() : B{"base1", "base2"} {}
};

struct Holder {
    B mem;
    Holder() : mem{"mem1", "mem2"} {}
};

struct Nsdmi {
    B mem{"nsdmi1", "nsdmi2"};
};

struct Plain {
    int x;
    std::string s;
};

int main() {
    B local{"hi", "yo"};
    std::cout << "local:" << local.n << ":" << local.a << ":" << local.b << "\n";

    Wrap w{{"w1", "w2"}};
    std::cout << "wrap:" << w.inner.n << ":" << w.inner.a << ":" << w.inner.b << "\n";

    Outer o{{{"o1", "o2"}}};
    std::cout << "outer:" << o.w.inner.n << ":" << o.w.inner.a << ":" << o.w.inner.b << "\n";

    const B& r = {"r1", "r2"};
    std::cout << "ref:" << r.n << ":" << r.a << ":" << r.b << "\n";

    std::vector<B> v{B{"v1", "v2"}};
    std::cout << "vec:" << v[0].n << ":" << v[0].a << ":" << v[0].b << "\n";

    Base bs;
    std::cout << "base:" << bs.n << ":" << bs.a << ":" << bs.b << "\n";

    Holder h;
    std::cout << "holder:" << h.mem.n << ":" << h.mem.a << ":" << h.mem.b << "\n";

    Nsdmi ns;
    std::cout << "nsdmi:" << ns.mem.n << ":" << ns.mem.a << ":" << ns.mem.b << "\n";

    Plain p{7, "ok"};
    std::cout << "plain:" << p.x << ":" << p.s << "\n";
    return 0;
}
