#include <cstdio>
#include <functional>
#include <initializer_list>
#include <unordered_map>

int main() {
    std::unordered_map<int, int> m{{1, 10}, {2, 20}, {3, 30}};
    std::printf("m size=%d f2=%d\n", (int)m.size(), m.find(2)->second);

    std::unordered_multimap<int, int> mm{{1, 10}, {1, 11}, {2, 20}};
    std::printf("mm size=%d c1=%d\n", (int)mm.size(), (int)mm.count(1));

    std::unordered_map<int, int> empty{};
    std::printf("empty=%d\n", (int)empty.size());

    typedef std::pair<const int, int> Value;
    std::unordered_map<int, int> with_n{std::initializer_list<Value>{{4, 40}, {5, 50}}, 16};
    std::printf("n size=%d bucket_ok=%d f5=%d\n", (int)with_n.size(),
                (int)(with_n.bucket_count() >= 16), with_n.at(5));

    std::unordered_map<int, int> with_hf{std::initializer_list<Value>{{6, 60}}, 0,
                                        std::hash<int>()};
    std::printf("hf size=%d f6=%d\n", (int)with_hf.size(), with_hf.at(6));
}
