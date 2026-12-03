//! Application entry point.
//! Port of punch_gui.py PunchTrackerApplication — uses gtk4::Application
//! directly (composition over inheritance).

use crate::config::{base_dir, load_settings};
use crate::punch::{new_cancel_flag, run_punch_in, PunchCallbacks, PunchResult, ReqwestPunch};
use crate::window::PunchTrackerWindow;
use gtk4::prelude::*;
use std::env;
use std::path::PathBuf;

#[derive(Debug, Default, Clone)]
pub struct CliArgs {
    pub login: bool,
    pub punch: bool,
    pub check_vpn: bool,
    pub help: bool,
    pub settings_path: Option<PathBuf>,
    pub creds_path: Option<PathBuf>,
}

pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> CliArgs {
    let mut out = CliArgs::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--login" => out.login = true,
            "--punch" | "--punch-in" => out.punch = true,
            "--check-vpn" => out.check_vpn = true,
            "--help" | "-h" => out.help = true,
            "--settings" => out.settings_path = it.next().map(PathBuf::from),
            "--credentials" | "--creds" => out.creds_path = it.next().map(PathBuf::from),
            _ => {}
        }
    }
    out
}

pub fn print_help() {
    println!("Punch Tracker (Rust)");
    println!();
    println!("Usage: punch-gui [OPTIONS]");
    println!();
    println!("Options:");
    println!("  --login              Launch GUI and auto-start punch-in");
    println!("  --punch, --punch-in  Run punch-in flow in CLI mode (no GUI)");
    println!("  --check-vpn          Check VPN using configured URL and interface");
    println!("  --settings <path>    Override settings.json path");
    println!("  --credentials <path> Override credentials.json path");
    println!("  -h, --help           Show this help");
}

fn resolve_paths(args: &CliArgs) -> (PathBuf, PathBuf) {
    let base = base_dir();
    let settings = args
        .settings_path
        .clone()
        .unwrap_or_else(|| base.join("settings.json"));
    let creds = args
        .creds_path
        .clone()
        .unwrap_or_else(|| base.join("credentials.json"));
    (settings, creds)
}

fn run_cli_punch(args: &CliArgs) -> i32 {
    let (settings_path, creds_path) = resolve_paths(args);
    let http = match ReqwestPunch::new() {
        Ok(h) => h,
        Err(e) => {
            eprintln!("❌  Could not create HTTP client: {}", e);
            return 1;
        }
    };
    let flag = new_cancel_flag();
    let cb = PunchCallbacks {
        log: &|msg| println!("{}", msg),
        done: &|| println!("✅  Punch complete"),
        error: &|msg| eprintln!("{}", msg),
        cancelled: &|| println!("🚫  Cancelled"),
    };
    match run_punch_in(&http, &cb, &flag, &settings_path, &creds_path) {
        PunchResult::Success => 0,
        PunchResult::Cancelled => 130,
        PunchResult::Error(_) => 1,
    }
}

fn run_cli_check_vpn(args: &CliArgs) -> i32 {
    let (settings_path, _) = resolve_paths(args);
    let settings = load_settings(&settings_path);
    let vpn_url = settings
        .get("VPN Update Path")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let vpn_iface = settings
        .get("vpn_interface")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();

    if vpn_url.is_empty() && vpn_iface.is_empty() {
        eprintln!("❌  No VPN URL or interface configured");
        return 1;
    }

    let mut ok = true;
    if !vpn_url.is_empty() {
        match ReqwestPunch::new().and_then(|h| crate::punch::PunchHttp::get(&h, vpn_url).map(|_| h)) {
            Ok(_) => println!("✅  VPN URL reachable: {}", vpn_url),
            Err(e) => {
                eprintln!("❌  VPN URL check failed: {}", e);
                ok = false;
            }
        }
    }
    if !vpn_iface.is_empty() {
        match std::fs::read_to_string(vpn_iface) {
            Ok(contents) if contents.trim() == "up" => {
                println!("✅  VPN interface up: {}", vpn_iface)
            }
            Ok(contents) => {
                eprintln!(
                    "❌  VPN interface {} state is '{}'",
                    vpn_iface,
                    contents.trim()
                );
                ok = false;
            }
            Err(e) => {
                eprintln!("❌  VPN interface {} unreadable: {}", vpn_iface, e);
                ok = false;
            }
        }
    }

    if ok { 0 } else { 1 }
}

pub fn run() {
    let args = parse_args(env::args().skip(1));

    if args.help {
        print_help();
        return;
    }
    if args.check_vpn {
        std::process::exit(run_cli_check_vpn(&args));
    }
    if args.punch {
        std::process::exit(run_cli_punch(&args));
    }

    let auto_login = args.login;
    let app = gtk4::Application::builder()
        .application_id("org.example.PunchTracker")
        .build();

    app.connect_activate(move |app| {
        let win = PunchTrackerWindow::new(app, auto_login);
        win.present();
    });

    // Pass no args to GTK; we handled our own flags.
    app.run_with_args::<&str>(&[]);
}
