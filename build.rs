// Sets Windows resource metadata when building for Windows targets.
fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("data/icons/zenomen.ico");
        res.set("ProductName", "ZenOmen");
        res.set("FileDescription", "ZenOmen OMEN/Victus Control Center");
        res.set("LegalCopyright", "Copyright (c) 2026 ZenOmen Project");
        res.set("OriginalFilename", "zenomen.exe");
        // `gpui_platform` already embeds `gpui.manifest.xml` (`asInvoker`, `PerMonitorV2`,
        // `SegmentHeap`, Common-Controls v6) via `gpui/windows-manifest`. Adding a second
        // `RT_MANIFEST` resource here fails MSVC `cvtres` with `CVT1100: duplicate resource`.
        if std::env::var_os("CARGO_FEATURE_GPUI_UI").is_none() {
            res.set_manifest(
                r#"
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.0.0.0" name="ZenOmen.App"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#,
            );
        }
        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to compile Windows resources: {}", e);
        }
    }
}
