#include <cstdio>
template<int N> struct alignas(N) A { int v; A():v(9){} ~A(){} };
int main(){
  A<16>* a=new A<16>[3]; a[0].v=1; a[1].v=2; a[2].v=3;
  A<32>* b=new A<32>[2]; b[0].v=4; b[1].v=5;
  A<64>* c=new A<64>[1]; c[0].v=6;
  A<128>* d=new A<128>[4]; d[3].v=7;
  std::printf("%d %d %d %d %d %d\n", ((unsigned long)a%16)==0, ((unsigned long)b%32)==0,
    ((unsigned long)c%64)==0, ((unsigned long)d%128)==0, a[2].v, d[3].v);
  delete[] a; delete[] b; delete[] c; delete[] d;
  for(int i=0;i<50;i++){ A<64>* x=new A<64>[3]; x[1].v=i; delete[] x; }
  std::printf("done\n");
  return 0;
}
