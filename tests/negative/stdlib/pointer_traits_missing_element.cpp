#include <memory>
struct Opaque { int x; };
using T = std::pointer_traits<Opaque>::element_type;
int main() {}
