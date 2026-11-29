#include <cstdio>
#include <new>
#include <exception>
int main() {
    int ok = 0;
    try { void* p = ::operator new(0x7fffffffu); (void)p; }
    catch (const std::bad_alloc& e) {
        ok += (e.what() != 0);
        std::printf("what=%s\n", e.what());
        try { throw; } catch (const std::exception& b) { ok += (b.what() != 0); }
    }
    catch (...) { ok += 100; }
    std::printf("ok=%d\n", ok);
}
