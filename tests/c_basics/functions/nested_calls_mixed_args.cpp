#include <cstdio>
int id(int x){ return x; }
int add(int a,int b){ return a+b; }
int main(){
    int x = 1;
    int r = add(id(add(x,2)), add(id(3), id(4)));
    // r = add(id(3), add(3,4)) = add(3,7) = 10
    std::printf("%d\n", r);
    return 0;
}
