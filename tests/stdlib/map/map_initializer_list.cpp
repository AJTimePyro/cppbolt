#include <cstdio>
#include <map>

std::map<int, int> gm = {{1, 10}, {2, 20}};

static void print(const std::map<int, int>& m) {
    for (std::map<int, int>::const_iterator it = m.begin(); it != m.end(); ++it) {
        std::printf("%d:%d ", it->first, it->second);
    }
    std::printf("| size=%d\n", (int)m.size());
}

int main() {
    print(gm);

    std::map<int, int> local{{3, 30}, {4, 40}};
    print(local);

    std::map<int, int> dup = {{5, 50}, {5, 99}, {6, 60}};
    print(dup);

    std::map<int, int> empty = {};
    print(empty);

    std::map<int, int> copied(gm);
    print(copied);
}
