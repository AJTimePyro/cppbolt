#include <string>
enum E { A = 65 };
struct Agg {
    std::string s;
};
int main() {
    Agg a{A};
    return (int)a.s.size();
}
