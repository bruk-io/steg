//! What the person has asked macOS for in Accessibility settings.

use gpui::{Window, WindowAppearance};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWorkspace};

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

    use super::named;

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
