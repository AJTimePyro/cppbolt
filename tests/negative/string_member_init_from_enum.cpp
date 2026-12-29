#include <string>
enum E { A = 65 };
struct S {
    std::string s;
    S(E e) : s(e) {}
};
int main() {
    S x(A);
    return (int)x.s.size();
}
