//! Saturation, paper colour and black level through the Magnification API's full-screen colour
//! effect. The compositor applies it to every monitor; nothing is captured. Windows drops the
//! effect when the process exits, even after a crash, so there is nothing to restore at launch.

use crate::color::{Matrix, IDENTITY};
use windows_sys::Win32::UI::Magnification::{
    MagInitialize, MagSetFullscreenColorEffect, MagUninitialize, MAGCOLOREFFECT,
};

#[derive(Default)]
pub struct Mag {
    initialized: bool,
    last: Option<Matrix>,
}

impl Mag {
    /// Applies `m`. Returns false if Windows refused (another app owns the effect, or the
    /// Magnification API is unavailable).
    pub fn set(&mut self, m: Matrix) -> bool {
        if !self.initialized {
            if unsafe { MagInitialize() } == 0 {
                return false;
            }
            self.initialized = true;
        }
        if self.last == Some(m) {
            return true;
        }
        let effect = MAGCOLOREFFECT { transform: m };
        let ok = unsafe { MagSetFullscreenColorEffect(&effect) } != 0;
        self.last = ok.then_some(m);
        ok
    }

    /// Forgets the cached matrix, so the next `set` reapplies it (after wake or display changes).
    pub fn invalidate(&mut self) {
        self.last = None;
    }

    pub fn clear(&mut self) {
        if self.initialized {
            let effect = MAGCOLOREFFECT { transform: IDENTITY };
            unsafe {
                MagSetFullscreenColorEffect(&effect);
                MagUninitialize();
            }
            self.initialized = false;
            self.last = None;
        }
    }
}

impl Drop for Mag {
    fn drop(&mut self) {
        self.clear();
    }
}
