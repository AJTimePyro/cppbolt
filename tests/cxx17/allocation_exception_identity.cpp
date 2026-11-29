#include <cstdio>
#include <new>
#include <exception>

int main() {
    int which = 0;
    try { throw std::bad_alloc(); }
    catch (int) { which = 1; }
    catch (const std::exception&) { which = 2; }
    catch (...) { which = 3; }
    std::printf("which=%d\n", which);
}
