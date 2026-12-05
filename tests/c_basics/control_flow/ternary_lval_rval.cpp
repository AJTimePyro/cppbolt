#include <cstdio>
int main(){
    int x=1,y=2;
    int r1 = (true?x:y);
    int r2 = (false?x:y);
    int r3 = (x<y?x+10:y+20);
    std::printf("%d %d %d\n", r1, r2, r3);
    return 0;
}
