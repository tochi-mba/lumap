//! Thin OS integration helpers that keep `cfg(target_os)` isolated inside `live_input`.

/// Opens `dir` in the platform's default file manager without blocking the caller.
pub fn open_in_file_manager(dir: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

/// Speaks sanitized plain text aloud using the OS speech synthesizer (`System.Speech` on
/// Windows, `say` on macOS, `spd-say`/`espeak` on Linux).
pub fn speak_text(clean: &str) {
    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "Add-Type -AssemblyName System.Speech; \
             $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             $s.Speak('{clean}');"
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .output();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("say").arg(clean).output();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if std::process::Command::new("spd-say")
            .arg(clean)
            .output()
            .is_err()
        {
            let _ = std::process::Command::new("espeak").arg(clean).output();
        }
    }
}
