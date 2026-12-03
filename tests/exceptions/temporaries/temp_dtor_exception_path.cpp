#include <cstdio>
static int destroyed = 0;
struct S { int v; S(int x):v(x){ if(x<0) throw 1; } ~S(){ destroyed++; } };
int id(int x){ return x; }
int main(){
    destroyed = 0;
    try { id(id(id(S(-1).v))); } catch(int){ }
    std::printf("%d\n", destroyed);
    return 0;
}
