fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut parts = [0u16; 4];
    if let Ok(version) = std::env::var("CARGO_PKG_VERSION") {
        for (slot, part) in parts.iter_mut().zip(version.split('.')) {
            *slot = part.parse().unwrap_or(0);
        }
    }
    let version = u64::from(parts[0]) << 48
        | u64::from(parts[1]) << 32
        | u64::from(parts[2]) << 16
        | u64::from(parts[3]);
    let version_string = parts
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(".");

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/timehud.ico")
        .set("ProductName", "TimeHUD")
        .set("FileDescription", "TimeHUD")
        .set("FileVersion", &version_string)
        .set("ProductVersion", &version_string)
        .set("CompanyName", "nzeronfourme")
        .set("LegalCopyright", "MIT License")
        .set("OriginalFilename", "timehud.exe")
        .set_version_info(winresource::VersionInfo::FILEVERSION, version)
        .set_version_info(winresource::VersionInfo::PRODUCTVERSION, version);
    res.compile()
        .expect("failed to compile the Windows resource");
}
