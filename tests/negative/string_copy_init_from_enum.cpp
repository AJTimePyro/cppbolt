#include <string>
enum E { A = 65 };
int main() {
    std::string s = A;
    return (int)s.size();
}
