//! Identifiers used only to interoperate with installations from before the rename.
//! Keep old Windows pins, user data and startup entries working during upgrades.
pub const ID: &str = "Smooth";
pub const EXE: &str = "smooth.exe";
pub const INSTALL: &str = r"Programs\Smooth\smooth.exe";
pub const SETUP: &str = "Smooth-Setup";
pub const TASK: &str = "Smooth Enhanced - S-1-";
pub const LINK: &str = "Smooth Enhanced.lnk";
pub const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Smooth";
pub const SIGN_IN: &str = r"Software\Smooth\SignIn";
pub const BACKUP: &str = "json.before-smooth";
pub const VAULT: &[u8] = b"Smooth sealed 1\n";
pub const IMAP: &str = "SmoothEnhanced";
pub const HOME: &str = "SMOOTH_HOME";
pub const TEST: &str = "SMOOTH_TEST";
pub const SCREEN: &str = "SMOOTH_SCREEN";
pub const HOST: &str = "SmoothShellHost";
pub const CALL: &str = "SmoothShellCall";
pub const MUTEX: &str = "SmoothShell";
