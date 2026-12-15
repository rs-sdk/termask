// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! A custom terminal spinner (intro/start/message/stop).
//!
//! `termask` doesn't ship a spinner prompt — it's a form/input toolkit — but
//! its ANSI helpers make a spinner straightforward to build on top of
//! standard output.
//!
//! Run with `cargo run --example spinner`.

use std::io::{stdout, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use termask::ansi::{HIDE_CURSOR, SHOW_CURSOR};

const FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const FRAME_MS: u64 = 80;

fn intro(msg: &str) {
    println!("{msg}");
}

fn outro(msg: &str) {
    println!("{msg}");
}

/// A small in-place spinner driven by a background thread.
///
/// `message` updates the text rendered next to the spinning frame.
/// `stop` halts the animation and prints a final status line.
struct Spinner {
    running: Arc<AtomicBool>,
    message: Arc<Mutex<String>>,
    handle: Option<thread::JoinHandle<()>>,
}

impl Spinner {
    fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            message: Arc::new(Mutex::new(String::new())),
            handle: None,
        }
    }

    fn start(&mut self) {
        self.running.store(true, Ordering::Relaxed);
        let running = self.running.clone();
        let message = self.message.clone();
        self.handle = Some(thread::spawn(move || {
            let stdout = stdout();
            let mut i = 0;
            while running.load(Ordering::Relaxed) {
                let msg = message.lock().unwrap().clone();
                let mut out = stdout.lock();
                let _ = write!(out, "\r{} {}", FRAMES[i % FRAMES.len()], msg);
                let _ = out.flush();
                i = (i + 1) % FRAMES.len();
                drop(out);
                thread::sleep(Duration::from_millis(FRAME_MS));
            }
        }));
        // Hide the cursor up front so it doesn't blink during the first frame.
        let mut out = stdout().lock();
        let _ = write!(out, "{HIDE_CURSOR}");
        let _ = out.flush();
        drop(out);
    }

    fn message(&self, msg: &str) {
        *self.message.lock().unwrap() = msg.to_string();
    }

    fn stop(&mut self, final_msg: &str) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        let stdout = stdout();
        let mut out = stdout.lock();
        let width = FRAMES[0].len() + 2 + self.message.lock().unwrap().len();
        let _ = write!(
            out,
            "\r{}{SHOW_CURSOR}",
            " ".repeat(width.max(final_msg.len()))
        );
        let _ = writeln!(out, "\r{final_msg}");
        let _ = out.flush();
        drop(out);
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        let mut out = stdout().lock();
        let _ = write!(out, "{SHOW_CURSOR}");
        let _ = out.flush();
        drop(out);
    }
}

fn main() {
    intro("spinner start...");

    let mut spin = Spinner::new();
    spin.start();

    const TOTAL: usize = 6000;
    let mut progress: usize = 0;

    while progress < TOTAL {
        progress = progress.saturating_add(100).min(TOTAL);
        spin.message(&format!("Loading packages [{progress}/{TOTAL}]"));
        thread::sleep(Duration::from_millis(100));
    }

    spin.stop("Done");
    outro("spinner stop...");
}
