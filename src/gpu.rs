//! Chooses the graphics card that draws the window.
//!
//! The low-power one, unless [`Settings::fast_gpu`](crate::settings::Settings::fast_gpu) is on.
//! That option only does something, and can only be changed, where there is a [choice](has_choice).
//!
//! # Design decisions
//!
//! - Low power is the default: the window is small and mostly still, and the other card costs
//!   battery and heat for as long as it is open. The option is for when the low-power one has
//!   trouble, such as a faulty driver.
//! - The card is chosen before eframe hands over the saved settings, so this looks for the one
//!   value in the file itself. Rejected: parsing the file, which needs `ron` as a dependency, and
//!   a file of its own, which "Reset to defaults" and eframe's saving would not cover.
//! - A change applies from the next start. Changing the card of an open window would mean
//!   creating the window again.

use std::fs;

use eframe::{
    egui_wgpu::{RenderState, WgpuConfiguration, WgpuSetupCreateNew},
    wgpu::{Backend, DeviceType, PowerPreference},
};

use crate::defines::APP_ID;

/// eframe's default setup, but with the graphics card that the user wants. The environment variable
/// `WGPU_POWER_PREF` (`low` or `high`) goes first, as it does in eframe.
pub fn configuration() -> WgpuConfiguration {
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.power_preference = PowerPreference::from_env().unwrap_or_else(|| {
        let saved = eframe::storage_dir(APP_ID)
            .and_then(|folder| fs::read_to_string(folder.join("app.ron")).ok());
        preference(&saved.unwrap_or_default())
    });
    WgpuConfiguration {
        wgpu_setup: setup.into(),
        ..Default::default()
    }
}

/// What the text of the settings file asks for.
fn preference(saved: &str) -> PowerPreference {
    if saved.contains("fast_gpu:true") {
        PowerPreference::HighPerformance
    } else {
        PowerPreference::LowPower
    }
}

/// Whether the option makes a difference on this computer.
pub fn has_choice(state: &RenderState) -> bool {
    let cards = state.available_adapters.iter().map(|adapter| {
        let info = adapter.get_info();
        (info.backend, info.device_type)
    });
    offers_choice(cards)
}

/// `wgpu` only tells built-in cards from separate ones, so it takes one of each. Counting them
/// doesn't work: a card is listed once for each system it can be used through, such as Vulkan and
/// DirectX. OpenGL is left out, as it doesn't say what kind a card is and `wgpu` has to guess.
fn offers_choice(cards: impl Iterator<Item = (Backend, DeviceType)>) -> bool {
    let kinds: Vec<DeviceType> = cards
        .filter(|(backend, _)| *backend != Backend::Gl)
        .map(|(_, kind)| kind)
        .collect();
    kinds.contains(&DeviceType::IntegratedGpu) && kinds.contains(&DeviceType::DiscreteGpu)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn the_saved_option_is_found_in_the_file() {
        // The same way that eframe writes it: a text inside another
        let saved = |fast_gpu| {
            let settings = Settings {
                fast_gpu,
                ..Default::default()
            };
            let mut storage = crate::settings::tests::MemoryStorage::default();
            crate::settings::store(&mut storage, &settings, &Default::default());
            format!("{:?}", storage.0)
        };
        assert_eq!(preference(&saved(true)), PowerPreference::HighPerformance);
        assert_eq!(preference(&saved(false)), PowerPreference::LowPower);
    }

    #[test]
    fn low_power_is_the_default() {
        for saved in ["", "not a settings file"] {
            assert_eq!(preference(saved), PowerPreference::LowPower);
        }
    }

    #[test]
    fn a_choice_takes_a_built_in_and_a_separate_card() {
        use Backend::{Dx12, Gl, Vulkan};
        use DeviceType::{Cpu, DiscreteGpu, IntegratedGpu};

        let offers = |cards: &[(Backend, DeviceType)]| offers_choice(cards.iter().copied());
        assert!(offers(&[(Dx12, IntegratedGpu), (Dx12, DiscreteGpu)]));
        assert!(!offers(&[]));
        // One card through two systems, and the software one that Windows adds
        assert!(!offers(&[
            (Vulkan, DiscreteGpu),
            (Dx12, DiscreteGpu),
            (Dx12, Cpu)
        ]));
        assert!(!offers(&[(Vulkan, IntegratedGpu), (Gl, DiscreteGpu)]));
    }
}
