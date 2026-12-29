use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::combat::WeaponKind;
use crate::core::data_load::load_ron_from_assets_or_embedded;
use crate::items::{Inventory, MaterialId};
use crate::player::{weapon_kind_label, ArmorPiece, Loadout};

const RECIPES_PATH: &str = "assets/data/recipes.ron";
const EMBEDDED_RECIPES: &str = include_str!("../../assets/data/recipes.ron");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecipeOutput {
    Weapon(WeaponKind),
    Armor(ArmorPiece),
    Food(MaterialId),
    Item(MaterialId),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recipe {
    pub name: String,
    pub costs: Vec<(MaterialId, u32)>,
    pub output: RecipeOutput,
    #[serde(default)]
    pub requires_weapon: Option<WeaponKind>,
}

/// Runtime recipe list loaded from RON (disk or embedded).
#[derive(Resource, Clone, Debug)]
pub struct RecipeBook {
    pub recipes: Vec<Recipe>,
}

impl Default for RecipeBook {
    fn default() -> Self {
        Self::load()
    }
}

impl RecipeBook {
    pub fn load() -> Self {
        match load_ron_from_assets_or_embedded::<Vec<Recipe>>(
            RECIPES_PATH,
            EMBEDDED_RECIPES,
            "recipes",
        ) {
            Some(recipes) if !recipes.is_empty() => Self { recipes },
            Some(_) => {
                bevy::log::error!("Recipe list is empty; forge will have no recipes");
                Self {
                    recipes: Vec::new(),
                }
            }
            None => Self {
                recipes: Vec::new(),
            },
        }
    }

    pub fn get(&self, index: usize) -> Option<&Recipe> {
        self.recipes.get(index)
    }

    pub fn len(&self) -> usize {
        self.recipes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.recipes.is_empty()
    }
}

pub fn recipe_set_bonus_hint(recipe: &Recipe) -> Option<&'static str> {
    match recipe.output {
        RecipeOutput::Armor(_) => Some(
            "Set: 2pc +10% carve & −10% special CD · 4pc 35% KB resist & +10% attack",
        ),
        _ => None,
    }
}

pub fn can_craft_recipe(inventory: &Inventory, loadout: &Loadout, recipe: &Recipe) -> bool {
    if !inventory.has_materials(&recipe.costs) {
        return false;
    }

    if let RecipeOutput::Food(food) = recipe.output {
        if !has_room_after_costs(inventory, recipe, food) {
            return false;
        }
    }

    if let RecipeOutput::Item(material) = recipe.output {
        if !inventory.has_room_for(material) {
            return false;
        }
    }

    if let Some(required_weapon) = recipe.requires_weapon {
        if loadout.weapon != required_weapon {
            return false;
        }
    }

    true
}

pub fn try_craft_recipe(inventory: &mut Inventory, loadout: &mut Loadout, recipe: &Recipe) -> bool {
    if !can_craft_recipe(inventory, loadout, recipe) {
        return false;
    }

    for (material, amount) in &recipe.costs {
        if !inventory.try_remove(*material, *amount) {
            return false;
        }
    }

    match recipe.output {
        RecipeOutput::Weapon(weapon) => {
            if recipe.requires_weapon == Some(loadout.weapon) {
                loadout.upgrade_weapon(weapon);
            } else {
                loadout.equip_alternate_weapon(weapon);
            }
        }
        RecipeOutput::Armor(armor) => loadout.equip_forged_armor(armor),
        RecipeOutput::Food(food) => {
            inventory.try_add(food, 1);
        }
        RecipeOutput::Item(material) => {
            inventory.try_add(material, 1);
        }
    }

    true
}

fn has_room_after_costs(inventory: &Inventory, recipe: &Recipe, output: MaterialId) -> bool {
    let mut inventory_after_costs = inventory.clone();
    for (material, amount) in &recipe.costs {
        inventory_after_costs.try_remove(*material, *amount);
    }
    inventory_after_costs.try_add(output, 1) == 0
}

pub fn material_name(material: MaterialId) -> &'static str {
    material.display_name()
}

pub fn recipe_costs_text(inventory: &Inventory, recipe: &Recipe) -> String {
    recipe
        .costs
        .iter()
        .map(|(material, amount)| {
            format!(
                "{} {}/{}",
                material_name(*material),
                inventory.count(*material),
                amount
            )
        })
        .collect::<Vec<_>>()
        .join("  ·  ")
}

