use std::collections::HashMap;
use bevy::prelude::*;
use bevy::sprite::{BorderRect, SliceScaleMode, TextureSlicer};
use bevy::ui::widget::{ImageNode, NodeImageMode};
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;
use serde::Deserialize;

use crate::farming::ActionBar;
use crate::items::quality::ItemQuality;
use crate::items::{Inventory, MaterialId};
use super::item_icons::{ItemIconSource, ItemIcons};

const CARD_WIDTH: f32 = 400.0;
const CARD_HEIGHT: f32 = 132.0;
const CURSOR_GAP: f32 = 18.0;
const INK: Color = Color::srgb(42.0 / 255.0, 31.0 / 255.0, 24.0 / 255.0);

#[derive(Deserialize)]
struct ItemCardText {
    description: String,
    source: String,
}

#[derive(Resource)]
pub(crate) struct DescriptionCardArt {
    background: Handle<Image>,
    texts: HashMap<MaterialId, ItemCardText>,
}

#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) struct DescriptionCard {
    material: MaterialId,
    quality: ItemQuality,
    count: u32,
}

fn parse_item_cards() -> HashMap<MaterialId, ItemCardText> {
    ron::from_str(include_str!("../../assets/data/item_cards.ron")).expect("shipped item cards are valid RON")
}

pub(crate) fn load_description_card_art(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(DescriptionCardArt {
        background: super::inventory_art::load_linear_image(&asset_server, "ui/inventory/tooltip.png"),
        texts: parse_item_cards(),
    });
}

pub(crate) fn show_description_card(
    mut commands: Commands,
    art: Option<Res<DescriptionCardArt>>,
    icons: Option<Res<ItemIcons>>,
    inventory: Option<Res<Inventory>>,
    action_bar: Option<Res<ActionBar>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    slots: Query<(&ItemIconSource, Option<&Interaction>, Option<&RelativeCursorPosition>)>,
    mut cards: Query<(Entity, &DescriptionCard, &mut Node)>,
) {
    let (Some(art), Some(icons), Some(inventory)) = (art, icons, inventory) else { return };
    let window = windows.iter().next();
    let cursor = window.and_then(|window| window.cursor_position());
    let index = hovered_inventory_index(&slots, action_bar.as_deref());
    let desired = index
        .and_then(|index| inventory.slots.get(index))
        .and_then(|stack| stack.material.filter(|_| stack.count > 0).map(|material| DescriptionCard { material, quality: stack.quality, count: stack.count }));
    let (Some(window), Some(cursor), Some(desired)) = (window, cursor, desired) else {
        for (entity, _, _) in &cards {
            commands.entity(entity).try_despawn_recursive();
        }
        return;
    };
    let position = card_position(cursor, Vec2::new(window.width(), window.height()));
    for (entity, card, mut node) in &mut cards {
        if *card == desired {
            node.left = Val::Px(position.x);
            node.top = Val::Px(position.y);
            return;
        }
        commands.entity(entity).try_despawn_recursive();
    }
    spawn_card(&mut commands, &art, &icons, desired, position);
}

fn hovered_inventory_index(
    slots: &Query<(&ItemIconSource, Option<&Interaction>, Option<&RelativeCursorPosition>)>,
    action_bar: Option<&ActionBar>,
) -> Option<usize> {
    let mut bar_index = None;
    for (source, interaction, cursor) in slots {
        match *source {
            ItemIconSource::Drag(_) => return None,
            ItemIconSource::Inventory(index) => {
                if matches!(interaction, Some(Interaction::Hovered | Interaction::Pressed)) {
                    return Some(index);
                }
            }
            ItemIconSource::ActionBar(index) => {
                if cursor.is_some_and(RelativeCursorPosition::mouse_over) {
                    bar_index = action_bar.and_then(|bar| bar.held_inventory_slot(index).ok().flatten());
                }
            }
        }
    }
    bar_index
}

fn card_position(cursor: Vec2, window: Vec2) -> Vec2 {
    Vec2::new(
        axis_position(cursor.x, window.x, CARD_WIDTH),
        axis_position(cursor.y, window.y, CARD_HEIGHT),
    )
}

fn axis_position(cursor: f32, window: f32, size: f32) -> f32 {
    let after = cursor + CURSOR_GAP;
    let start = if after + size > window { cursor - CURSOR_GAP - size } else { after };
    start.max(0.0)
}

fn spawn_card(commands: &mut Commands, art: &DescriptionCardArt, icons: &ItemIcons, card: DescriptionCard, position: Vec2) {
    let background = ImageNode::new(art.background.clone()).with_mode(NodeImageMode::Sliced(TextureSlicer {
        border: BorderRect { left: 70.0, right: 70.0, top: 60.0, bottom: 60.0 },
        center_scale_mode: SliceScaleMode::Stretch,
        sides_scale_mode: SliceScaleMode::Stretch,
        max_corner_scale: 0.4,
    }));
    let (description, source) = art.texts.get(&card.material)
        .map(|text| (text.description.clone(), text.source.clone()))
        .unwrap_or_else(|| (card.material.description().to_string(), String::new()));
    commands.spawn((
        card,
        background,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(position.x),
            top: Val::Px(position.y),
            width: Val::Px(CARD_WIDTH),
            min_height: Val::Px(CARD_HEIGHT),
            align_items: AlignItems::Center,
            column_gap: Val::Px(12.0),
            padding: UiRect::axes(Val::Px(22.0), Val::Px(18.0)),
            ..default()
        },
        GlobalZIndex(450),
    )).with_children(|root| {
        if let Some(icon) = icons.for_material(card.material) {
            root.spawn((icon.clone(), icon_node()));
        } else {
            let (color, label) = super::inventory_window::material_visual(card.material);
            root.spawn((icon_node(), BackgroundColor(color))).with_children(|swatch| {
                swatch.spawn((Text::new(label), TextFont { font_size: 11.0, ..default() }, TextColor(Color::srgb(0.95, 0.95, 0.98))));
            });
        }
        root.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_shrink: 1.0, row_gap: Val::Px(3.0), ..default() })
            .with_children(|text| {
                text.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() }).with_children(|title| {
                    title.spawn(card_text(card.material.display_name().to_string(), 20.0));
                    if let Some(star) = icons.quality_image(card.quality) {
                        title.spawn((star.clone(), Node { width: Val::Px(18.0), height: Val::Px(18.0), ..default() }));
                        title.spawn(card_text(format!("{:?}", card.quality), 14.0));
                    }
                });
                text.spawn(card_text(format!("{} · Stack of {}", card.material.category().label(), card.count), 13.0));
                text.spawn(card_text(description, 13.0));
                if !source.is_empty() {
                    text.spawn(card_text(source, 13.0));
                }
            });
    });
}

