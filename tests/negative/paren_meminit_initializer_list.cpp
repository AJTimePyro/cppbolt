#include <string>
#include <vector>

// A paren mem-init never selects an initializer_list constructor, and
// vector<string> has no constructor taking one string argument.
struct D {
    std::vector<std::string> v;
    D() : v(std::string("hi")) {}
};

int main() { D d; return (int)d.v.size(); }
