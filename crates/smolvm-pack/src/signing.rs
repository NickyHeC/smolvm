//! Code signing support for packed executables.
//!
//! On macOS, executables that use Hypervisor.framework must be signed
//! with the appropriate entitlements.

use std::path::Path;

#[cfg(target_os = "macos")]
use std::fs;
#[cfg(target_os = "macos")]
use std::process::Command;

#[cfg(target_os = "macos")]
use crate::PackError;
use crate::Result;

/// Default entitlements for packed binaries on macOS.
///
/// - `hypervisor`: access to Hypervisor.framework for the microVM
/// - `cs.disable-library-validation`: allow dlopen of libkrun from
///   the extracted cache directory (ad-hoc signed libraries)
/// - `cs.allow-jit`: a forkable golden (`machine start --forkable`) maps guest
///   RAM from a file-backed region that HVF executes guest code from; under the
///   hardened runtime that needs a JIT entitlement or `krun_start_enter` returns
///   -22. (`allow-unsigned-executable-memory` also works; `allow-jit` is the
///   narrower capability. Harmless for non-forkable VMs, which use anon RAM.)
#[cfg(target_os = "macos")]
const HYPERVISOR_ENTITLEMENTS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>com.apple.security.hypervisor</key>
    <true/>
    <key>com.apple.security.cs.disable-library-validation</key>
    <true/>
    <key>com.apple.security.cs.allow-jit</key>
    <true/>
</dict>
</plist>
"#;

/// Sign a binary with hypervisor entitlements (macOS only).
///
/// This uses ad-hoc signing (no certificate required) which is sufficient
/// for local development and distribution.
#[cfg(target_os = "macos")]
pub fn sign_with_hypervisor_entitlements(binary_path: &Path) -> Result<()> {
    // Reset SIGCHLD to default before spawning codesign.
    // The agent VM startup installs a SIGCHLD handler that reaps all children
    // via waitpid(-1), which races with Command::output()'s internal waitpid
    // and causes ECHILD (os error 10).
    unsafe {
        libc::signal(libc::SIGCHLD, libc::SIG_DFL);
    }

    // Create temporary entitlements file
    let temp_dir = tempfile::tempdir()?;
    let entitlements_path = temp_dir.path().join("entitlements.plist");
    fs::write(&entitlements_path, HYPERVISOR_ENTITLEMENTS)?;

    // Run codesign
    let output = Command::new("codesign")
        .args([
            "--force",
            "--sign",
            "-", // Ad-hoc signing
            "--entitlements",
        ])
        .arg(&entitlements_path)
        .arg(binary_path)
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(PackError::Signing(format!(
            "codesign failed: {}",
            stderr.trim()
        )));
    }

    Ok(())
}

/// Sign a binary with hypervisor entitlements (no-op on non-macOS).
#[cfg(not(target_os = "macos"))]
pub fn sign_with_hypervisor_entitlements(_binary_path: &Path) -> Result<()> {
    // No signing needed on Linux
    Ok(())
}

/// Check if a binary is signed (macOS only).
#[cfg(target_os = "macos")]
pub fn is_signed(binary_path: &Path) -> Result<bool> {
    let output = Command::new("codesign")
        .args(["--verify", "--verbose"])
        .arg(binary_path)
        .output()?;

    Ok(output.status.success())
}

/// Check if a binary is signed (always false on non-macOS).
#[cfg(not(target_os = "macos"))]
pub fn is_signed(_binary_path: &Path) -> Result<bool> {
    Ok(false)
}

/// Get signature information for a binary (macOS only).
#[cfg(target_os = "macos")]
pub fn get_signature_info(binary_path: &Path) -> Result<Option<SignatureInfo>> {
    let output = Command::new("codesign")
        .args(["--display", "--verbose=2"])
        .arg(binary_path)
        .output()?;

    if !output.status.success() {
        return Ok(None);
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    let is_adhoc = stderr.contains("Signature=adhoc");

    Ok(Some(SignatureInfo {
        is_adhoc,
        raw_output: stderr.to_string(),
    }))
}

/// Get signature information (always None on non-macOS).
#[cfg(not(target_os = "macos"))]
pub fn get_signature_info(_binary_path: &Path) -> Result<Option<SignatureInfo>> {
    Ok(None)
}

/// Information about a code signature.
#[derive(Debug, Clone)]
pub struct SignatureInfo {
    /// Whether this is ad-hoc signed.
    pub is_adhoc: bool,
    /// Raw codesign output.
    pub raw_output: String,
}

// Every test here drives `codesign`, so the whole module is macOS-only —
// otherwise its imports are unused on other platforms.
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn test_sign_binary() {
        let temp_dir = tempfile::tempdir().unwrap();
        let binary_path = temp_dir.path().join("test_binary");
        fs::copy("/usr/bin/true", &binary_path).unwrap();

        sign_with_hypervisor_entitlements(&binary_path).unwrap();

        assert!(is_signed(&binary_path).unwrap());
        assert!(get_signature_info(&binary_path).unwrap().unwrap().is_adhoc);
        let shown = Command::new("codesign")
            .args(["--display", "--entitlements", "-", "--xml"])
            .arg(&binary_path)
            .output()
            .unwrap();
        let shown = String::from_utf8_lossy(&shown.stdout);
        assert!(shown.contains("com.apple.security.hypervisor"), "{shown}");
    }

    #[test]
    fn test_entitlements_format() {
        // Verify the entitlements XML is valid
        assert!(HYPERVISOR_ENTITLEMENTS.contains("com.apple.security.hypervisor"));
        assert!(HYPERVISOR_ENTITLEMENTS.contains("cs.disable-library-validation"));
        assert!(HYPERVISOR_ENTITLEMENTS.contains("<true/>"));
    }
}
