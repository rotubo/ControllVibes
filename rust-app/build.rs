fn main() {
    println!("cargo:rerun-if-changed=../assets/icon.ico");
    let icon = std::path::Path::new("../assets/icon.ico");
    if icon.exists() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../assets/icon.ico");
        res.set("ProductName", "ControllVibes");
        res.set("FileDescription", "ControllVibes");
        res.set("ProductVersion", "2.1.0");
        let _ = res.compile();
    }
}
