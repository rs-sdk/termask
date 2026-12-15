// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! A custom progress bar example (no built-in progress prompt in termask).
//!
//! Run with `cargo run --example progress`.

use std::io::{stdout, Write};
use std::thread;
use std::time::Duration;

use termask::ansi::{HIDE_CURSOR, SHOW_CURSOR};

struct ProgressBar {
    label: String,
    max: usize,
    value: usize,
    width: usize,
}

impl ProgressBar {
    fn new(label: impl Into<String>, max: usize, width: usize) -> Self {
        Self {
            label: label.into(),
            max,
            value: 0,
            width,
        }
    }

    fn start(&mut self, label: impl Into<String>) {
        self.label = label.into();
        self.value = 0;
        let mut out = stdout().lock();
        let _ = write!(out, "{HIDE_CURSOR}");
        let _ = out.flush();
        drop(out);
        self.render();
    }

    fn advance(&mut self, by: usize) {
        self.value = (self.value + by).min(self.max);
        self.render();
    }

    fn stop(&self, message: &str) {
        let mut out = stdout().lock();
        let _ = write!(out, "\r\x1b[2K{SHOW_CURSOR}");
        let _ = writeln!(out, "{message}");
        let _ = out.flush();
        drop(out);
    }

    fn render(&self) {
        let ratio = if self.max == 0 {
            1.0
        } else {
            self.value as f64 / self.max as f64
        };
        let filled = ((ratio * self.width as f64).round() as usize).min(self.width);
        let empty = self.width - filled;
        let bar = format!("{}{}", "█".repeat(filled), "░".repeat(empty));
        let mut out = stdout().lock();
        let _ = write!(
            out,
            "\r\x1b[2K{} [{}] {}/{}",
            self.label, bar, self.value, self.max
        );
        let _ = out.flush();
        drop(out);
    }
}

impl Drop for ProgressBar {
    fn drop(&mut self) {
        let mut out = stdout().lock();
        let _ = write!(out, "{SHOW_CURSOR}");
        let _ = out.flush();
        drop(out);
    }
}

fn fake_work(bar: &mut ProgressBar) {
    for _ in 0..bar.max {
        bar.advance(1);
        thread::sleep(Duration::from_millis(120));
    }
}

fn main() {
    println!("progress start...");

    let mut download = ProgressBar::new("Downloading package", 10, 30);
    download.start("Downloading package");
    fake_work(&mut download);
    download.stop("Download completed");

    let mut unarchive = ProgressBar::new("Un-archiving", 10, 30);
    unarchive.start("Un-archiving");
    fake_work(&mut unarchive);
    unarchive.stop("Un-archiving completed");

    let mut linking = ProgressBar::new("Linking", 10, 30);
    linking.start("Linking");
    fake_work(&mut linking);
    linking.stop("Package linked");

    println!("progress stop...");
}