pub fn recipe_requirement_text(loadout: &Loadout, recipe: &Recipe) -> Option<String> {
    recipe.requires_weapon.map(|weapon| {
        let label = weapon_kind_label(weapon);
        if loadout.weapon == weapon {
            format!("Requires equipped {label} (ready)")
        } else {
            format!("Requires equipped {label}")
        }
    })
}

pub fn forge_status(inventory: &Inventory, loadout: &Loadout, recipe: &Recipe) -> String {
    if can_craft_recipe(inventory, loadout, recipe) {
        format!("{} is ready to craft.", recipe.name)
    } else if let Some(requirement) = recipe_requirement_text(loadout, recipe) {
        if loadout.weapon != recipe.requires_weapon.unwrap_or(loadout.weapon) {
            requirement
        } else {
            "Gather the required materials.".to_string()
        }
    } else {
        "Gather the required materials.".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::INVENTORY_SLOT_COUNT;

    fn book() -> RecipeBook {
        RecipeBook::load()
    }

    fn recipe_named(book: &RecipeBook, name: &str) -> Recipe {
        book.recipes
            .iter()
            .find(|r| r.name == name)
            .cloned()
            .unwrap_or_else(|| panic!("missing recipe {name}"))
    }

    #[test]
    fn loads_recipes_from_embedded_ron() {
        let book = book();
        assert!(
            book.len() >= 7,
            "expected weapon + armor recipes, got {}",
            book.len()
        );
    }

    #[test]
    fn crafts_iron_sword_when_materials_available() {
        let iron = recipe_named(&book(), "Iron Sword");
        let mut inventory = Inventory::default();
        let mut loadout = Loadout::default();
        inventory.try_add(MaterialId::SlimeGel, 5);
        inventory.try_add(MaterialId::IronOre, 3);

        assert!(try_craft_recipe(&mut inventory, &mut loadout, &iron));
        assert_eq!(loadout.weapon, WeaponKind::IronSword);
        assert_eq!(inventory.count(MaterialId::SlimeGel), 0);
        assert_eq!(inventory.count(MaterialId::IronOre), 0);
        assert_eq!(loadout.stash.weapons, vec![WeaponKind::RustySword]);
    }

    #[test]
    fn no_metal_recipe_uses_iron_scrap() {
        for recipe in &book().recipes {
            assert!(
                recipe
                    .costs
                    .iter()
                    .all(|(material, _)| *material != MaterialId::IronScrap),
                "{} still costs Iron Scrap",
                recipe.name
            );
        }
    }

    #[test]
    fn iron_sword_needs_ore_not_scrap() {
        let iron = recipe_named(&book(), "Iron Sword");
        let mut inventory = Inventory::default();
        let mut loadout = Loadout::default();
        inventory.try_add(MaterialId::SlimeGel, 5);
        inventory.try_add(MaterialId::IronScrap, 10);

        assert!(!try_craft_recipe(&mut inventory, &mut loadout, &iron));
        assert_eq!(loadout.weapon, WeaponKind::RustySword);
    }

    #[test]
    fn iron_pickaxe_forges_from_five_iron_ore() {
        let iron_pickaxe = recipe_named(&book(), "Iron Pickaxe");
        assert_eq!(iron_pickaxe.costs, vec![(MaterialId::IronOre, 5)]);
        let mut inventory = Inventory::default();
        let mut loadout = Loadout::default();
        inventory.try_add(MaterialId::IronOre, 5);

        assert!(try_craft_recipe(
            &mut inventory,
            &mut loadout,
            &iron_pickaxe
        ));
        assert_eq!(inventory.count(MaterialId::PickaxeTier2), 1);
        assert_eq!(inventory.count(MaterialId::IronOre), 0);
        assert_eq!(loadout.weapon, WeaponKind::RustySword);
    }

    #[test]
    fn iron_pickaxe_alternate_takes_three_copper_ore() {
        let copper_bound_iron_pickaxe = recipe_named(&book(), "Iron Pickaxe (copper-bound)");
        assert_eq!(
            copper_bound_iron_pickaxe.costs,
            vec![(MaterialId::CopperOre, 3)]
        );
        let mut inventory = Inventory::default();
        let mut loadout = Loadout::default();
        inventory.try_add(MaterialId::CopperOre, 3);

        assert!(try_craft_recipe(
            &mut inventory,
            &mut loadout,
            &copper_bound_iron_pickaxe
        ));
        assert_eq!(inventory.count(MaterialId::PickaxeTier2), 1);
        assert_eq!(inventory.count(MaterialId::CopperOre), 0);
    }

    #[test]
    fn slime_blade_consumes_iron_sword_instead_of_stashing() {
        let blade = recipe_named(&book(), "Slime Blade");
        let mut inventory = Inventory::default();
        let mut loadout = Loadout::default();
        inventory.try_add(MaterialId::SlimeCore, 2);
        inventory.try_add(MaterialId::RoyalSlimeCore, 1);

        assert!(!try_craft_recipe(
            &mut inventory,
            &mut loadout,
            &blade
        ));

        loadout.weapon = WeaponKind::IronSword;
        assert!(try_craft_recipe(
            &mut inventory,
            &mut loadout,
            &blade
        ));
        assert_eq!(loadout.weapon, WeaponKind::SlimeBlade);
        assert_eq!(inventory.count(MaterialId::RoyalSlimeCore), 0);
        assert!(!loadout.stash.weapons.contains(&WeaponKind::IronSword));
    }

    #[test]
    fn armor_piece_equips_into_slot() {
        let helm = recipe_named(&book(), "Slime Helm");
        let mut inventory = Inventory::default();
        let mut loadout = Loadout::default();
        inventory.try_add(MaterialId::SlimeGel, 4);

        assert!(try_craft_recipe(&mut inventory, &mut loadout, &helm));
        assert_eq!(loadout.armor.helm, Some(ArmorPiece::Helm));
    }

    #[test]
    fn baking_bread_consumes_one_lumen_tuber_and_fails_without_one() {
        let bread = recipe_named(&book(), "Bread");
        let mut inventory = Inventory::default();
        let mut loadout = Loadout::default();
        assert!(!try_craft_recipe(&mut inventory, &mut loadout, &bread));
        assert_eq!(inventory.count(MaterialId::Bread), 0);
        inventory.try_add(MaterialId::Potato, 1);
        assert!(try_craft_recipe(&mut inventory, &mut loadout, &bread));
        assert_eq!(inventory.count(MaterialId::Potato), 0);
        assert_eq!(inventory.count(MaterialId::Bread), 1);
    }

    #[test]
    fn cooks_food_from_starter_crops_into_inventory() {
        let book = book();
        let mut inventory = Inventory::default();
        let mut loadout = Loadout::default();
        inventory.try_add(MaterialId::Turnip, 3);
        inventory.try_add(MaterialId::Potato, 2);

        let roast = recipe_named(&book, "Roast Turnip");
        assert!(try_craft_recipe(&mut inventory, &mut loadout, &roast));
        assert_eq!(inventory.count(MaterialId::RoastTurnip), 1);
        assert_eq!(inventory.count(MaterialId::Turnip), 1);

        let stew = recipe_named(&book, "Potato Stew");
        assert!(try_craft_recipe(&mut inventory, &mut loadout, &stew));
        assert_eq!(inventory.count(MaterialId::PotatoStew), 1);
        assert_eq!(inventory.count(MaterialId::Potato), 0);
        assert_eq!(inventory.count(MaterialId::Turnip), 0);
        assert_eq!(loadout, Loadout::default());
    }

    #[test]
    fn cooking_with_full_inventory_keeps_ingredients() {
        let roast = recipe_named(&book(), "Roast Turnip");
        let mut inventory = Inventory::default();
        let mut loadout = Loadout::default();
        inventory.try_add(MaterialId::Turnip, 99 + 2);
        let filler = (INVENTORY_SLOT_COUNT as u32 - 2) * 99;
        assert_eq!(inventory.try_add(MaterialId::Fang, filler), 0);

        assert!(!try_craft_recipe(&mut inventory, &mut loadout, &roast));
        assert_eq!(inventory.count(MaterialId::Turnip), 101);
        assert_eq!(inventory.count(MaterialId::RoastTurnip), 0);
    }

    #[test]
    fn invalid_ron_returns_none_from_loader() {
        use crate::core::data_load::load_ron_from_assets_or_embedded;
        let result: Option<Vec<Recipe>> =
            load_ron_from_assets_or_embedded("assets/data/__missing_recipes.ron", "not valid", "t");
        assert!(result.is_none());
    }
}
