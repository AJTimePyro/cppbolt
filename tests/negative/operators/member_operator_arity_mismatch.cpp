struct Plain {
    int v;
};

struct Stream {
    Stream& operator>>(int& out) {
        out = 1;
        return *this;
    }
};

int main() {
    Stream s;
    Plain p = {0};
    s >> p;
    return p.v;
}
