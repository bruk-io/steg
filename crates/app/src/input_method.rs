//! The system's half of an input method's composition. `ime.rs` has this window's.

use objc2::MainThreadMarker;
use objc2_app_kit::NSTextInputContext;

/// Tells the input method to drop what it is composing. Without this it goes on from where it
/// was, and gives back text begun in one place when the keyboard has moved to another.
pub(crate) fn discard_composition() {
    let context = MainThreadMarker::new().and_then(NSTextInputContext::currentInputContext);
    if let Some(context) = context {
        context.discardMarkedText();
    }
}
