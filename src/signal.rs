// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Abort signal for prompt cancellation.
//!
//! `abort()` is synchronous (sets the flag and wakes the prompt task); the
//! prompt performs the cancel transition on its next poll.
//!
//! ```
//! use termask::signal::AbortSignal;
//!
//! let signal = AbortSignal::new();
//! assert!(!signal.aborted());
//! signal.abort();
//! assert!(signal.aborted());
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Waker;

/// A shareable abort signal.
#[derive(Clone, Default)]
pub struct AbortSignal {
    inner: Arc<SignalInner>,
}

#[derive(Default)]
struct SignalInner {
    aborted: AtomicBool,
    wakers: Mutex<Vec<Waker>>,
    listeners: Mutex<Vec<Arc<dyn Fn() + Send + Sync>>>,
}

impl AbortSignal {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether `abort()` has been called.
    pub fn aborted(&self) -> bool {
        self.inner.aborted.load(Ordering::SeqCst)
    }

    /// Abort the signal and wake any registered wakers.
    pub fn abort(&self) {
        if self.inner.aborted.swap(true, Ordering::SeqCst) {
            return;
        }
        let wakers = std::mem::take(&mut *self.inner.wakers.lock().unwrap());
        for waker in wakers {
            waker.wake();
        }
        let listeners = self.inner.listeners.lock().unwrap().clone();
        for listener in listeners {
            listener();
        }
    }

    /// Register a callback fired synchronously on [`abort`](Self::abort).
    pub fn add_listener(&self, listener: impl Fn() + Send + Sync + 'static) {
        self.inner
            .listeners
            .lock()
            .unwrap()
            .push(Arc::new(listener));
    }

    /// A future that resolves once the signal is aborted.
    pub fn aborted_future(&self) -> AbortFuture {
        AbortFuture {
            signal: self.clone(),
        }
    }

    fn register_waker(&self, waker: &Waker) {
        let mut wakers = self.inner.wakers.lock().unwrap();
        if !self.aborted() {
            wakers.retain(|w| !w.will_wake(waker));
            wakers.push(waker.clone());
        }
    }
}

/// Future returned by [`AbortSignal::aborted_future`].
pub struct AbortFuture {
    signal: AbortSignal,
}

impl std::future::Future for AbortFuture {
    type Output = ();

    fn poll(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        if self.signal.aborted() {
            return std::task::Poll::Ready(());
        }
        self.signal.register_waker(cx.waker());
        if self.signal.aborted() {
            std::task::Poll::Ready(())
        } else {
            std::task::Poll::Pending
        }
    }
}
