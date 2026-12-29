//! Crop kinds and plot stage transitions — pure logic for tests.

use serde::{Deserialize, Serialize};

use crate::items::MaterialId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CropKind {
    Turnip,
    Potato,
}

impl CropKind {
    pub fn seed_material(self) -> MaterialId {
        match self {
            Self::Turnip => MaterialId::TurnipSeed,
            Self::Potato => MaterialId::PotatoSeed,
        }
    }

    pub fn harvest_material(self) -> MaterialId {
        match self {
            Self::Turnip => MaterialId::Turnip,
            Self::Potato => MaterialId::Potato,
        }
    }

    pub fn days_to_mature(self) -> u8 {
        match self {
            Self::Turnip => 2,
            Self::Potato => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Turnip => "Glimmerbulb",
            Self::Potato => "Lumen Tuber",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlotStage {
    #[default]
    Soil,
    Tilled { empty_nights: u8 },
    Growing {
        crop: CropKind,
        days: u8,
        watered: bool,
    },
    Ready {
        crop: CropKind,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FarmActionResult {
    Tilled,
    Planted(CropKind),
    Watered,
    Harvested { crop: CropKind, amount: u32 },
    RevertedToSoil,
    Failed(&'static str),
}

pub fn till_plot(stage: PlotStage) -> (PlotStage, FarmActionResult) {
    match stage {
        PlotStage::Soil => (PlotStage::Tilled { empty_nights: 0 }, FarmActionResult::Tilled),
        _ => (stage, FarmActionResult::Failed("already worked soil")),
    }
}

pub fn plant_plot(stage: PlotStage, crop: CropKind) -> (PlotStage, FarmActionResult) {
    match stage {
        PlotStage::Tilled { .. } => (
            PlotStage::Growing {
                crop,
                days: 0,
                watered: false,
            },
            FarmActionResult::Planted(crop),
        ),
        _ => (stage, FarmActionResult::Failed("till before planting")),
    }
}

pub fn water_plot(stage: PlotStage) -> (PlotStage, FarmActionResult) {
    match stage {
        PlotStage::Growing {
            crop,
            days,
            watered: false,
        } => (
            PlotStage::Growing {
                crop,
                days,
                watered: true,
            },
            FarmActionResult::Watered,
        ),
        PlotStage::Growing { watered: true, .. } => {
            (stage, FarmActionResult::Failed("already watered today"))
        }
        _ => (stage, FarmActionResult::Failed("nothing to water")),
    }
}

pub fn revert_empty_tilled_plot(stage: PlotStage) -> (PlotStage, FarmActionResult) {
    match stage {
        PlotStage::Tilled { .. } => (PlotStage::Soil, FarmActionResult::RevertedToSoil),
        _ => (stage, FarmActionResult::Failed("no empty tilled soil")),
    }
}

pub fn harvest_plot(stage: PlotStage) -> (PlotStage, FarmActionResult) {
    match stage {
        PlotStage::Ready { crop } => (
            PlotStage::Tilled { empty_nights: 0 },
            FarmActionResult::Harvested { crop, amount: 1 },
        ),
        _ => (stage, FarmActionResult::Failed("not ready to harvest")),
    }
}

const UNTILLED_AFTER_EMPTY_NIGHTS: u8 = 3;

/// Night growth tick: watered crops gain a day; mature becomes ready; water resets.
pub fn advance_plot_day(stage: PlotStage) -> PlotStage {
    match stage {
        PlotStage::Tilled { empty_nights } => advance_empty_tilled_plot(empty_nights),
        PlotStage::Growing {
            crop,
            days,
            watered: true,
        } => {
            let next_days = days.saturating_add(1);
            if next_days >= crop.days_to_mature() {
                PlotStage::Ready { crop }
            } else {
                PlotStage::Growing {
                    crop,
                    days: next_days,
                    watered: false,
                }
            }
        }
        PlotStage::Growing {
            crop,
            days,
            watered: false,
        } => PlotStage::Growing {
            crop,
            days,
            watered: false,
        },
        other => other,
    }
}

fn advance_empty_tilled_plot(empty_nights: u8) -> PlotStage {
    let next_empty_nights = empty_nights.saturating_add(1);
    if next_empty_nights >= UNTILLED_AFTER_EMPTY_NIGHTS {
        PlotStage::Soil
    } else {
        PlotStage::Tilled {
            empty_nights: next_empty_nights,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn painted_crop_names_replace_the_file_ids() {
        assert_eq!(CropKind::Turnip.label(), "Glimmerbulb");
        assert_eq!(CropKind::Potato.label(), "Lumen Tuber");
        assert_eq!(MaterialId::Turnip.display_name(), "Glimmerbulb");
        assert_eq!(MaterialId::Potato.display_name(), "Lumen Tuber");
        assert_eq!(MaterialId::TurnipSeed.display_name(), "Glimmerbulb Seed");
        assert_eq!(MaterialId::PotatoSeed.display_name(), "Lumen Tuber Seed");
    }

    #[test]
    fn full_grow_cycle_turnip() {
        let (s, r) = till_plot(PlotStage::Soil);
        assert_eq!(r, FarmActionResult::Tilled);
        let (s, r) = plant_plot(s, CropKind::Turnip);
        assert!(matches!(r, FarmActionResult::Planted(CropKind::Turnip)));
        let (s, r) = water_plot(s);
        assert_eq!(r, FarmActionResult::Watered);
        let s = advance_plot_day(s);
        assert!(matches!(
            s,
            PlotStage::Growing {
                days: 1,
                watered: false,
                ..
            }
        ));
        let (s, _) = water_plot(s);
        let s = advance_plot_day(s);
        assert_eq!(
            s,
            PlotStage::Ready {
                crop: CropKind::Turnip
            }
        );
        let (s, r) = harvest_plot(s);
        assert_eq!(s, PlotStage::Tilled { empty_nights: 0 });
        assert_eq!(
            r,
            FarmActionResult::Harvested {
                crop: CropKind::Turnip,
                amount: 1
            }
        );
    }

    #[test]
    fn unwatered_crop_does_not_grow() {
        let (s, _) = till_plot(PlotStage::Soil);
        let (s, _) = plant_plot(s, CropKind::Potato);
        let s = advance_plot_day(s);
        assert!(matches!(
            s,
            PlotStage::Growing {
                days: 0,
                watered: false,
                ..
            }
        ));
    }

    #[test]
    fn an_empty_tilled_plot_reverts_to_soil_on_the_third_night() {
        let tilled = PlotStage::Tilled { empty_nights: 0 };
        let after_one = advance_plot_day(tilled);
        assert_eq!(after_one, PlotStage::Tilled { empty_nights: 1 });
        let after_two = advance_plot_day(after_one);
        assert_eq!(after_two, PlotStage::Tilled { empty_nights: 2 });
        assert_eq!(advance_plot_day(after_two), PlotStage::Soil);
    }

    #[test]
    fn a_harvested_plot_starts_its_three_empty_nights_again() {
        let ready = PlotStage::Ready {
            crop: CropKind::Potato,
        };
        let (harvested, _) = harvest_plot(ready);
        let after_two = advance_plot_day(advance_plot_day(harvested));
        assert_eq!(after_two, PlotStage::Tilled { empty_nights: 2 });
        let (replanted, _) = plant_plot(after_two, CropKind::Turnip);
        assert_eq!(
            replanted,
            PlotStage::Growing {
                crop: CropKind::Turnip,
                days: 0,
                watered: false,
            }
        );
        let (harvested_again, _) = harvest_plot(PlotStage::Ready {
            crop: CropKind::Turnip,
        });
        assert_eq!(harvested_again, PlotStage::Tilled { empty_nights: 0 });
    }

    #[test]
    fn watering_an_empty_tilled_plot_does_not_reset_its_empty_nights() {
        let aged = PlotStage::Tilled { empty_nights: 2 };
        let (after_water, result) = water_plot(aged);
        assert_eq!(after_water, aged);
        assert_eq!(result, FarmActionResult::Failed("nothing to water"));
        assert_eq!(advance_plot_day(after_water), PlotStage::Soil);
    }

    #[test]
    fn reverting_an_empty_tilled_plot_returns_it_to_soil() {
        let (stage, result) = revert_empty_tilled_plot(PlotStage::Tilled { empty_nights: 1 });
        assert_eq!(stage, PlotStage::Soil);
        assert_eq!(result, FarmActionResult::RevertedToSoil);
    }

    #[test]
    fn reverting_leaves_soil_and_planted_plots_unchanged() {
        assert_eq!(
            revert_empty_tilled_plot(PlotStage::Soil),
            (PlotStage::Soil, FarmActionResult::Failed("no empty tilled soil"))
        );
        let growing = PlotStage::Growing {
            crop: CropKind::Turnip,
            days: 1,
            watered: false,
        };
        assert_eq!(revert_empty_tilled_plot(growing).0, growing);
        let ready = PlotStage::Ready {
            crop: CropKind::Potato,
        };
        assert_eq!(revert_empty_tilled_plot(ready).0, ready);
    }

    #[test]
    fn default_plot_stage_is_soil() {
        assert_eq!(PlotStage::default(), PlotStage::Soil);
    }
}
