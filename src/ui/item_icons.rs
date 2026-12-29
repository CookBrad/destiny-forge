use std::collections::HashMap;
use bevy::prelude::*;
use bevy::ui::widget::{ImageNode, NodeImageMode};
use serde::Deserialize;
use crate::farming::ActionBar;
use crate::items::quality::ItemQuality;
use crate::items::{Inventory, MaterialId};

#[derive(Deserialize)]
pub(crate) struct IconIndex {
    pub icons: HashMap<String, IconEntry>,
    pub overlays: HashMap<String, IconEntry>,
}

#[derive(Deserialize)]
pub(crate) struct IconEntry {
    pub material: Option<MaterialId>,
    pub atlas: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub glow: Option<GlowCell>,
}

#[derive(Deserialize)]
pub(crate) struct GlowCell {
    x: f32,
    y: f32,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decoration {
    Glow,
    Quality,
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
    glows: HashMap<MaterialId, ImageNode>,
    quality: HashMap<String, ImageNode>,
    station_icons: HashMap<String, ImageNode>,
}

#[derive(Component)]
pub(crate) struct ForgeStationIcon;

#[derive(Component, Clone, Copy)]
pub(crate) enum ItemIconSource {
    Inventory(usize),
    ActionBar(usize),
    Drag(usize),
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
    let index = parse_icon_index();
    for (id, entry) in index.icons {
        let image = icons.load(&asset_server, &entry.atlas, entry.rect());
        let Some(material) = entry.material else {
            icons.station_icons.insert(id, image);
            continue;
        };
        icons.icons.insert(id, (material, image));
        if let Some(glow) = entry.glow {
            let rect = Rect::new(glow.x, glow.y, glow.x + entry.width, glow.y + entry.height);
            let image = icons.load(&asset_server, &format!("{}_glow", entry.atlas), rect);
            icons.glows.insert(material, image);
        }
    }
    for (id, entry) in index.overlays {
        let image = icons.load(&asset_server, &entry.atlas, entry.rect());
        icons.quality.insert(id, image);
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
            ItemIconSource::Drag(index) => Some(index),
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

pub(crate) fn paint_item_decorations(
    mut commands: Commands,
    icons: Option<Res<ItemIcons>>,
    inventory: Option<Res<Inventory>>,
    action_bar: Option<Res<ActionBar>>,
    slots: Query<(Entity, &ItemIconSource, Option<&Children>)>,
    layers: Query<(Entity, &ItemIconLayer, Option<&Children>)>,
    mut decorations: Query<(&Decoration, &mut ImageNode, &mut Visibility)>,
) {
    let (Some(icons), Some(inventory)) = (icons, inventory) else { return };
    for (slot, source, children) in &slots {
        let index = match *source {
            ItemIconSource::Inventory(index) | ItemIconSource::Drag(index) => Some(index),
            ItemIconSource::ActionBar(index) => action_bar.as_ref().and_then(|bar| bar.held_inventory_slot(index).ok().flatten()),
        };
        let stack = index.and_then(|index| inventory.slots.get(index)).copied().unwrap_or_default();
        let material = stack.material.filter(|_| stack.count > 0);
        let star = material.and_then(|_| icons.quality_image(stack.quality));
        let glow = material.and_then(|material| icons.glows.get(&material));
        let slot_children: Vec<Entity> = children.into_iter().flatten().copied().collect();
        decorate(&mut commands, slot, &slot_children, &mut decorations, Decoration::Quality, star);
        if matches!(source, ItemIconSource::Drag(_)) {
            decorate(&mut commands, slot, &slot_children, &mut decorations, Decoration::Glow, glow);
        }
        for child in slot_children {
            if let Ok((entity, ItemIconLayer::Inventory | ItemIconLayer::ActionBarPainted, inner)) = layers.get(child) {
                let inner: Vec<Entity> = inner.into_iter().flatten().copied().collect();
                decorate(&mut commands, entity, &inner, &mut decorations, Decoration::Glow, glow);
            }
        }
    }
}

fn decorate(
    commands: &mut Commands,
    parent: Entity,
    children: &[Entity],
    decorations: &mut Query<(&Decoration, &mut ImageNode, &mut Visibility)>,
    kind: Decoration,
    desired: Option<&ImageNode>,
) {
    let visibility = if desired.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    for child in children {
        if let Ok((decoration, mut image, mut current)) = decorations.get_mut(*child) {
            if *decoration == kind {
                current.set_if_neq(visibility);
                if desired.is_some() {
                    set_image(&mut image, desired);
                }
                return;
            }
        }
    }
    if let Some(desired) = desired {
        let node = match kind {
            Decoration::Glow => Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            Decoration::Quality => Node { position_type: PositionType::Absolute, right: Val::Px(1.0), top: Val::Px(1.0), width: Val::Px(15.0), height: Val::Px(15.0), ..default() },
        };
        let child = commands.spawn((kind, desired.clone(), node, visibility)).id();
        commands.entity(parent).add_child(child);
    }
}

pub(crate) fn paint_forge_station_icon(
    icons: Option<Res<ItemIcons>>,
    mut stations: Query<&mut ImageNode, With<ForgeStationIcon>>,
) {
    let Some(icon) = icons.as_deref().and_then(|icons| icons.station_icons.get("forge_hammer")) else { return };
    for mut image in &mut stations {
        set_image(&mut image, Some(icon));
    }
}

impl ItemIcons {
    fn load(&mut self, asset_server: &AssetServer, atlas: &str, rect: Rect) -> ImageNode {
        let image = super::inventory_art::load_linear_image(asset_server, &format!("ui/icons/{atlas}.png"));
        if !self.waiting_for_mipmaps.contains(&image) {
            self.waiting_for_mipmaps.push(image.clone());
        }
        ImageNode::new(image).with_rect(rect).with_mode(NodeImageMode::Stretch)
    }

    pub fn quality_image(&self, quality: ItemQuality) -> Option<&ImageNode> {
        let name = match quality {
            ItemQuality::Normal => return None,
            ItemQuality::Silver => "quality_silver",
            ItemQuality::Gold => "quality_gold",
            ItemQuality::Destiny => "quality_destiny",
        };
        self.quality.get(name)
    }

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

    #[test]
    fn glow_and_quality_overlays_resolve_to_shipped_atlases() {
        let index = parse_icon_index();
        assert_eq!(index.overlays.len(), 3);
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ui/icons");
        for entry in index.icons.values() {
            if let Some(glow) = &entry.glow {
                let atlas = image::open(root.join(format!("{}_glow.png", entry.atlas))).unwrap();
                assert!(glow.x + entry.width <= atlas.width() as f32);
                assert!(glow.y + entry.height <= atlas.height() as f32);
                let layer = atlas.crop_imm(glow.x as u32, glow.y as u32, entry.width as u32, entry.height as u32).to_rgba8();
                assert!(layer.pixels().any(|pixel| pixel.0[3] > 0));
            }
        }
        for entry in index.overlays.values() {
            let atlas = image::open(root.join(format!("{}.png", entry.atlas))).unwrap();
            assert_eq!((entry.width, entry.height), (20.0, 20.0));
            assert!(entry.rect().max.x <= atlas.width() as f32);
            assert!(entry.rect().max.y <= atlas.height() as f32);
        }
    }

    #[test]
    fn crops_show_glow_and_quality_stars_until_the_slot_changes() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<Inventory>()
            .init_resource::<ActionBar>()
            .add_systems(PreStartup, load_item_icons)
            .add_systems(PostUpdate, (paint_item_icons, paint_item_decorations).chain());
        {
            let mut inventory = app.world_mut().resource_mut::<Inventory>();
            inventory.slots[0].material = Some(MaterialId::Potato);
            inventory.slots[0].count = 3;
            inventory.slots[0].quality = ItemQuality::Gold;
        }
        app.world_mut().resource_mut::<ActionBar>().assign_held_inventory_slot(0, 0).unwrap();
        app.update();

        let world = app.world_mut();
        let inventory_icon = world.spawn((ItemIconLayer::Inventory, Node::default(), ImageNode::default())).id();
        let slot = world.spawn(ItemIconSource::Inventory(0)).add_child(inventory_icon).id();
        let bar_icon = world.spawn((ItemIconLayer::ActionBarPainted, Node::default(), ImageNode::default(), Visibility::Hidden)).id();
        let bar = world.spawn(ItemIconSource::ActionBar(0)).add_child(bar_icon).id();
        let ghost = world.spawn(ItemIconSource::Drag(0)).id();
        app.update();

        let glow = ("ui/icons/crops_glow.png".to_string(), Some(Rect::new(64.0, 0.0, 128.0, 64.0)));
        let gold = ("ui/icons/overlays.png".to_string(), Some(Rect::new(20.0, 0.0, 40.0, 20.0)));
        for (entity, atlas, rect) in [
            (inventory_icon, "crops", Rect::new(64.0, 0.0, 128.0, 64.0)),
            (bar_icon, "crops", Rect::new(64.0, 0.0, 128.0, 64.0)),
        ] {
            let image = app.world().get::<ImageNode>(entity).unwrap();
            assert_eq!(image.image.path().unwrap().path().to_str().unwrap(), format!("ui/icons/{atlas}.png"));
            assert_eq!(image.rect, Some(rect));
        }
        assert_eq!(visible_decorations(&app, inventory_icon), vec![glow.clone()]);
        assert_eq!(visible_decorations(&app, bar_icon), vec![glow.clone()]);
        assert_eq!(visible_decorations(&app, slot), vec![gold.clone()]);
        assert_eq!(visible_decorations(&app, bar), vec![gold.clone()]);
        assert_eq!(visible_decorations(&app, ghost), vec![gold.clone(), glow.clone()]);

        for (quality, x) in [(ItemQuality::Silver, 0.0), (ItemQuality::Destiny, 40.0)] {
            app.world_mut().resource_mut::<Inventory>().slots[0].quality = quality;
            app.update();
            assert_eq!(visible_decorations(&app, slot), vec![("ui/icons/overlays.png".to_string(), Some(Rect::new(x, 0.0, x + 20.0, 20.0)))]);
        }

        {
            let mut inventory = app.world_mut().resource_mut::<Inventory>();
            inventory.slots[0].material = Some(MaterialId::Hoe);
            inventory.slots[0].quality = ItemQuality::Normal;
        }
        app.update();
        for entity in [inventory_icon, bar_icon, slot, bar, ghost] {
            assert_eq!(visible_decorations(&app, entity), vec![]);
        }

        {
            let mut inventory = app.world_mut().resource_mut::<Inventory>();
            inventory.slots[0].material = Some(MaterialId::Potato);
            inventory.slots[0].quality = ItemQuality::Gold;
            inventory.slots[0].count = 0;
        }
        app.update();
        for entity in [inventory_icon, bar_icon, slot, bar, ghost] {
            assert_eq!(visible_decorations(&app, entity), vec![]);
        }
    }

    #[test]
    fn seeds_show_their_painted_icons_and_glow_in_inventory_and_action_bar() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<Inventory>()
            .init_resource::<ActionBar>()
            .add_systems(PreStartup, load_item_icons)
            .add_systems(PostUpdate, (paint_item_icons, paint_item_decorations).chain());
        app.world_mut().resource_mut::<ActionBar>().assign_held_inventory_slot(0, 0).unwrap();
        app.update();
        let world = app.world_mut();
        let inventory_icon = world.spawn((ItemIconLayer::Inventory, Node::default(), ImageNode::default())).id();
        world.spawn(ItemIconSource::Inventory(0)).add_child(inventory_icon);
        let bar_icon = world.spawn((ItemIconLayer::ActionBarPainted, Node::default(), ImageNode::default(), Visibility::Hidden)).id();
        world.spawn(ItemIconSource::ActionBar(0)).add_child(bar_icon);

        for (material, x) in [(MaterialId::TurnipSeed, 0.0), (MaterialId::PotatoSeed, 64.0)] {
            let mut inventory = app.world_mut().resource_mut::<Inventory>();
            inventory.slots[0].material = Some(material);
            inventory.slots[0].count = 2;
            app.update();
            let rect = Some(Rect::new(x, 0.0, x + 64.0, 64.0));
            for entity in [inventory_icon, bar_icon] {
                let image = app.world().get::<ImageNode>(entity).unwrap();
                assert_eq!(image.image.path().unwrap().path(), std::path::Path::new("ui/icons/seeds.png"));
                assert_eq!(image.rect, rect);
                assert_eq!(visible_decorations(&app, entity), vec![("ui/icons/seeds_glow.png".to_string(), rect)]);
            }
        }
    }

