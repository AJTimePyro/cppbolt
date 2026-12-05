struct Runtime { static int value; };
int Runtime::value = 7;
template<class T, int N = T::value> struct X {};
X<Runtime> x;
