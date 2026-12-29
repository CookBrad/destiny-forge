use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::{BorderRect, SliceScaleMode, TextureSlicer};
use bevy::ui::widget::{ImageNode, NodeImageMode};

const PANEL_BORDER: f32 = 96.0;

#[derive(Resource, Clone, Default)]
pub struct InventoryUiArt {
    pub panel: Handle<Image>,
    pub slot: Handle<Image>,
    pub slot_selected: Handle<Image>,
    pub close_button: Handle<Image>,
    pub gold: Handle<Image>,
}

pub fn load_inventory_ui_art(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(InventoryUiArt {
        panel: load_linear_image(&asset_server, "ui/inventory/inventory_panel.png"),
        slot: load_linear_image(&asset_server, "ui/inventory/slot_inventory.png"),
        slot_selected: load_linear_image(&asset_server, "ui/inventory/slot_selected_inventory.png"),
        close_button: load_linear_image(&asset_server, "ui/inventory/button_close.png"),
        gold: load_linear_image(&asset_server, "ui/inventory/currency_gold.png"),
    });
}

pub(crate) fn load_linear_image(asset_server: &AssetServer, path: &str) -> Handle<Image> {
    asset_server.load_with_settings(path.to_string(), use_linear_filtering)
}

fn use_linear_filtering(settings: &mut ImageLoaderSettings) {
    settings.sampler = ImageSampler::linear();
}

pub fn panel_image(art: &InventoryUiArt) -> ImageNode {
    ImageNode::new(art.panel.clone()).with_mode(NodeImageMode::Sliced(TextureSlicer {
        border: BorderRect::square(PANEL_BORDER),
        center_scale_mode: SliceScaleMode::Stretch,
        sides_scale_mode: SliceScaleMode::Stretch,
        max_corner_scale: 1.0,
    }))
}

pub fn stretched_image(image: &Handle<Image>) -> ImageNode {
    ImageNode::new(image.clone()).with_mode(NodeImageMode::Stretch)
}

pub fn slot_image(art: &InventoryUiArt, selected: bool) -> Handle<Image> {
    if selected {
        art.slot_selected.clone()
    } else {
        art.slot.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ui::widget::NodeImageMode;

    #[test]
    fn inventory_ui_art_loads_the_panel_slots_and_close_button_with_linear_filtering() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .add_systems(Startup, load_inventory_ui_art);
        app.update();
        let art = app.world().resource::<InventoryUiArt>();
        let server = app.world().resource::<AssetServer>();
        assert_eq!(path(server, &art.panel), "ui/inventory/inventory_panel.png");
        assert_eq!(path(server, &art.slot), "ui/inventory/slot_inventory.png");
        assert_eq!(
            path(server, &art.slot_selected),
            "ui/inventory/slot_selected_inventory.png"
        );
        assert_eq!(
            path(server, &art.close_button),
            "ui/inventory/button_close.png"
        );
        assert!(matches!(
            panel_image(art).image_mode,
            NodeImageMode::Sliced(_)
        ));
        assert_eq!(slot_image(art, false), art.slot);
        assert_eq!(slot_image(art, true), art.slot_selected);
    }

    fn path(server: &AssetServer, image: &Handle<Image>) -> String {
        server
            .get_path(image.id())
            .expect("inventory art keeps its asset path")
            .path()
            .to_string_lossy()
            .into_owned()
    }
}
