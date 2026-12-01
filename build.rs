fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent-dark".into())
        // Interface translations: lang/<code>/LC_MESSAGES/uvd.po (written by tools/gen_lang.py)
        .with_bundled_translations("lang");
    println!("cargo:rerun-if-changed=lang");
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint build failed");

    // Give the .exe its icon. If the Windows resource compiler is missing the app still builds, just without it.
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/uvd.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/uvd.ico");
        res.set("ProductName", "UVD by Y. Pylypchuk");
        res.set("FileDescription", "UVD by Y. Pylypchuk");
        res.set("CompanyName", "Y. Pylypchuk");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Could not embed the icon into the .exe: {e}");
        }
    }
}
