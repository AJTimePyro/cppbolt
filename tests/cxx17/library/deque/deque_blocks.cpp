#include <cstdio>
#include <deque>
#include <vector>

struct Big {
    int v;
    char pad[252];
    Big(int x = 0) : v(x) { pad[0] = 0; }
};

static unsigned rng_state = 12345u;
static unsigned rnd() {
    rng_state = rng_state * 1103515245u + 12345u;
    return rng_state >> 8;
}

int main() {
    int failures = 0;

    // sizeof(T) >= 256 makes the block size 16, so 60 elements span blocks.
    std::deque<Big> d;
    for (int i = 0; i < 40; ++i) d.push_back(Big(i));
    for (int i = 0; i < 20; ++i) d.push_front(Big(-i));
    if (d.size() != 60) ++failures;
    if (d[0].v != -19 || d[20].v != 0 || d[59].v != 39) ++failures;
    int sum = 0;
    for (std::deque<Big>::iterator it = d.begin(); it != d.end(); ++it) sum += it->v;
    if (sum != 40 * 39 / 2 - 20 * 19 / 2) ++failures;
    for (int i = 0; i < 20; ++i) d.pop_front();
    if (d.front().v != 0) ++failures;

    // Differential test against a vector model across block boundaries.
    std::deque<int> q;
    std::vector<int> model;
    for (int i = 0; i < 3000; ++i) {
        q.push_back(i);
        model.push_back(i);
    }
    for (int step = 0; step < 4000 && failures == 0; ++step) {
        unsigned op = rnd() % 8;
        if (op == 0) {
            int v = (int)(rnd() % 1000);
            q.push_back(v);
            model.push_back(v);
        } else if (op == 1) {
            int v = (int)(rnd() % 1000);
            q.push_front(v);
            model.insert(model.begin(), v);
        } else if (op == 2 && !q.empty()) {
            q.pop_back();
            model.pop_back();
        } else if (op == 3 && !q.empty()) {
            q.pop_front();
            model.erase(model.begin());
        } else if (op == 4) {
            size_t pos = q.empty() ? 0 : rnd() % (q.size() + 1);
            int v = (int)(rnd() % 1000);
            q.insert(q.begin() + pos, v);
            model.insert(model.begin() + pos, v);
        } else if (op == 5 && !q.empty()) {
            size_t pos = rnd() % q.size();
            q.erase(q.begin() + pos);
            model.erase(model.begin() + pos);
        } else if (op == 6 && !q.empty()) {
            size_t pos = rnd() % q.size();
            size_t n = rnd() % (q.size() - pos);
            q.erase(q.begin() + pos, q.begin() + pos + n);
            model.erase(model.begin() + pos, model.begin() + pos + n);
        } else {
            size_t n = rnd() % 50;
            int v = (int)(rnd() % 100);
            q.resize(n, v);
            model.resize(n, v);
        }
        if (q.size() != model.size()) {
            ++failures;
            break;
        }
        for (size_t i = 0; i < model.size(); ++i) {
            if (q[i] != model[i]) {
                ++failures;
                break;
            }
        }
    }

    std::printf("deque_blocks=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
