fn main() {
    println!("cargo:rerun-if-changed=assets/ravenotch.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/ravenotch.ico")
        .compile()
        .expect("Could not embed the Ravenotch icon");
}
