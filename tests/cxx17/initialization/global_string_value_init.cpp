#include <cstdio>
#include <string>
#include <vector>

struct Trace {
    int v;
    Trace(int x) : v(x) { std::printf("ctor %d\n", v); }
    Trace() : v(-1) { std::printf("ctor %d\n", v); }
    ~Trace() { std::printf("dtor %d\n", v); }
};

struct Mem {
    const char* p;
    Mem() : p("ctor-lit") {}
};

struct Ns {
    const char* q = "nsdmi-lit";
};

struct Agg {
    std::string s;
    int n;
};

struct Holder {
    static std::string hs;
};
std::string Holder::hs = "holder";

struct Inl {
    inline static const char* p = "inl-lit";
};

std::string gs = "hello";
const std::string gcs = "const";
std::vector<int> gv = {1, 2, 3};

static std::string make_s() {
    return std::string("made");
}
std::string gfn = make_s();
std::string gcat = gs + "-cat";

Trace gt = 42;
Mem gm;
Ns gn;
Agg ga = {"agg", 7};

int main() {
    std::printf("gs=[%s] gcs=[%s] gv=%d,%d,%d gfn=[%s] gcat=[%s]\n", gs.c_str(), gcs.c_str(),
                gv[0], gv[1], gv[2], gfn.c_str(), gcat.c_str());
    std::printf("gt=%d gm=[%s] gn=[%s] ga=[%s],%d\n", gt.v, gm.p, gn.q, ga.s.c_str(), ga.n);
    std::printf("holder=[%s] inl=[%s]\n", Holder::hs.c_str(), Inl::p);

    static std::string ss = "static";
    std::printf("ss=[%s]\n", ss.c_str());

    static Trace st = 7;
    std::printf("st=%d\n", st.v);
}
