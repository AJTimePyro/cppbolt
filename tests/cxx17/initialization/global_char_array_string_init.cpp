#include <cstdio>

char a[] = "abc";
char c[10] = "abc";
char exact[4] = "abc";
const char d[] = "abc";
unsigned char u[] = "abc";
signed char sc[] = "abc";
static char f[] = "xyz";
constexpr char ce[] = "abc";
alignas(16) char al[] = "abc";
char esc[] = "a\n\t\\";
char e[] = "";
char emb[] = "a\0b";

struct X {
    static char s[];
};
char X::s[] = "abc";

struct Y {
    inline static char is[] = "qqq";
};

int first = a[0];

static void dump(const char* label, const void* data, int n) {
    const unsigned char* p = (const unsigned char*)data;
    std::printf("%s:", label);
    for (int i = 0; i < n; ++i) std::printf(" %02x", p[i]);
    std::printf("\n");
}

int main() {
    dump("a", a, sizeof(a));
    dump("c", c, sizeof(c));
    dump("exact", exact, sizeof(exact));
    dump("d", d, sizeof(d));
    dump("u", u, sizeof(u));
    dump("sc", sc, sizeof(sc));
    dump("f", f, sizeof(f));
    dump("ce", ce, sizeof(ce));
    dump("al", al, sizeof(al));
    dump("esc", esc, sizeof(esc));
    dump("e", e, sizeof(e));
    dump("emb", emb, sizeof(emb));
    dump("X::s", X::s, sizeof(X::s));
    dump("Y::is", Y::is, sizeof(Y::is));
    dump("first-read", &first, sizeof(first));

    static char sl[] = "uvw";
    dump("sl", sl, sizeof(sl));

    std::printf("sizes=%d,%d,%d al=%d\n", (int)sizeof(a), (int)sizeof(c), (int)sizeof(d),
                (int)sizeof(al));
    std::printf("strings=%s,%s,%s\n", a, f, Y::is);
}
