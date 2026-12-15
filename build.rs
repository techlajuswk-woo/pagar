fn main() {
    println!("cargo:rerun-if-changed=assets/pagar.ico");
    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/pagar.ico");
    res.compile().expect("embed pagar.ico");
}
