#include <cstdio>
#include <new>
#include <exception>

int main() {
    int ok = 0;
    try { throw std::bad_alloc(); }
    catch (const std::bad_alloc& e) {
        ok += (e.what() != 0);
        std::printf("what=%s\n", e.what());
        try { throw; } catch (const std::exception& b) { ok += (b.what() != 0); }
    }
    std::printf("ok=%d\n", ok);
}
