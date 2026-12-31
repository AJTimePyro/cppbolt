#include <sstream>
#include <cstdio>

static int erase_calls = 0;
static int imbue_calls = 0;
static int copyfmt_calls = 0;

static void cb(std::ios_base::event e, std::ios_base& ios, int idx) {
    if (e == std::ios_base::erase_event) {
        ++erase_calls;
        std::printf("erase pword_set=%d\n", (int)(ios.pword(idx) != nullptr));
    } else if (e == std::ios_base::imbue_event) {
        ++imbue_calls;
    } else if (e == std::ios_base::copyfmt_event) {
        ++copyfmt_calls;
    }
}

int main() {
    int idx = std::ios_base::xalloc();
    {
        std::ostringstream src;
        src.pword(idx) = (void*)42;
        src.iword(idx) = 77;
        src.register_callback(cb, idx);
        src.imbue(std::locale::classic());
        std::printf("after_imbue imbue=%d\n", imbue_calls);
        std::ostringstream dst;
        dst.register_callback(cb, idx);
        dst.copyfmt(src);
        std::printf("after_copyfmt erase=%d copyfmt=%d dst_iword=%ld dst_pword=%d\n",
                    erase_calls, copyfmt_calls, dst.iword(idx), (int)(long)dst.pword(idx));
    }
    std::printf("final erase=%d imbue=%d copyfmt=%d\n", erase_calls, imbue_calls, copyfmt_calls);
    std::ios_base* p = new std::ostringstream;
    p->register_callback(cb, idx);
    delete p;
    std::printf("after_delete erase=%d\n", erase_calls);
    return 0;
}
