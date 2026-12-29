use std::collections::HashMap;
use bevy::prelude::*;
use bevy::ui::widget::{ImageNode, NodeImageMode};
use serde::Deserialize;
use crate::farming::ActionBar;
use crate::items::{Inventory, MaterialId};

#[derive(Deserialize)]
pub(crate) struct IconIndex {
    pub icons: HashMap<String, IconEntry>,
}

#[derive(Deserialize)]
pub(crate) struct IconEntry {
    pub material: Option<MaterialId>,
    pub atlas: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl IconEntry {
    pub fn rect(&self) -> Rect {
        Rect::new(self.x, self.y, self.x + self.width, self.y + self.height)
    }
}

#[derive(Resource, Default)]
pub(crate) struct ItemIcons {
    pub icons: HashMap<String, (MaterialId, ImageNode)>,
    waiting_for_mipmaps: Vec<Handle<Image>>,
}

#[derive(Component, Clone, Copy)]
pub(crate) enum ItemIconSource {
    Inventory(usize),
    ActionBar(usize),
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemIconLayer {
    Inventory,
    ActionBarFallback,
    ActionBarPainted,
}

pub(crate) fn parse_icon_index() -> IconIndex {
    ron::from_str(include_str!("../../assets/ui/icons/icons.ron")).expect("shipped item icon index is valid RON")
}

pub(crate) fn load_item_icons(mut commands: Commands, asset_server: Res<AssetServer>) {
    let mut icons = ItemIcons::default();
    for (id, entry) in parse_icon_index().icons {
        let Some(material) = entry.material else { continue };
        let image = super::inventory_art::load_linear_image(&asset_server, &format!("ui/icons/{}.png", entry.atlas));
        if !icons.waiting_for_mipmaps.contains(&image) {
            icons.waiting_for_mipmaps.push(image.clone());
        }
        icons.icons.insert(id, (material, ImageNode::new(image).with_rect(entry.rect()).with_mode(NodeImageMode::Stretch)));
    }
    commands.insert_resource(icons);
}

pub(crate) fn generate_item_icon_mipmaps(icons: Option<ResMut<ItemIcons>>, mut images: ResMut<Assets<Image>>) {
    let Some(mut icons) = icons else { return };
    icons.waiting_for_mipmaps.retain(|handle| match images.get_mut(handle) {
        Some(image) => {
            crate::graphics::painted_sprites::add_mip_chain(image);
            false
        }
        None => true,
    });
}

pub(crate) fn paint_item_icons(
    icons: Option<Res<ItemIcons>>,
    inventory: Option<Res<Inventory>>,
    action_bar: Option<Res<ActionBar>>,
    slots: Query<(&ItemIconSource, &Children)>,
    mut layers: Query<(Entity, &ItemIconLayer, &mut Node, Option<&mut ImageNode>, Option<&mut BackgroundColor>, Option<&mut Visibility>, Option<&Children>)>,
    mut borders: Query<&mut BorderColor>,
    mut labels: Query<&mut Visibility, (With<super::inventory_window::InventoryIconLabel>, Without<ItemIconLayer>)>,
) {
    let (Some(icons), Some(inventory)) = (icons, inventory) else { return };
    for (source, children) in &slots {
        let index = match *source {
            ItemIconSource::Inventory(index) => Some(index),
            ItemIconSource::ActionBar(index) => action_bar.as_ref().and_then(|bar| bar.held_inventory_slot(index).ok().flatten()),
        };
        let material = index.and_then(|index| inventory.slots.get(index)).and_then(|stack| stack.material.filter(|_| stack.count > 0));
        let icon = material.and_then(|material| icons.for_material(material));
        for child in children.iter() {
            let Ok((entity, layer, mut node, image, background, visibility, children)) = layers.get_mut(*child) else { continue };
            match layer {
                ItemIconLayer::Inventory => {
                    if let Some(mut image) = image {
                        set_image(&mut image, icon);
                    }
                    let size = if icon.is_some() { 48.0 } else { 38.0 };
                    if node.width != Val::Px(size) {
                        node.width = Val::Px(size);
                        node.height = Val::Px(size);
                        node.border = UiRect::all(Val::Px(if icon.is_some() { 0.0 } else { 1.0 }));
                    }
                    if let Ok(mut border) = borders.get_mut(entity) {
                        border.set_if_neq(BorderColor(if icon.is_some() { Color::NONE } else { Color::srgba(0.0, 0.0, 0.0, 0.35) }));
                    }
                    if icon.is_some() {
                        if let Some(mut background) = background {
                            background.set_if_neq(BackgroundColor(Color::NONE));
                        }
                    }
                    for label in children.into_iter().flatten() {
                        if let Ok(mut visibility) = labels.get_mut(*label) {
                            visibility.set_if_neq(if icon.is_some() { Visibility::Hidden } else { Visibility::Inherited });
                        }
                    }
                }
                ItemIconLayer::ActionBarFallback => {
                    if let Some(mut visibility) = visibility {
                        visibility.set_if_neq(shown(material.is_some() && icon.is_none()));
                    }
                }
                ItemIconLayer::ActionBarPainted => {
                    if let Some(mut image) = image {
                        set_image(&mut image, icon);
                    }
                    if let Some(mut visibility) = visibility {
                        visibility.set_if_neq(shown(icon.is_some()));
                    }
                }
            }
        }
    }
}

impl ItemIcons {
    pub fn for_material(&self, material: MaterialId) -> Option<&ImageNode> {
        self.icons.values().find(|(item, _)| *item == material).map(|(_, image)| image)
    }
}

fn set_image(image: &mut Mut<ImageNode>, icon: Option<&ImageNode>) {
    let desired = icon.cloned().unwrap_or_default();
    if image.image != desired.image || image.rect != desired.rect {
        **image = desired;
    }
}

fn shown(visible: bool) -> Visibility {
    if visible { Visibility::Visible } else { Visibility::Hidden }
}

pub(crate) fn hoe_atlas_image(image: Handle<Image>) -> ImageNode {
    let entry = parse_icon_index().icons.remove("hoe_t1_rusty").expect("hoe icon is indexed");
    ImageNode::new(image).with_rect(entry.rect()).with_mode(NodeImageMode::Stretch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_indexed_icon_resolves_to_a_shipped_atlas() {
        let index = parse_icon_index();
        assert!(!index.icons.is_empty());
        let mut materials = std::collections::HashSet::new();
        for entry in index.icons.values() {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/ui/icons/{}.png", entry.atlas));
            let atlas = image::open(&path).unwrap();
            assert_eq!((entry.width, entry.height), (64.0, 64.0));
            assert!(entry.rect().max.x <= atlas.width() as f32);
            assert!(entry.rect().max.y <= atlas.height() as f32);
            if let Some(material) = entry.material {
                assert!(materials.insert(material));
            }
        }
    }

    #[test]
    fn inventory_and_action_bar_show_painted_icons_and_restore_fallbacks_when_items_change() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<Inventory>()
            .add_systems(PreStartup, load_item_icons)
            .add_systems(PostUpdate, generate_item_icon_mipmaps)
            .add_systems(PostUpdate, paint_item_icons);
        app.world_mut().resource_mut::<Inventory>().try_add(MaterialId::Hoe, 1);
        app.update();
        app.update();
        let world = app.world_mut();
        let inventory_icon = world.spawn((ItemIconLayer::Inventory, Node::default(), ImageNode::default(), BackgroundColor(Color::WHITE), BorderColor(Color::BLACK))).id();
        let label = world.spawn((super::super::inventory_window::InventoryIconLabel, Text::new("Hoe"), Visibility::Inherited)).id();
        world.entity_mut(inventory_icon).add_child(label);
        world.spawn(ItemIconSource::Inventory(0)).add_child(inventory_icon);
        app.update();

        let world = app.world();
        let image = world.get::<ImageNode>(inventory_icon).unwrap();
        assert_eq!(image.image.path().unwrap().path(), std::path::Path::new("ui/icons/tools.png"));
        assert_eq!(image.rect, Some(Rect::new(0.0, 0.0, 64.0, 64.0)));
        assert_eq!(world.get::<Node>(inventory_icon).unwrap().width, Val::Px(48.0));
        assert_eq!(world.get::<BackgroundColor>(inventory_icon).unwrap().0, Color::NONE);
        assert_eq!(*world.get::<Visibility>(label).unwrap(), Visibility::Hidden);

        app.world_mut().resource_mut::<Inventory>().slots[0].material = Some(MaterialId::CopperOre);
        app.update();
        let world = app.world();
        assert_eq!(world.get::<ImageNode>(inventory_icon).unwrap().rect, None);
        assert_eq!(world.get::<Node>(inventory_icon).unwrap().width, Val::Px(38.0));
        assert_eq!(*world.get::<Visibility>(label).unwrap(), Visibility::Inherited);

        app.world_mut().resource_mut::<Inventory>().slots[0].count = 0;
        app.world_mut().resource_mut::<Inventory>().slots[0].material = Some(MaterialId::Hoe);
        app.update();
        assert_eq!(app.world().get::<ImageNode>(inventory_icon).unwrap().rect, None);
    }
}
