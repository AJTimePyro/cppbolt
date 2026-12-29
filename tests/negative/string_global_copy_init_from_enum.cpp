#include <string>
enum E { A = 65 };
std::string g = A;
int main() {
    return (int)g.size();
}
