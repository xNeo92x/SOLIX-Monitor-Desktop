fn main() {
    // Programmsymbol und Versionsinfo in die Windows-EXE einbetten.
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("icons/icon.ico");
        resource.set("ProductName", "SOLIX Monitor");
        resource.set("FileDescription", "SOLIX Monitor");
        if let Err(error) = resource.compile() {
            println!("cargo:warning=Windows-Ressourcen konnten nicht eingebettet werden: {error}");
        }
    }
}
