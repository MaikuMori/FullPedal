//! Gives the Windows executable its icon and version details.

fn main() {
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("../../packaging/icons/fullpedal.ico")
            .set("ProductName", "FullPedal")
            .set("FileDescription", "FullPedal")
            .set("CompanyName", "Miks Kalnins")
            .set("LegalCopyright", "Copyright © 2026 Miks Kalnins");
        resource.compile().expect("embedding the Windows resources");
    }
}
