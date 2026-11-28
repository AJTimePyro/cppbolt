#include <cstdio>
#include <type_traits>

struct Safe {
    static constexpr bool value = true;
};
struct Unsafe {
    static constexpr bool value = false;
};

template <class T>
struct Operation {
    void run() noexcept(T::value) {}
};

template <class T>
void free_run() noexcept(T::value) {}

struct AssignSafe {
    void operator=(int) noexcept {}
};
struct AssignUnsafe {
    void operator=(int) noexcept(false) {}
};

int main() {
    Operation<Safe> safe;
    Operation<Unsafe> unsafe;
    AssignSafe as;
    AssignUnsafe au;
    std::printf("members=%d%d%d%d\n", (int)noexcept(safe.run()), (int)noexcept(unsafe.run()),
                (int)noexcept(Operation<Safe>{}.run()), (int)noexcept(Operation<Unsafe>{}.run()));
    std::printf("free=%d%d\n", (int)noexcept(free_run<Safe>()),
                (int)noexcept(free_run<Unsafe>()));
    std::printf("assign=%d%d\n", (int)noexcept(as = 1), (int)noexcept(au = 1));
}
