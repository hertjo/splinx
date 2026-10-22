//! What a tool call running on this thread may ask of the server: whether the client cancelled it
//! (`notifications/cancelled`) and a way to tell the client how far it got (`notifications/progress`
//! when the request carried `_meta.progressToken`).
//!
//! The server sets it up around each call ([`enter`]); a call driven some other way (tests, the
//! headless CLI) has none, so [`cancelled`] is false and [`progress`] does nothing.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use serde_json::{Value, json};

/// One request's cancellation flag and progress channel.
#[derive(Clone, Debug, Default)]
pub struct CallCtx {
    pub cancelled: Arc<AtomicBool>,
    /// Where notification lines go (the server's writer) and the request's progress token.
    pub progress: Option<(Sender<String>, Value)>,
}

struct Current {
    ctx: CallCtx,
    /// The last progress value sent: progress only ever increases.
    last: f64,
}

thread_local! {
    static CURRENT: RefCell<Option<Current>> = const { RefCell::new(None) };
}

/// The call's context is set until the guard is dropped.
pub struct Guard(());

impl Drop for Guard {
    fn drop(&mut self) {
        CURRENT.with(|c| c.borrow_mut().take());
    }
}

/// Run the rest of this thread's call with `ctx`.
pub fn enter(ctx: CallCtx) -> Guard {
    CURRENT.with(|c| *c.borrow_mut() = Some(Current { ctx, last: f64::NEG_INFINITY }));
    Guard(())
}

/// Whether the client cancelled the call in progress: stop and return soon (the reply is dropped).
pub fn cancelled() -> bool {
    CURRENT.with(|c| c.borrow().as_ref().is_some_and(|c| c.ctx.cancelled.load(Ordering::Relaxed)))
}

/// Tell the client how far the call in progress got: `progress` (increasing; a repeat or a step
/// back is not sent), out of `total` when known, with a short message. Nothing happens unless
/// the request asked for progress.
pub fn progress(progress: f64, total: Option<f64>, message: &str) {
    if !progress.is_finite() {
        return;
    }
    CURRENT.with(|c| {
        let mut c = c.borrow_mut();
        let Some(cur) = c.as_mut() else { return };
        let Some((tx, token)) = cur.ctx.progress.as_ref() else { return };
        if progress <= cur.last {
            return;
        }
        let mut params = json!({"progressToken": token, "progress": progress});
        if let Some(t) = total.filter(|t| t.is_finite() && *t >= progress) {
            params["total"] = json!(t);
        }
        if !message.is_empty() {
            params["message"] = json!(message);
        }
        // The client went away: nobody is waiting for progress then.
        let _ = tx.send(json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": params}).to_string());
        cur.last = progress;
    });
}

/// The progress token a request asked for (`params._meta.progressToken`: a string or a number).
pub fn progress_token(msg: &Value) -> Option<Value> {
    msg.pointer("/params/_meta/progressToken").filter(|t| t.is_string() || t.is_number()).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_goes_out_only_when_asked_and_only_forward() {
        progress(1.0, None, "nobody asked");
        assert!(!cancelled());
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = CallCtx { progress: Some((tx, json!("tok"))), ..Default::default() };
        let flag = Arc::clone(&ctx.cancelled);
        {
            let _g = enter(ctx);
            progress(1.0, Some(4.0), "one");
            progress(1.0, Some(4.0), "again");
            progress(0.5, None, "back");
            progress(f64::NAN, None, "");
            progress(2.0, Some(1.0), "");
            flag.store(true, Ordering::Relaxed);
            assert!(cancelled());
        }
        assert!(!cancelled(), "the guard ends the call");
        let sent: Vec<Value> = rx.try_iter().map(|l| serde_json::from_str(&l).unwrap()).collect();
        assert_eq!(sent.len(), 2, "{sent:?}");
        assert_eq!(sent[0]["params"], json!({"progressToken": "tok", "progress": 1.0, "total": 4.0, "message": "one"}));
        assert_eq!(sent[1]["params"], json!({"progressToken": "tok", "progress": 2.0}), "a total below the progress is left out");
        assert_eq!(progress_token(&json!({"params": {"_meta": {"progressToken": 7}}})), Some(json!(7)));
        assert_eq!(progress_token(&json!({"params": {"_meta": {"progressToken": null}}})), None);
    }
}
