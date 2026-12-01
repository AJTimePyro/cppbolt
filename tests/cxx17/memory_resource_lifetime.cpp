#include <cstdio>
#include <memory_resource>

static int ok_global = 1;
static std::pmr::memory_resource* g_nd = nullptr;
static std::pmr::memory_resource* g_nu = nullptr;

struct EarlyInit {
  EarlyInit() {
    g_nd = std::pmr::new_delete_resource();
    g_nu = std::pmr::null_memory_resource();
    ok_global = ok_global && g_nd && g_nu && g_nd != g_nu;
    std::pmr::set_default_resource(g_nu);
    ok_global = ok_global && (std::pmr::get_default_resource() == g_nu);
  }
};
EarlyInit early_init;

struct LateDtor {
  std::pmr::memory_resource* r;
  LateDtor() : r(std::pmr::new_delete_resource()) {}
  ~LateDtor() {
    bool ok = (r == std::pmr::new_delete_resource()) && r;
    void* p = r->allocate(8, 8);
    r->deallocate(p, 8, 8);
    std::printf("late=%d\n", (int)ok);
  }
};
LateDtor late_dtor;

int main() {
  std::printf("global=%d\n", ok_global);
  std::printf("id=%d\n", (int)(std::pmr::new_delete_resource() == g_nd));
  std::printf("nid=%d\n", (int)(std::pmr::null_memory_resource() == g_nu));
  std::printf("def=%d\n", (int)(std::pmr::get_default_resource() == g_nu));
  std::pmr::set_default_resource(nullptr);
  std::printf("reset=%d\n", (int)(std::pmr::get_default_resource() == std::pmr::new_delete_resource()));
}
