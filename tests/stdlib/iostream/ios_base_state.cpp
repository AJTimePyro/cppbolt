#include <iostream>
#include <cstdio>
int main(){
    int ix = std::ios_base::xalloc();
    int ix2 = std::ios_base::xalloc();
    std::cout.iword(ix) = 41;
    std::cout.iword(ix) += 1;
    std::cout.pword(ix2) = (void*)42;
    bool threw = false;
    std::cout.exceptions(std::ios_base::failbit);
    try { std::cout.setstate(std::ios_base::failbit); } catch (const std::ios_base::failure& e) { threw = true; }
    std::cout.clear();
    std::cout.exceptions(std::ios_base::goodbit);
    printf("%d %d %d %d\n", (int)std::cout.iword(ix), (int)(std::cout.pword(ix2) == (void*)42), (int)threw, (int)std::cout.rdstate());
    return 0;
}
