//! System accessibility settings the app's own animation follows.

use cocoa::base::id;
use objc::runtime::{BOOL, NO};
use objc::{class, msg_send, sel, sel_impl};

/// macOS "Reduce motion" (System Settings > Accessibility > Display), read live: cheap enough
/// to call once per animation tick, which also picks up changes while the app runs.
pub fn reduce_motion() -> bool {
    unsafe {
        let workspace: id = msg_send![class!(NSWorkspace), sharedWorkspace];
        let on: BOOL = msg_send![workspace, accessibilityDisplayShouldReduceMotion];
        on != NO
    }
}
