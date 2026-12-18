use super::*;
use std::os::windows::ffi::OsStrExt;

const SCRIPT: &str = include_str!("firewall.ps1");

fn command(exe: &std::path::Path, port: u16, mode: &str) -> String {
    // Keep the installation path entirely out of PowerShell syntax.
    let units = exe
        .as_os_str()
        .encode_wide()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(",");
    format!("& {{\n{SCRIPT}\n}} (-join [char[]]@({units})) {port} {mode}")
}

pub async fn configure(port: u16, remove: bool) -> Res<()> {
    let exe = dunce::canonicalize(std::env::current_exe().map_err(err)?).map_err(err)?;
    let shell = PathBuf::from(
        std::env::var_os("SystemRoot").ok_or("Windows system directory unavailable")?,
    )
    .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let result = tokio::process::Command::new(shell)
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(command(&exe, port, if remove { "remove" } else { "apply" }))
        .creation_flags(0x08000000)
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|e| format!("Cannot start Windows firewall setup. {e}"))?;
    match result.status.code() {
        Some(0) => Ok(()),
        Some(11) => Err("Windows approval was cancelled. No rules were changed.".into()),
        Some(12) => Err("An existing Windows block rule overrides Companion Deck access. The app left it intact.".into()),
        Some(13) => Err("Windows could not verify the new rules. Check your network policy or retry.".into()),
        Some(14) => Err("Connect to a trusted private network or turn on Mobile Hotspot, then retry. Public Wi-Fi stays closed.".into()),
        Some(16) => Err("A conflicting firewall rule already exists. Companion Deck left it intact.".into()),
        Some(15) => Err("Windows policy prevents local firewall changes. Contact your network administrator.".into()),
        _ => Err("Windows could not configure Companion Deck access. Retry or use your existing rules.".into()),
    }
}

#[test]
fn path_is_data_only() {
    let cmd = command(
        std::path::Path::new(r"C:\O'Brien\$example\Deck.exe"),
        7555,
        "apply",
    );
    assert!(!cmd.contains("O'Brien"));
    assert!(!cmd.contains("$example"));
    assert!(cmd.ends_with("7555 apply"));
    assert!(!SCRIPT.contains('"'));
}
