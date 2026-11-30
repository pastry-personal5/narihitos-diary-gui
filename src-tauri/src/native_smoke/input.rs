//! Sends AppKit events to the fixture window inside its own process.
use objc2::{
    class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_foundation::{NSPoint, NSRect};
use std::ffi::c_void;
use std::ptr::null_mut;
use tauri::WebviewWindow;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateScrollWheelEvent2(
        source: *mut c_void,
        units: u32,
        count: u32,
        vertical: i32,
        horizontal: i32,
        third: i32,
    ) -> *mut c_void;
    fn CGEventCreateKeyboardEvent(source: *mut c_void, key: u16, pressed: bool) -> *mut c_void;
    fn CGEventSetLocation(event: *mut c_void, position: NSPoint);
    fn CGEventGetLocation(event: *mut c_void) -> NSPoint;
    fn CGEventSetIntegerValueField(event: *mut c_void, field: u32, value: i64);
}

const SCROLL_PHASE: u32 = 99;
const SCROLL_BEGAN: i64 = 1;
const SCROLL_ENDED: i64 = 4;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: *const c_void);
}

pub fn send(window: WebviewWindow, input: &serde_json::Value) {
    let key = match input["kind"].as_str() {
        Some("tab") => Some(48),
        Some("down") => Some(125),
        Some("wheel") => None,
        _ => return,
    };
    let point = input["x"].as_f64().zip(input["y"].as_f64());
    let viewport_height = input["viewportHeight"].as_f64();
    let handle = window.clone();
    let _ = window.with_webview(move |platform| {
        let Ok(raw) = handle.ns_window() else {
            return;
        };
        // SAFETY: Tauri provides a live NSWindow on the main thread. The created
        // CGEvent is retained until AppKit wraps it and is then released here.
        unsafe {
            let Some(ns_window) = raw.cast::<AnyObject>().as_ref() else {
                return;
            };
            let event = if let Some(key) = key {
                CGEventCreateKeyboardEvent(null_mut(), key, true)
            } else {
                CGEventCreateScrollWheelEvent2(null_mut(), 0, 1, -84, 0, 0)
            };
            if event.is_null() {
                return;
            }
            if let (None, Some((x, y)), Some(webview)) =
                (key, point, platform.inner().cast::<AnyObject>().as_ref())
            {
                let bounds: NSRect = msg_send![webview, bounds];
                let flipped: Bool = msg_send![webview, isFlipped];
                let point = NSPoint::new(
                    x,
                    if flipped.as_bool() {
                        y
                    } else {
                        bounds.size.height - y
                    },
                );
                let local: NSPoint =
                    msg_send![webview, convertPoint: point, toView: std::ptr::null::<AnyObject>()];
                // AppKit interprets a CGEvent without a window in screen coordinates.
                // Translate its location to the fixture window's base coordinates.
                CGEventSetLocation(event, NSPoint::new(0.0, 0.0));
                let probe: Option<Retained<AnyObject>> =
                    msg_send![class!(NSEvent), eventWithCGEvent: event];
                if let Some(probe) = probe {
                    let origin: NSPoint = msg_send![&*probe, locationInWindow];
                    let frame: NSRect = msg_send![ns_window, frame];
                    // NSEvent has no associated window, so WebKit cannot apply
                    // the title-bar offset as it does for a device event.
                    let title_bar =
                        frame.size.height - viewport_height.unwrap_or(frame.size.height);
                    CGEventSetLocation(
                        event,
                        NSPoint::new(local.x, origin.y - local.y + title_bar),
                    );
                }
            }
            let native: Option<Retained<AnyObject>> = if key.is_some() {
                msg_send![class!(NSEvent), eventWithCGEvent: event]
            } else {
                CGEventSetIntegerValueField(event, SCROLL_PHASE, SCROLL_BEGAN);
                msg_send![class!(NSEvent), eventWithCGEvent: event]
            };
            let location = CGEventGetLocation(event);
            CFRelease(event);
            if let Some(native) = native {
                let _: () = msg_send![ns_window, sendEvent: &*native];
            }
            if key.is_none() {
                // End each gesture so WebKit can hit-test the next list afresh.
                let end = CGEventCreateScrollWheelEvent2(null_mut(), 0, 1, 0, 0, 0);
                if !end.is_null() {
                    CGEventSetLocation(end, location);
                    CGEventSetIntegerValueField(end, SCROLL_PHASE, SCROLL_ENDED);
                    let native: Option<Retained<AnyObject>> =
                        msg_send![class!(NSEvent), eventWithCGEvent: end];
                    CFRelease(end);
                    if let Some(native) = native {
                        let _: () = msg_send![ns_window, sendEvent: &*native];
                    }
                }
            }
        }
    });
}
