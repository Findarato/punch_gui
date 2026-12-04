//! UI status model for the main window.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Connecting,
    VpnCheck,
    Sso,
    Login,
    Punching,
    PunchedIn,
    Error,
    Cancelled,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Phase::Idle => "Clocked out",
            Phase::Connecting => "Connecting…",
            Phase::VpnCheck => "Checking VPN…",
            Phase::Sso => "Opening SSO…",
            Phase::Login => "Signing in…",
            Phase::Punching => "Punching in…",
            Phase::PunchedIn => "Punched in",
            Phase::Error => "Error",
            Phase::Cancelled => "Cancelled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Unknown,
    Pending,
    Ok,
    Fail,
}

impl CheckState {
    pub fn label(self) -> &'static str {
        match self {
            CheckState::Unknown => "Unknown",
            CheckState::Pending => "Checking…",
            CheckState::Ok => "OK",
            CheckState::Fail => "Failed",
        }
    }
}
