//! What the person has asked macOS for in Accessibility settings.

use std::ptr::NonNull;

use block2::RcBlock;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use gpui::{Window, WindowAppearance};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{
    NSApplication, NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter};

/// Where the window reads each setting from, at every frame: macOS, or what a scenario says.
#[derive(Debug, Clone, Copy)]
pub struct Accessibility {
    /// Whether Reduce Motion is on.
    pub reduce_motion: fn() -> bool,
    /// Whether Increase Contrast is on.
    pub increase_contrast: fn() -> bool,
}

impl Accessibility {
    /// Read from the system each time.
    pub(crate) const MACOS: Self = Self {
        reduce_motion: || NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion(),
        increase_contrast: || {
            NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast()
        },
    };
}

/// Says when Reduce Motion, or any other of macOS's display settings, is switched on or off, for
/// as long as it is kept.
pub(crate) struct Watch {
    center: Retained<NSNotificationCenter>,
    observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl Watch {
    /// Starts one, and gives what it says so on. The change is only to be read later, and not as
    /// macOS tells of it.
    pub(crate) fn start() -> (Self, UnboundedReceiver<()>) {
        let (changed, changes) = unbounded();
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        let tell = RcBlock::new(move |_: NonNull<NSNotification>| {
            // The window may have closed.
            let _ = changed.unbounded_send(());
        });
        // SAFETY: the name is a constant of AppKit's, and the block may be called on any thread:
        // all it holds is a channel's sender, which is `Send` and `Sync`. With no object and no
        // queue there is nothing else to get wrong.
        let observer = unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                None,
                None,
                &tell,
            )
        };
        (Self { center, observer }, changes)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: it is the observer this same center gave, and is removed once.
        unsafe { self.center.removeObserver(self.observer.as_ref()) };
    }
}

/// Whether macOS has the window light or dark. macOS has a light and a dark appearance of their
/// own for Increase Contrast, and GPUI takes any it does not know for light, so while that is on
/// the name is read here.
pub(crate) fn appearance(window: &Window) -> WindowAppearance {
    if !(Accessibility::MACOS.increase_contrast)() {
        return window.appearance();
    }
    let Some(on_main) = MainThreadMarker::new() else {
        return window.appearance();
    };
    let appearance = NSApplication::sharedApplication(on_main).effectiveAppearance();
    named(&appearance.name().to_string())
}

/// The appearance macOS calls `name`: `NSAppearanceNameDarkAqua`,
/// `NSAppearanceNameAccessibilityDarkAqua` and so on.
fn named(name: &str) -> WindowAppearance {
    if name.contains("Dark") {
        WindowAppearance::Dark
    } else {
        WindowAppearance::Light
    }
}

#[cfg(test)]
mod tests {
    use gpui::WindowAppearance;

    use objc2_app_kit::{NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification};

    use super::{Watch, named};

    /// Against macOS's own center, which tells only this process of what it posts itself.
    #[test]
    fn a_watch_says_when_macos_changes_a_display_setting() {
        let post = || {
            // SAFETY: the name is a constant of AppKit's, and there is no object.
            unsafe {
                NSWorkspace::sharedWorkspace()
                    .notificationCenter()
                    .postNotificationName_object(
                        NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
                        None,
                    );
            }
        };
        let (watch, mut changes) = Watch::start();
        assert!(changes.try_recv().is_err(), "nothing has changed");
        post();
        assert_eq!(changes.try_recv(), Ok(()));
        drop(watch);
        post();
        assert!(changes.try_recv().is_err(), "it is no longer watched");
    }

    #[test]
    fn the_dark_of_increase_contrast_is_dark() {
        for name in ["DarkAqua", "AccessibilityDarkAqua", "VibrantDark"] {
            let name = format!("NSAppearanceName{name}");
            assert_eq!(named(&name), WindowAppearance::Dark, "{name}");
        }
        for name in ["Aqua", "AccessibilityAqua", "VibrantLight"] {
            let name = format!("NSAppearanceName{name}");
            assert_eq!(named(&name), WindowAppearance::Light, "{name}");
        }
    }
}
