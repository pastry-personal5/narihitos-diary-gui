#![allow(clippy::zombie_processes)] // the scenarios deliberately orphan children

//! Test double for the shared process supervisor. The mode is argv[1]. Never shipped.
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

fn out(s: &str) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{s}");
    let _ = o.flush();
}
fn sleep(s: u64) {
    std::thread::sleep(Duration::from_secs(s));
}
fn me() -> std::path::PathBuf {
    std::env::current_exe().unwrap()
}
fn ignore_term() {
    // SAFETY: SIG_IGN is a valid disposition.
    unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
}

fn escape() {
    let c = Command::new(me())
        .arg("setsid-sleep")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    out(&format!("escapee {}", c.id()));
    sleep(1); // stay alive so the supervisor scans while the escapee is still our child
}

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first().map(String::as_str).unwrap_or("");
    match first {
        "env" => {
            for (k, v) in std::env::vars() {
                out(&format!("env {k}={v}"));
            }
            // SAFETY: plain syscalls.
            out(&format!("pgid {}", unsafe { libc::getpgrp() }));
            out(&format!("pid {}", std::process::id()));
            out(&format!(
                "cwd {}",
                std::env::current_dir().unwrap().display()
            ));
            let mut s = String::new();
            std::io::stdin().read_to_string(&mut s).unwrap();
            out(&format!("stdin {}", s.len()));
        }
        "echo-stdin" => {
            let mut s = String::new();
            std::io::stdin().read_to_string(&mut s).unwrap();
            for l in s.lines() {
                out(l);
            }
        }
        "lines" => {
            for l in &args[1..] {
                out(l);
            }
        }
        "flood-stderr" => {
            let chunk = vec![b'e'; 64 * 1024];
            let mut e = std::io::stderr().lock();
            for _ in 0..48 {
                let _ = e.write_all(&chunk);
            }
            out("done");
        }
        "big-record" => {
            let _ = std::io::stdout().write_all(&vec![b'x'; 4096]);
            sleep(30);
        }
        "flood-stdout" => loop {
            if writeln!(std::io::stdout(), "{}", "y".repeat(100)).is_err() {
                break;
            }
        },
        "silent" => sleep(60),
        "drip" => loop {
            out("tick");
            std::thread::sleep(Duration::from_millis(200));
        },
        "ignore-term" => {
            ignore_term();
            out(&format!("pid {}", std::process::id()));
            out("ready");
            sleep(60);
        }
        "grandchild" => {
            let c = Command::new(me())
                .arg("silent")
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            out(&format!("grandchild {}", c.id()));
            if args.get(1).map(String::as_str) == Some("exit") {
                return;
            }
            sleep(60);
        }
        "escape" => escape(),
        "setsid-sleep" => {
            // SAFETY: plain syscall.
            unsafe { libc::setsid() };
            sleep(60);
        }
        "late-output" => {
            // On TERM, emit one more record and a result before dying.
            extern "C" fn on_term(_: libc::c_int) {
                let msg = b"{\"late\":true}\n";
                // SAFETY: write(2) is async-signal-safe.
                unsafe { libc::write(1, msg.as_ptr().cast(), msg.len()) };
                unsafe { libc::_exit(0) };
            }
            // SAFETY: handler is async-signal-safe.
            unsafe { libc::signal(libc::SIGTERM, on_term as *const () as usize) };
            out("started");
            sleep(60);
        }
        other => panic!("unknown fake_cli mode {other}"),
    }
}