    #[test]
    fn bread_and_forge_hammer_show_their_painted_icons() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<Inventory>()
            .init_resource::<ActionBar>()
            .add_systems(PreStartup, load_item_icons)
            .add_systems(Startup, |mut commands: Commands| {
                super::super::forge_window::spawn_forge_window(
                    &mut commands,
                    &Inventory::default(),
                    &crate::player::Loadout::default(),
                    &crate::forging::RecipeBook::default(),
                    0,
                );
            })
            .add_systems(PostUpdate, (paint_item_icons, paint_item_decorations, paint_forge_station_icon).chain());
        app.world_mut().resource_mut::<Inventory>().try_add(MaterialId::Bread, 2);
        app.world_mut().resource_mut::<ActionBar>().assign_held_inventory_slot(0, 0).unwrap();

        let world = app.world_mut();
        let inventory_icon = world.spawn((ItemIconLayer::Inventory, Node::default(), ImageNode::default())).id();
        world.spawn(ItemIconSource::Inventory(0)).add_child(inventory_icon);
        let bar_icon = world.spawn((ItemIconLayer::ActionBarPainted, Node { width: Val::Px(48.0), ..default() }, ImageNode::default(), Visibility::Hidden)).id();
        world.spawn(ItemIconSource::ActionBar(0)).add_child(bar_icon);
        app.update();

        let world = app.world_mut();
        let hammer = world.query_filtered::<(Entity, &ImageNode), With<ForgeStationIcon>>().single(world).0;
        for (entity, path) in [
            (inventory_icon, "ui/icons/food.png"),
            (bar_icon, "ui/icons/food.png"),
            (hammer, "ui/icons/ui.png"),
        ] {
            let image = world.get::<ImageNode>(entity).unwrap();
            assert_eq!(image.image.path().unwrap().path(), std::path::Path::new(path));
            assert_eq!(image.rect, Some(Rect::new(0.0, 0.0, 64.0, 64.0)));
            assert_eq!(world.get::<Node>(entity).unwrap().width, Val::Px(48.0));
        }
    }


    fn visible_decorations(app: &App, parent: Entity) -> Vec<(String, Option<Rect>)> {
        let world = app.world();
        world.get::<Children>(parent).into_iter().flatten().filter_map(|child| {
            world.get::<Decoration>(*child)?;
            if *world.get::<Visibility>(*child)? == Visibility::Hidden {
                return None;
            }
            let image = world.get::<ImageNode>(*child)?;
            Some((image.image.path()?.path().to_str()?.to_string(), image.rect))
        }).collect()
    }
}
