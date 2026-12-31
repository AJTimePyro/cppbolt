#include <iostream>
#include <sstream>
#include <cstdio>
int main(){
  std::ostringstream o1; o1<<std::hexfloat<<1.5; std::printf("[%s]\n", o1.str().c_str());
  std::ostringstream o2; o2.precision(2); o2<<std::hexfloat<<1.5; std::printf("[%s]\n", o2.str().c_str());
  std::ostringstream o3; o3<<std::hexfloat<<std::uppercase<<1.5; std::printf("[%s]\n", o3.str().c_str());
  std::ostringstream o4; o4<<std::hexfloat<<2.0; std::printf("[%s]\n", o4.str().c_str());
  std::ostringstream o5; o5<<std::hexfloat<<0.0; std::printf("[%s]\n", o5.str().c_str());
  std::ostringstream o6; o6.precision(0); o6<<std::hexfloat<<1.5; std::printf("[%s]\n", o6.str().c_str());
  std::ostringstream o7; o7<<std::hexfloat<<(1.0/3.0); std::printf("[%s]\n", o7.str().c_str());
  std::ostringstream o8; o8.precision(3); o8<<std::hexfloat<<(1.0/3.0); std::printf("[%s]\n", o8.str().c_str());
  std::ostringstream o9; o9.precision(2); o9<<std::hexfloat<<15.99609375; std::printf("[%s]\n", o9.str().c_str());
  std::ostringstream o10; o10<<std::hexfloat; o10.fill('0'); o10.width(16); o10<<1.5; std::printf("[%s]\n", o10.str().c_str());
  std::ostringstream o11; o11<<std::hexfloat<<std::showpos<<1.5; std::printf("[%s]\n", o11.str().c_str());
  char buf[64];
  std::snprintf(buf,sizeof(buf),"%a",1.5); std::printf("printf=[%s]\n",buf);
  std::snprintf(buf,sizeof(buf),"%#a",2.0); std::printf("[%s]\n",buf);
  std::snprintf(buf,sizeof(buf),"%.2a",1.5); std::printf("[%s]\n",buf);
  std::snprintf(buf,sizeof(buf),"%.0a",1.5); std::printf("[%s]\n",buf);
  std::snprintf(buf,sizeof(buf),"%.0a",1.999999); std::printf("[%s]\n",buf);
  std::snprintf(buf,sizeof(buf),"%20.3a|",1.5); std::printf("[%s]\n",buf);
  std::snprintf(buf,sizeof(buf),"%-20.3a|",1.5); std::printf("[%s]\n",buf);
  std::snprintf(buf,sizeof(buf),"%020.3a|",1.5); std::printf("[%s]\n",buf);
  o1<<std::defaultfloat; std::printf("ff_after_defaultfloat=%d\n", (int)(o1.flags()&std::ios::floatfield));
  std::ostringstream ox; ox<<std::hexfloat; std::printf("ff_hex=%d floatfield=%d hexfloatbit=%d\n",(int)(ox.flags()&std::ios::floatfield),(int)std::ios::floatfield,(int)std::ios_base::hexfloat);
  std::printf("idiom=%d\n", (int)((ox.flags()&std::ios::floatfield)==(std::ios::fixed|std::ios::scientific)));
  std::ostringstream oy; oy<<std::hexfloat<<std::fixed; std::printf("ff_after_fixed=%d fixed=%d\n",(int)(oy.flags()&std::ios::floatfield),(int)std::ios::fixed);
  std::snprintf(buf,sizeof(buf),"%a",4.9406564584124654e-324); std::printf("[%s]\n",buf);
  std::cout<<std::hexfloat<<1.5<<"\n";
  std::cout<<std::hexfloat<<(1.0/3.0)<<"\n";
  return 0;
}
