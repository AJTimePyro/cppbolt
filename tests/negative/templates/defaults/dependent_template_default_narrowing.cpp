struct Value { static constexpr int number = 2; };
template<class T, bool B = T::number> struct X {};
X<Value> x;
