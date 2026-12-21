#include <cstdio>
#include <memory>
#include <utility>

#ifdef _MINI_STL_MEMORY_
#include <detail/memory/allocator_destructor.h>
#include <detail/utility/exception_guard.h>
#endif

struct CountingDeleter {
    int* calls;
    CountingDeleter() : calls(nullptr) {}
    explicit CountingDeleter(int* c) : calls(c) {}
    void operator()(int* p) const {
        if (calls) ++*calls;
        delete p;
    }
};

int main() {
    int failures = 0;
    int calls = 0;
    {
        std::unique_ptr<int, CountingDeleter> p(new int(5), CountingDeleter(&calls));
        if (*p != 5) ++failures;
        std::unique_ptr<int, CountingDeleter> q(static_cast<std::unique_ptr<int, CountingDeleter>&&>(p));
        if (p.get() != nullptr) ++failures;
        q.reset(new int(7));
        if (calls != 1) ++failures;
        if (*q != 7) ++failures;
        q.get_deleter().calls = &calls;
    }
    if (calls != 2) ++failures;

    // An empty deleter is stored with the empty-base optimization.
    if (sizeof(std::unique_ptr<int>) != sizeof(int*)) ++failures;

#ifdef _MINI_STL_MEMORY_
    {
        std::allocator<int*> a;
        int** block = a.allocate(4);
        std::unique_ptr<int*, std::__allocator_destructor<std::allocator<int*>>> hold(
            block, std::__allocator_destructor<std::allocator<int*>>(a, 4));
        if (hold.get() != block) ++failures;
    }
#if _LIBCPP_HAS_EXCEPTIONS
    {
        bool rolled_back = false;
        try {
            auto guard = std::__make_exception_guard([&] { rolled_back = true; });
            throw 1;
        } catch (int) {
        }
        if (!rolled_back) ++failures;
    }
    {
        bool rolled_back = false;
        {
            auto guard = std::__make_exception_guard([&] { rolled_back = true; });
            guard.__complete();
        }
        if (rolled_back) ++failures;
    }
#endif
#endif

    std::printf("unique_ptr_deleter=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
