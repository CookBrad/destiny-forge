use bevy::prelude::*;

use crate::exploration::{
    build_map_border, spawn_grid_overlay, tile_checker_shade, tile_rect, tint_shade, zone_at,
    GridOverlayExtent, GridOverlayStyle, ZoneRect,
};
use crate::graphics::{world_transform, TILE};

use super::sprites::FORGE_FURNACE_HEIGHT;

use super::sprites::OverworldArt;

pub const MAP_TILES_W: u32 = 52;
pub const MAP_TILES_H: u32 = 40;

pub const WORLD_WIDTH: f32 = MAP_TILES_W as f32 * TILE;
pub const WORLD_HEIGHT: f32 = MAP_TILES_H as f32 * TILE;

pub fn mine_entrance_rect() -> Rect {
    tile_rect(45, 21, 49, 24)
}

pub fn mine_return_tile() -> Vec2 {
    tile_center(46, 20)
}

pub fn fishing_dock_rect() -> Rect {
    tile_rect(1, 12, 5, 16)
}

pub fn northern_forest_trail_entry_rect() -> Rect {
    tile_rect(2, 38, 5, 40)
}

pub fn homestead_forest_trail(tx: u32, ty: u32) -> bool {
    ((2..=4).contains(&tx) && (22..=39).contains(&ty))
        || ((4..=6).contains(&tx) && (25..=28).contains(&ty))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomesteadZone {
    House,
    Forge,
    Crops,
    Animals,
    ForestTrail,
    DungeonGate,
    MineEntrance,
    FishingDock,
}

#[derive(Resource, Clone)]
pub struct OverworldLayout {
    pub solids: Vec<Rect>,
    pub zones: Vec<ZoneRect<HomesteadZone>>,
}

impl Default for OverworldLayout {
    fn default() -> Self {
        Self::homestead()
    }
}

impl OverworldLayout {
    pub fn homestead() -> Self {
        let mut solids = Vec::new();
        let zones = vec![
            ZoneRect {
                zone: HomesteadZone::House,
                bounds: tile_rect(2, 26, 15, 38),
            },
            ZoneRect {
                zone: HomesteadZone::Forge,
                bounds: tile_rect(35, 26, 48, 38),
            },
            ZoneRect {
                zone: HomesteadZone::Crops,
                bounds: tile_rect(2, 5, 21, 19),
            },
            ZoneRect {
                zone: HomesteadZone::Animals,
                bounds: tile_rect(31, 5, 49, 19),
            },
            ZoneRect {
                zone: HomesteadZone::ForestTrail,
                bounds: tile_rect(1, 22, 8, 40),
            },
            ZoneRect {
                zone: HomesteadZone::DungeonGate,
                bounds: tile_rect(22, 1, 29, 5),
            },
            ZoneRect {
                zone: HomesteadZone::MineEntrance,
                bounds: mine_entrance_rect(),
            },
            ZoneRect {
                zone: HomesteadZone::FishingDock,
                bounds: fishing_dock_rect(),
            },
        ];

        build_map_border(&mut solids, MAP_TILES_W, MAP_TILES_H);

        Self { solids, zones }
    }

    pub fn zone_at(&self, position: Vec2) -> Option<&ZoneRect<HomesteadZone>> {
        zone_at(&self.zones, position)
    }
}

pub fn spawn_homestead(commands: &mut Commands, art: &OverworldArt) {
    for ty in 0..MAP_TILES_H {
        for tx in 0..MAP_TILES_W {
            let center = tile_center(tx, ty);
            let (texture, tint) = ground_tile(tx, ty);
            let shade = tile_checker_shade(tx, ty);
            commands.spawn((
                Sprite {
                    image: texture(art),
                    color: tint_shade(tint, shade),
                    ..default()
                },
                world_transform(center, 0.0),
                OverworldTile,
                OverworldEntity,
            ));
        }
    }

    spawn_grid_overlay(
        commands,
        art.grid_line.clone(),
        GridOverlayExtent {
            world_width: WORLD_WIDTH,
            world_height: WORLD_HEIGHT,
            map_tiles_w: MAP_TILES_W,
            map_tiles_h: MAP_TILES_H,
        },
        GridOverlayStyle {
            line_color: Color::srgba(0.08, 0.1, 0.06, 0.72),
            z: 0.08,
        },
        |entity| {
            entity.insert((OverworldGrid, OverworldEntity));
        },
    );

    spawn_player_house(commands, art, tile_rect(4, 30, 13, 38));
    spawn_forge(commands, art, tile_rect(37, 30, 46, 38));

    spawn_animal_pen(commands, art, tile_rect(33, 7, 48, 17));
    spawn_dungeon_gate(commands, art, tile_rect(23, 2, 28, 4));
    spawn_mine_entrance(commands, art, mine_entrance_rect());
    spawn_fishing_dock(commands, art, fishing_dock_rect());
}

fn ground_tile(tx: u32, ty: u32) -> (fn(&OverworldArt) -> Handle<Image>, Color) {
    if homestead_path(tx, ty) {
        (|art| art.path.clone(), Color::srgb(0.58, 0.48, 0.34))
    } else if (4..=20).contains(&tx) && (7..=17).contains(&ty) {
        (|art| art.soil.clone(), Color::srgb(0.36, 0.24, 0.14))
    } else if (33..=48).contains(&tx) && (7..=17).contains(&ty) {
        (|art| art.grass.clone(), Color::srgb(0.42, 0.58, 0.3))
    } else {
        (|art| art.grass.clone(), Color::srgb(0.34, 0.52, 0.28))
    }
}

pub(crate) fn homestead_path(tx: u32, ty: u32) -> bool {
    (22..=29).contains(&tx) && ty <= 24
        || ((14..=37).contains(&tx) && (19..=24).contains(&ty))
        || ((38..=48).contains(&tx) && (20..=23).contains(&ty))
        || ((25..=28).contains(&ty) && ((4..=13).contains(&tx) || (37..=46).contains(&tx)))
        || homestead_forest_trail(tx, ty)
}

fn spawn_forge(commands: &mut Commands, art: &OverworldArt, footprint: Rect) {
    let min_tx = (footprint.min.x / TILE).floor() as u32;
    let max_tx = (footprint.max.x / TILE).ceil() as u32;
    let min_ty = (footprint.min.y / TILE).floor() as u32;
    let max_ty = (footprint.max.y / TILE).ceil() as u32;

    let stone = Color::srgb(0.46, 0.4, 0.34);
    let floor = Color::srgb(0.32, 0.28, 0.24);

    for ty in min_ty..max_ty {
        for tx in min_tx..max_tx {
            let center = tile_center(tx, ty);
            let edge = tx == min_tx || tx + 1 == max_tx || ty == min_ty || ty + 1 == max_ty;
            if edge {
                commands.spawn((
                    Sprite {
                        image: art.wall.clone(),
                        color: stone,
                        ..default()
                    },
                    world_transform(center, 1.0),
                    ForgeEntity,
                    OverworldEntity,
                ));
            } else {
                commands.spawn((
                    Sprite {
                        image: art.path.clone(),
                        color: floor,
                        ..default()
                    },
                    world_transform(center, 0.5),
                    ForgeEntity,
                    OverworldEntity,
                ));
            }
        }
    }

    let center_x = (footprint.min.x + footprint.max.x) * 0.5;
    let floor_surface = footprint.min.y + TILE;
    let back_wall = footprint.max.y - TILE;

    commands
        .spawn((
            Sprite {
                anchor: bevy::sprite::Anchor::BottomCenter,
                ..default()
            },
            world_transform(
                Vec2::new(center_x, back_wall - FORGE_FURNACE_HEIGHT),
                2.2,
            ),
            super::forge_station::ForgeFurnaceSprite,
            ForgeEntity,
            OverworldEntity,
        ))
        .with_children(|furnace| {
            furnace.spawn((
                Sprite {
                    anchor: bevy::sprite::Anchor::BottomCenter,
                    ..default()
                },
                Transform::from_translation(Vec3::new(0.0, 0.0, 0.05)),
                super::forge_station::ForgeFurnaceGlow,
                ForgeEntity,
                OverworldEntity,
            ));
        });

    commands.spawn((
        Sprite {
            anchor: bevy::sprite::Anchor::BottomCenter,
            ..default()
        },
        world_transform(
            Vec2::new(footprint.min.x + TILE * 3.0, floor_surface),
            2.1,
        ),
        super::forge_station::ForgeWorkbenchSprite,
        ForgeEntity,
        OverworldEntity,
    ));

    commands
        .spawn((
            Sprite {
                anchor: bevy::sprite::Anchor::BottomCenter,
                ..default()
            },
            world_transform(
                Vec2::new(footprint.max.x - TILE * 3.0, floor_surface),
                2.1,
            ),
            super::forge_station::ForgeAnvilSprite,
            ForgeEntity,
            OverworldEntity,
        ))
        .with_children(|anvil| {
            anvil.spawn((
                Sprite {
                    anchor: bevy::sprite::Anchor::BottomCenter,
                    ..default()
                },
                Transform::from_translation(Vec3::new(0.0, 0.0, 0.05)),
                super::forge_station::ForgeAnvilGlow,
                ForgeEntity,
                OverworldEntity,
            ));
        });

    spawn_native_roof_row(
        commands,
        NativeRoofRow {
            image: art.roof.clone(),
            color: Color::srgb(0.34, 0.3, 0.28),
            min_tx,
            max_tx,
            tile_y: max_ty.saturating_sub(1),
            z: 2.6,
        },
        |entity| {
            entity.insert((ForgeEntity, OverworldEntity));
        },
    );
}

fn spawn_player_house(commands: &mut Commands, art: &OverworldArt, footprint: Rect) {
    let (first_tile_column, end_tile_column, first_tile_row, end_tile_row) =
        tile_range_from_rect(footprint);

    let wall_tint = Color::srgb(0.62, 0.5, 0.38);
    let floor_tint = Color::srgb(0.42, 0.32, 0.22);
    let door_column_start =
        first_tile_column + (end_tile_column - first_tile_column) / 2 - 1;
    let door_column_end = door_column_start + 2;

    for tile_row in first_tile_row..end_tile_row {
        for tile_column in first_tile_column..end_tile_column {
            let center = tile_center(tile_column, tile_row);
            let on_south = tile_row == first_tile_row;
            let on_edge = tile_column == first_tile_column
                || tile_column + 1 == end_tile_column
                || on_south
                || tile_row + 1 == end_tile_row;
            let door_gap =
                on_south && tile_column >= door_column_start && tile_column < door_column_end;

            if on_edge && !door_gap {
                commands.spawn((
                    Sprite {
                        image: art.wall.clone(),
                        color: wall_tint,
                        ..default()
                    },
                    world_transform(center, 1.0),
                    HouseEntity,
                    OverworldEntity,
                ));
            } else if !on_edge || door_gap {
                commands.spawn((
                    Sprite {
                        image: art.path.clone(),
                        color: floor_tint,
                        ..default()
                    },
                    world_transform(center, 0.4),
                    HouseEntity,
                    OverworldEntity,
                ));
            }
        }
    }

    spawn_sleep_bed_placeholder(
        commands,
        art,
        first_tile_column,
        end_tile_column,
        first_tile_row,
        end_tile_row,
    );

    spawn_native_roof_row(
        commands,
        NativeRoofRow {
            image: art.roof.clone(),
            color: Color::srgb(0.45, 0.22, 0.16),
            min_tx: first_tile_column,
            max_tx: end_tile_column,
            tile_y: end_tile_row.saturating_sub(1),
            z: 2.0,
        },
        |entity| {
            entity.insert((HouseEntity, OverworldEntity));
        },
    );
}

fn tile_range_from_rect(bounds: Rect) -> (u32, u32, u32, u32) {
    let first_tile_column = (bounds.min.x / TILE).floor() as u32;
    let end_tile_column = (bounds.max.x / TILE).ceil() as u32;
    let first_tile_row = (bounds.min.y / TILE).floor() as u32;
    let end_tile_row = (bounds.max.y / TILE).ceil() as u32;
    (
        first_tile_column,
        end_tile_column,
        first_tile_row,
        end_tile_row,
    )
}

fn spawn_sleep_bed_placeholder(
    commands: &mut Commands,
    art: &OverworldArt,
    first_tile_column: u32,
    end_tile_column: u32,
    first_tile_row: u32,
    end_tile_row: u32,
) {
    let bed_column = first_tile_column + (end_tile_column - first_tile_column) / 2;
    let bed_row = end_tile_row.saturating_sub(2).max(first_tile_row + 1);
    let bed_center = tile_center(bed_column, bed_row);
    commands.spawn((
        Sprite {
            image: art.wall.clone(),
            color: Color::srgb(0.55, 0.28, 0.35),
            ..default()
        },
        world_transform(bed_center, 1.6),
        SleepBed,
        HouseEntity,
        OverworldEntity,
    ));
    commands.spawn((
        Sprite {
            image: art.path.clone(),
            color: Color::srgb(0.85, 0.82, 0.75),
            ..default()
        },
        world_transform(bed_center + Vec2::new(0.0, TILE * 0.22), 1.7),
        HouseEntity,
        OverworldEntity,
    ));
}

struct NativeRoofRow {
    image: Handle<Image>,
    color: Color,
    min_tx: u32,
    max_tx: u32,
    tile_y: u32,
    z: f32,
}

fn spawn_native_roof_row(
    commands: &mut Commands,
    row: NativeRoofRow,
    mut mark: impl FnMut(&mut EntityCommands),
) {
    let NativeRoofRow {
        image,
        color,
        min_tx,
        max_tx,
        tile_y,
        z,
    } = row;
    for tx in min_tx..max_tx {
        let mut roof = commands.spawn((
            Sprite {
                image: image.clone(),
                color,
                ..default()
            },
            world_transform(tile_center(tx, tile_y), z),
        ));
        mark(&mut roof);
    }
}

fn spawn_animal_pen(commands: &mut Commands, art: &OverworldArt, _pen: Rect) {
    let animal_spots = [(36, 10), (40, 12), (44, 9), (38, 14), (42, 11)];
    for (index, (tx, ty)) in animal_spots.iter().enumerate() {
        super::animals::spawn_farm_animal(
            commands,
            art.animal.clone(),
            art.animal_layout.clone(),
            tile_center(*tx, *ty),
            2.0,
            index,
            super::animals::AnimalWander::new(super::animals::WANDER_SPEED + index as f32 * 2.0),
        );
    }
}

fn spawn_dungeon_gate(commands: &mut Commands, art: &OverworldArt, gate: Rect) {
    let min_tx = (gate.min.x / TILE).floor() as u32;
    let max_tx = (gate.max.x / TILE).ceil() as u32;
    let min_ty = (gate.min.y / TILE).floor() as u32;
    let max_ty = (gate.max.y / TILE).ceil() as u32;
    let tint = Color::srgb(0.22, 0.18, 0.28);

    for ty in min_ty..max_ty {
        for tx in min_tx..max_tx {
            commands.spawn((
                Sprite {
                    image: art.wall.clone(),
                    color: tint,
                    ..default()
                },
                world_transform(tile_center(tx, ty), 1.8),
                DungeonEntrance,
                OverworldEntity,
            ));
        }
    }
}

fn spawn_mine_entrance(commands: &mut Commands, art: &OverworldArt, entrance: Rect) {
    let (first_tile_column, end_tile_column, first_tile_row, end_tile_row) =
        tile_range_from_rect(entrance);
    let rock_color = Color::srgb(0.36, 0.32, 0.3);
    let opening_color = Color::srgb(0.08, 0.07, 0.08);

    for tile_row in first_tile_row..end_tile_row {
        for tile_column in first_tile_column..end_tile_column {
            let is_opening_tile = tile_column > first_tile_column
                && tile_column + 1 < end_tile_column
                && tile_row == first_tile_row;
            commands.spawn((
                Sprite {
                    image: art.wall.clone(),
                    color: if is_opening_tile {
                        opening_color
                    } else {
                        rock_color
                    },
                    ..default()
                },
                world_transform(tile_center(tile_column, tile_row), 1.8),
                MineEntrance,
                OverworldEntity,
            ));
        }
    }
}

fn spawn_fishing_dock(commands: &mut Commands, art: &OverworldArt, dock: Rect) {
    let (first_tile_column, end_tile_column, first_tile_row, end_tile_row) =
        tile_range_from_rect(dock);
    let water = fishing_dock_water_color();
    let plank = fishing_dock_plank_color();

    for tile_row in first_tile_row..end_tile_row {
        for tile_column in first_tile_column..end_tile_column {
            let on_plank = fishing_dock_tile_is_plank(
                tile_column,
                tile_row,
                end_tile_column,
                first_tile_row,
                end_tile_row,
            );
            commands.spawn((
                Sprite {
                    image: if on_plank {
                        art.path.clone()
                    } else {
                        art.grass.clone()
                    },
                    color: if on_plank { plank } else { water },
                    ..default()
                },
                world_transform(tile_center(tile_column, tile_row), 0.6),
                FishingDock,
                OverworldEntity,
            ));
        }
    }
}

fn fishing_dock_water_color() -> Color {
    Color::srgb(0.22, 0.42, 0.58)
}

fn fishing_dock_plank_color() -> Color {
    Color::srgb(0.52, 0.38, 0.24)
}

fn fishing_dock_tile_is_plank(
    tile_column: u32,
    tile_row: u32,
    end_tile_column: u32,
    first_tile_row: u32,
    end_tile_row: u32,
) -> bool {
    tile_row == first_tile_row
        || (tile_column == end_tile_column - 1 && tile_row < end_tile_row - 1)
}

pub fn tile_center(tx: u32, ty: u32) -> Vec2 {
    Vec2::new(tx as f32 * TILE + TILE * 0.5, ty as f32 * TILE + TILE * 0.5)
}

#[derive(Component)]
pub struct OverworldEntity;

#[derive(Component)]
pub struct OverworldTile;

#[derive(Component)]
pub struct DungeonEntrance;

#[derive(Component)]
pub struct MineEntrance;

#[derive(Component)]
pub struct FishingDock;

#[derive(Component)]
pub struct ForgeEntity;

#[derive(Component)]
pub struct HouseEntity;

#[derive(Component)]
pub struct SleepBed;

#[derive(Component)]
pub struct OverworldGrid;

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::sprites::HomesteadPlayerFrames;

    #[derive(Component)]
    struct RoofTile;

    #[test]
    fn a_roof_row_places_one_tile_on_every_column_in_range() {
        let min_tx = 1;
        let max_tx = 4;
        let tile_y = 2;
        let roof_z = 2.0;
        let color = Color::srgb(0.45, 0.22, 0.16);
        let tiles = roof_tiles(min_tx, max_tx, tile_y, roof_z, color);
        let expected: Vec<Vec3> = (min_tx..max_tx)
            .map(|tx| world_transform(tile_center(tx, tile_y), roof_z).translation)
            .collect();
        assert_eq!(tiles.len(), expected.len());
        for (translation, tile_color) in &tiles {
            assert_eq!(*tile_color, color);
            assert!(expected.contains(translation));
        }
        assert_eq!(tiles.len(), (max_tx - min_tx) as usize);
    }

    fn roof_tiles(
        min_tx: u32,
        max_tx: u32,
        tile_y: u32,
        roof_z: f32,
        color: Color,
    ) -> Vec<(Vec3, Color)> {
        let mut app = App::new();
        app.add_systems(Update, move |mut commands: Commands| {
            spawn_native_roof_row(
                &mut commands,
                NativeRoofRow {
                    image: Handle::default(),
                    color,
                    min_tx,
                    max_tx,
                    tile_y,
                    z: roof_z,
                },
                |entity| {
                    entity.insert(RoofTile);
                },
            );
        });
        app.update();
        let mut tiles = Vec::new();
        let mut drawn = app.world_mut().query::<(&Sprite, &Transform, &RoofTile)>();
        for (sprite, transform, _) in drawn.iter(app.world()) {
            tiles.push((transform.translation, sprite.color));
        }
        tiles
    }

    #[test]
    fn an_empty_roof_range_places_no_tiles() {
        let tiles = roof_tiles(3, 3, 1, 2.0, Color::WHITE);
        assert_eq!(tiles.len(), 0);
    }

    #[test]
    fn a_reversed_roof_range_places_no_tiles() {
        let tiles = roof_tiles(5, 2, 1, 2.0, Color::WHITE);
        assert_eq!(tiles.len(), 0);
    }

    #[test]
    fn fishing_dock_center_is_inside_the_fishing_dock_zone() {
        let layout = OverworldLayout::homestead();
        let dock = fishing_dock_rect();
        let zone = layout
            .zone_at(dock.center())
            .expect("dock center is a zone");
        assert_eq!(zone.zone, HomesteadZone::FishingDock);
        assert_eq!(zone.bounds, dock);
    }

    #[test]
    fn tile_range_from_rect_maps_a_normal_footprint() {
        assert_eq!(
            tile_range_from_rect(tile_rect(4, 30, 13, 38)),
            (4, 13, 30, 38)
        );
    }

    #[test]
    fn tile_range_from_rect_maps_a_one_tile_footprint() {
        assert_eq!(tile_range_from_rect(tile_rect(7, 9, 8, 10)), (7, 8, 9, 10));
    }

    #[test]
    fn tile_range_from_rect_maps_a_zero_size_footprint_to_an_empty_range() {
        assert_eq!(tile_range_from_rect(tile_rect(5, 5, 5, 5)), (5, 5, 5, 5));
    }

    #[test]
    fn fishing_dock_tile_is_plank_on_the_south_walkway() {
        assert!(fishing_dock_tile_is_plank(2, 12, 5, 12, 16));
    }

    #[test]
    fn fishing_dock_tile_is_plank_on_the_east_pier_edge() {
        assert!(fishing_dock_tile_is_plank(4, 14, 5, 12, 16));
    }

    #[test]
    fn fishing_dock_tile_is_plank_rejects_open_water() {
        assert!(!fishing_dock_tile_is_plank(2, 14, 5, 12, 16));
        assert!(!fishing_dock_tile_is_plank(4, 15, 5, 12, 16));
    }

    #[test]
    fn spawn_sleep_bed_placeholder_places_bed_and_pillow_at_literal_house_spot() {
        let mut app = App::new();
        app.add_systems(Update, |mut commands: Commands| {
            spawn_sleep_bed_placeholder(&mut commands, &blank_overworld_art(), 4, 13, 30, 38);
        });
        app.update();
        let bed_center = tile_center(8, 36);
        let mut beds = app.world_mut().query::<(&Sprite, &Transform, &SleepBed)>();
        let beds: Vec<_> = beds.iter(app.world()).collect();
        assert_eq!(beds.len(), 1);
        assert_eq!(beds[0].0.color, Color::srgb(0.55, 0.28, 0.35));
        assert_eq!(
            beds[0].1.translation,
            world_transform(bed_center, 1.6).translation
        );
        let mut pillows = app
            .world_mut()
            .query_filtered::<(&Sprite, &Transform), (With<HouseEntity>, Without<SleepBed>)>();
        let pillows: Vec<_> = pillows.iter(app.world()).collect();
        assert_eq!(pillows.len(), 1);
        assert_eq!(pillows[0].0.color, Color::srgb(0.85, 0.82, 0.75));
        assert_eq!(
            pillows[0].1.translation,
            world_transform(bed_center + Vec2::new(0.0, TILE * 0.22), 1.7).translation
        );
    }

    fn blank_overworld_art() -> OverworldArt {
        let blank = Handle::default();
        OverworldArt {
            grass: blank.clone(),
            path: blank.clone(),
            wall: blank.clone(),
            soil: blank.clone(),
            roof: blank.clone(),
            grid_line: blank.clone(),
            forge_furnace: blank.clone(),
            forge_workbench: blank.clone(),
            forge_anvil: blank.clone(),
            player: HomesteadPlayerFrames {
                idle: std::array::from_fn(|_| Handle::default()),
                walk: std::array::from_fn(|_| Handle::default()),
                eat: std::array::from_fn(|_| Handle::default()),
            },
            animal: blank.clone(),
            animal_layout: Handle::default(),
        }
    }

    #[test]
    fn spawn_sleep_bed_placeholder_keeps_bed_inside_a_short_house() {
        let mut app = App::new();
        app.add_systems(Update, |mut commands: Commands| {
            spawn_sleep_bed_placeholder(&mut commands, &blank_overworld_art(), 0, 2, 0, 3);
        });
        app.update();
        let bed_center = tile_center(1, 1);
        let mut beds = app.world_mut().query::<(&Transform, &SleepBed)>();
        let beds: Vec<_> = beds.iter(app.world()).collect();
        assert_eq!(beds.len(), 1);
        assert_eq!(
            beds[0].0.translation,
            world_transform(bed_center, 1.6).translation
        );
    }

    #[test]
    fn spawn_sleep_bed_placeholder_places_two_sprites_for_a_degenerate_range() {
        let mut app = App::new();
        app.add_systems(Update, |mut commands: Commands| {
            spawn_sleep_bed_placeholder(&mut commands, &blank_overworld_art(), 5, 5, 5, 5);
        });
        app.update();
        let bed_center = tile_center(5, 6);
        let mut beds = app.world_mut().query::<(&Transform, &SleepBed)>();
        let beds: Vec<_> = beds.iter(app.world()).collect();
        assert_eq!(beds.len(), 1);
        assert_eq!(
            beds[0].0.translation,
            world_transform(bed_center, 1.6).translation
        );
        let house_sprites = app
            .world_mut()
            .query_filtered::<(), With<HouseEntity>>()
            .iter(app.world())
            .count();
        assert_eq!(house_sprites, 2);
    }

    #[test]
    fn spawn_fishing_dock_places_sixteen_tiles_with_six_planks() {
        let mut app = App::new();
        let dock = fishing_dock_rect();
        app.add_systems(Update, move |mut commands: Commands| {
            spawn_fishing_dock(&mut commands, &blank_overworld_art(), dock);
        });
        app.update();
        let plank_positions = [
            tile_center(1, 12),
            tile_center(2, 12),
            tile_center(3, 12),
            tile_center(4, 12),
            tile_center(4, 13),
            tile_center(4, 14),
        ];
        let water_positions = [
            tile_center(1, 13),
            tile_center(2, 13),
            tile_center(3, 13),
            tile_center(1, 14),
            tile_center(2, 14),
            tile_center(3, 14),
            tile_center(1, 15),
            tile_center(2, 15),
            tile_center(3, 15),
            tile_center(4, 15),
        ];
        let mut tiles = app.world_mut().query::<(&Sprite, &Transform, &FishingDock)>();
        let drawn: Vec<_> = tiles
            .iter(app.world())
            .map(|(sprite, transform, _)| (transform.translation, sprite.color))
            .collect();
        assert_eq!(drawn.len(), 16);
        for position in plank_positions {
            let expected = world_transform(position, 0.6).translation;
            let color = drawn
                .iter()
                .find(|(translation, _)| *translation == expected)
                .map(|(_, color)| *color)
                .expect("plank tile present");
            assert_eq!(color, fishing_dock_plank_color());
        }
        for position in water_positions {
            let expected = world_transform(position, 0.6).translation;
            let color = drawn
                .iter()
                .find(|(translation, _)| *translation == expected)
                .map(|(_, color)| *color)
                .expect("water tile present");
            assert_eq!(color, fishing_dock_water_color());
        }
    }

    #[test]
    fn the_road_to_the_dungeon_is_a_homestead_path() {
        assert!(homestead_path(25, 10));
        assert!(homestead_path(3, 30));
        assert!(homestead_path(40, 21));
    }

    #[test]
    fn the_meadow_beside_the_road_is_not_a_homestead_path() {
        assert!(!homestead_path(10, 10));
        assert!(!homestead_path(30, 10));
        assert!(!homestead_path(51, 39));
    }
}
