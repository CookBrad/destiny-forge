mod recipes;

pub use recipes::{
    forge_status, recipe_costs_text, recipe_requirement_text, recipe_set_bonus_hint,
    try_craft_recipe, Recipe, RecipeBook,
};

#[derive(bevy::prelude::Event, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemForged;
