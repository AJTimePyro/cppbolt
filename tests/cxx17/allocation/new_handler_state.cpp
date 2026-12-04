#include <cstdio>
#include <new>
static int calls = 0;
static void handler() { ++calls; }

int main() {
    std::new_handler initial = std::get_new_handler();
    std::new_handler previous = std::set_new_handler(handler);
    bool installed = std::get_new_handler() == handler;
    std::new_handler removed = std::set_new_handler(nullptr);
    bool cleared = std::get_new_handler() == nullptr;
    std::set_new_handler(initial);
    int* p = new int(7);
    std::printf("state=%d %d %d value=%d calls=%d\n",
        initial == nullptr, installed && previous == initial,
        removed == handler && cleared, *p, calls);
    delete p;
}
