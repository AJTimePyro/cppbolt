#include <cstdio>
#include <memory>
#include <utility>

struct NoDefaultDeleter {
    int* calls;
    explicit NoDefaultDeleter(int* c) : calls(c) {}
    void operator()(int* p) const {
        ++*calls;
        delete p;
    }
};

struct ArrayNoDefaultDeleter {
    int* calls;
    explicit ArrayNoDefaultDeleter(int* c) : calls(c) {}
    void operator()(int* p) const {
        ++*calls;
        delete[] p;
    }
};

struct RefDeleter {
    int& calls;
    explicit RefDeleter(int& c) : calls(c) {}
    void operator()(int* p) const {
        ++calls;
        delete p;
    }
};

int main() {
    int calls = 0;
    {
        std::unique_ptr<int[]> arr(new int[3]);
        arr[0] = 10;
        arr[1] = 20;
        arr[2] = 30;
        std::printf("array: %d %d %d\n", arr[0], arr[1], arr[2]);

        std::unique_ptr<int[]> moved = std::move(arr);
        std::printf("moved: %d %d\n", arr.get() == nullptr, moved[1]);

        int* raw = moved.release();
        std::printf("released: %d\n", raw[2]);
        delete[] raw;

        moved.reset(new int[2]());
        std::printf("reset: %d %d\n", moved[0], moved[1]);
    }
    {
        std::unique_ptr<int, NoDefaultDeleter> p(new int(7), NoDefaultDeleter(&calls));
        std::printf("single: %d\n", *p);
    }
    {
        std::unique_ptr<int, RefDeleter> p(new int(8), RefDeleter(calls));
        std::printf("ref: %d\n", *p);
    }
    {
        std::unique_ptr<int[], ArrayNoDefaultDeleter> p(new int[2], ArrayNoDefaultDeleter(&calls));
        p[0] = 1;
        p[1] = 2;
        std::printf("array deleter: %d %d\n", p[0], p[1]);
    }
    std::printf("calls: %d\n", calls);
    return 0;
}
