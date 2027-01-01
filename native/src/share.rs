//! The system's share sheet, for an invitation's link.

#![allow(unsafe_code)]

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{MainThreadMarker, class, msg_send};
use objc2_foundation::NSString;

/// Whether it opened.
pub fn open(words: &str) -> bool {
    if MainThreadMarker::new().is_none() {
        return false;
    }
    // On the main thread, each of these answers null or something good.
    let shown: Option<()> = unsafe {
        (|| {
            let window = crate::auth_sheet::window()?;
            let root: Option<Retained<AnyObject>> = msg_send![&*window, rootViewController];
            let items: Retained<AnyObject> = msg_send![class!(NSArray), arrayWithObject: &*NSString::from_str(words)];
            let raw: Allocated<AnyObject> = msg_send![class!(UIActivityViewController), alloc];
            let none: Option<&AnyObject> = None;
            let sheet: Option<Retained<AnyObject>> = msg_send![raw, initWithActivityItems: &*items, applicationActivities: none];
            let completion: Option<&block2::Block<dyn Fn()>> = None;
            let _: () = msg_send![&*root?, presentViewController: &*sheet?, animated: Bool::YES, completion: completion];
            Some(())
        })()
    };
    shown.is_some()
}
