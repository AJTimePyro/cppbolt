#include <cstdio>

enum E : unsigned char { A = 200 };
enum Big : long long { B = 5000000000LL };
enum class Scoped : short { S = -3 };

int main() {
    E e = (E)300;
    std::printf("cast %d\n", (int)e);
    int i = (int)A;
    Big b = (Big)-1;
    std::printf("int %d %lld\n", i, (long long)b);
    std::printf("bool %d %d %d\n", (int)(bool)A, (int)(bool)(E)0, (int)(bool)B);
    std::printf("double %.1f %.1f %.1f\n", (double)A, (double)B, (double)Scoped::S);
    std::printf("scoped_cast %d\n", (int)Scoped::S);
    std::printf("back %d\n", (int)(E)A);
    Big from_int = (Big)42;
    std::printf("from_int %lld\n", (long long)from_int);
    return 0;
}
