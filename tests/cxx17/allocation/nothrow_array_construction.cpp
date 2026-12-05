#include <cstdio>
#include <new>
static int ctors;
static int order[16];
struct T { int v; T():v(ctors++){} ~T(){order[15-ctors]=1;} };
struct alignas(64) O { int v; O():v(ctors++){} ~O(){order[15-ctors]=1;} };

static void showT(const char* name, T* p, unsigned long a) {
    std::printf("%s null=%d ctors=%d align=%d v=%d,%d,%d\n", name, p==0, ctors,
        (int)(((unsigned long)p%a)==0), p?p[0].v:-1, p?p[1].v:-1, p?p[2].v:-1);
    delete[] p;
}
static void showO(const char* name, O* p, unsigned long a) {
    std::printf("%s null=%d ctors=%d align=%d v=%d,%d,%d\n", name, p==0, ctors,
        (int)(((unsigned long)p%a)==0), p?p[0].v:-1, p?p[1].v:-1, p?p[2].v:-1);
    delete[] p;
}
int main() {
    ctors=0; showT("plain", new T[3], alignof(T));
    ctors=0; showT("plain-nothrow", new (std::nothrow) T[3], alignof(T));
    ctors=0; showO("over", new O[3], 64);
    ctors=0; showO("over-nothrow", new (std::nothrow) O[3], 64);
    return 0;
}
