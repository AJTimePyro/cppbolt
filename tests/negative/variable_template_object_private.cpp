template<class T> struct Owner {
private:
    template<class U> static constexpr U secret = 9;
};
int main() {
    Owner<int> obj;
    return obj.secret<int>;
}
