#include <cstdio>
struct V {
    int x;
    V(int v):x(v){}
    V& operator+=(const V& o){ x += o.x; return *this; }
};
int main(){
    V a(1), b(2), c(3);
    (a += b) += c;
    std::printf("%d\n", a.x);
    return 0;
}
