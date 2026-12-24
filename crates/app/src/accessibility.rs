//! What the person has asked macOS for in Accessibility settings.

use objc2_app_kit::NSWorkspace;

/// Whether Reduce Motion is on, read from the system each time.
#[must_use]
pub(crate) fn reduce_motion_enabled() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}