fn icon_node() -> Node {
    Node { width: Val::Px(48.0), height: Val::Px(48.0), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }
}

fn card_text(text: String, font_size: f32) -> (Text, TextFont, TextColor) {
    (Text::new(text), TextFont { font_size, ..default() }, TextColor(INK))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_item_cards_have_descriptions_and_sources() {
        let cards = parse_item_cards();
        assert_eq!(cards.len(), 22);
        for entry in super::super::item_icons::parse_icon_index().icons.values() {
            if let Some(material) = entry.material {
                let card = cards.get(&material).expect("every painted item has a card");
                assert!(!card.description.is_empty());
                assert!(card.source.starts_with("Source: "));
            }
        }
        let image = image::open(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ui/inventory/tooltip.png")).unwrap();
        assert_eq!((image.width(), image.height()), (384, 320));
    }

    #[test]
    fn hovering_inventory_and_action_bar_shows_description_cards_until_hidden() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<Inventory>()
            .init_resource::<ActionBar>()
            .add_systems(PreStartup, (super::super::item_icons::load_item_icons, load_description_card_art))
            .add_systems(Update, show_description_card);
        {
            let mut inventory = app.world_mut().resource_mut::<Inventory>();
            inventory.slots[0].material = Some(MaterialId::Potato);
            inventory.slots[0].count = 4;
            inventory.slots[0].quality = ItemQuality::Gold;
            inventory.slots[1].material = Some(MaterialId::CopperOre);
            inventory.slots[1].count = 2;
        }
        app.world_mut().resource_mut::<ActionBar>().assign_held_inventory_slot(0, 1).unwrap();
        let mut window = Window { resolution: bevy::window::WindowResolution::new(1280.0, 720.0), ..default() };
        window.set_cursor_position(Some(Vec2::new(100.0, 80.0)));
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        let slot = app.world_mut().spawn((ItemIconSource::Inventory(0), Interaction::Hovered)).id();
        app.update();

        assert_eq!(visible_images(&mut app), vec![
            "ui/icons/crops.png".to_string(),
            "ui/icons/overlays.png".to_string(),
            "ui/inventory/tooltip.png".to_string(),
        ]);
        assert_eq!(texts(&mut app), vec![
            "A knobby tuber with pale glowing facets.",
            "Crop · Stack of 4",
            "Gold",
            "Lumen Tuber",
            "Source: harvest in spring",
        ]);
        let mut cards = app.world_mut().query_filtered::<&Node, With<DescriptionCard>>();
        let node = cards.single(app.world());
        assert_eq!((node.left, node.top), (Val::Px(118.0), Val::Px(98.0)));

        app.world_mut().get_mut::<Window>(window).unwrap().set_cursor_position(Some(Vec2::new(1270.0, 710.0)));
        *app.world_mut().get_mut::<Interaction>(slot).unwrap() = Interaction::None;
        let bar = app.world_mut().spawn((ItemIconSource::ActionBar(0), RelativeCursorPosition {
            normalized_visible_node_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
            normalized: Some(Vec2::splat(0.5)),
        })).id();
        app.update();
        assert_eq!(texts(&mut app), vec![
            "Copper Ore",
            "Copper ore from the homestead mine. Forge material.",
            "Cu",
            "Ore · Stack of 2",
            "Source: homestead mine",
        ]);
        let mut cards = app.world_mut().query_filtered::<&Node, With<DescriptionCard>>();
        let node = cards.single(app.world());
        assert_eq!((node.left, node.top), (Val::Px(852.0), Val::Px(560.0)));

        let ghost = app.world_mut().spawn(ItemIconSource::Drag(0)).id();
        app.update();
        assert_eq!(card_count(&mut app), 0);
        app.world_mut().despawn(ghost);
        app.update();
        assert_eq!(card_count(&mut app), 1);

        app.world_mut().resource_mut::<Inventory>().slots[1].count = 0;
        app.update();
        assert_eq!(card_count(&mut app), 0);
        app.world_mut().despawn(bar);
        app.update();
        assert_eq!(card_count(&mut app), 0);
    }

    fn card_count(app: &mut App) -> usize {
        app.world_mut().query::<&DescriptionCard>().iter(app.world()).count()
    }

    fn texts(app: &mut App) -> Vec<String> {
        let mut texts: Vec<String> = app.world_mut().query::<&Text>().iter(app.world()).map(|text| text.0.clone()).collect();
        texts.sort();
        texts
    }

    fn visible_images(app: &mut App) -> Vec<String> {
        let mut images: Vec<String> = app.world_mut().query::<&ImageNode>().iter(app.world())
            .map(|image| image.image.path().unwrap().path().to_str().unwrap().to_string()).collect();
        images.sort();
        images
    }
}
