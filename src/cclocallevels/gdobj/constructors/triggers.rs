//! Constructors for trigger objects, and for the objects that work directly with them.
//!
//! Since most triggers have parameters, this module defines a struct for each one that implements [`ObjectProperties`].
//! Fill in the struct, then create the object with [`GDObject::from_config`]:
//!
//! ```
//! use gdlib::cclocallevels::gdobj::{
//!     GDObject, MoveTrigger, ids::objects, meta::GDObjConfig,
//!     structs::{DefaultMove, Easing, MoveMode},
//! };
//!
//! let trigger = MoveTrigger {
//!     move_config: MoveMode::Default(DefaultMove { dx: 30.0, dy: 0.0, x_lock: None, y_lock: None }),
//!     time: 0.5,
//!     target_group: 2,
//!     silent: false,
//!     dynamic: false,
//!     easing: Easing::default(),
//! };
//!
//! let config = GDObjConfig::new().with_pos(150.0, 105.0);
//! let object = GDObject::from_config(&config, trigger);
//! assert_eq!(object.id, objects::MOVE_TRIGGER);
//! ```
//!
//! # Triggers without parameters
//!
//! These have no struct, because they have nothing to configure. Call the function to get a [`GDObject`] directly:
//!
//! - [`show_player`] and [`hide_player`]
//! - [`show_player_trail`] and [`hide_player_trail`]
//! - [`bg_effect_on`] and [`bg_effect_off`]
//! - [`reverse_gameplay`]
//!
//! # Finding a trigger
//!
//! | Area | Types |
//! |---|---|
//! | Movement and transforms | [`MoveTrigger`], [`RotateTrigger`], [`ScaleTrigger`], [`FollowTrigger`], [`FollowPlayerYTrigger`], [`TeleportTrigger`] |
//! | Visuals | [`ColourTrigger`], [`PulseTrigger`], [`AlphaTrigger`], [`TransitionTrigger`], [`ShakeTrigger`], [`ParticleSpawnTrigger`], [`AnimateTrigger`], [`LinkVisibleTrigger`] |
//! | Camera | [`CameraZoomTrigger`], [`CameraGuide`], [`RotateGameplayTrigger`] |
//! | Control flow | [`SpawnTrigger`], [`ToggleTrigger`], [`StopTrigger`], [`GroupResetTrigger`], [`RandomTrigger`], [`AdvancedRandomTrigger`], [`OnDeathTrigger`], [`TouchTrigger`], [`EventTrigger`], [`EndTrigger`] |
//! | Items and counters | [`PickupTrigger`], [`CountTrigger`], [`InstantCountTrigger`], [`ItemEditTrigger`], [`ItemCompareTrigger`], [`PersistentItemTrigger`], [`CounterLabel`] |
//! | Collision | [`CollisionTrigger`], [`InstantCollTrigger`], [`CollisionBlock`], [`StateBlock`], [`ToggleBlock`], [`AreaStopTrigger`] |
//! | Time | [`TimewarpTrigger`], [`TimeTrigger`], [`TimeControlTrigger`], [`TimeEventTrigger`] |
//! | Player and level | [`GravityTrigger`], [`PlayerControlTrigger`], [`BGSpeedTrigger`], [`MGSpeedTrigger`], [`MiddleGroundTrigger`], [`MiddleGroundConfigTrigger`], [`UIConfigTrigger`], [`StartposConfig`], [`BPMGuide`] |
//!
//! **Note:** A lot of triggers still aren't implemented (roughly 60 of them). More are being added with each coming update, however some will take longer to add due to their complexity.
//! This note will be removed once all triggers are fully supported.
//!
//! # Converting back to a struct
//!
//! Every struct in this module supports [`ObjectProperties::from_object`].
use crate::{
    cclocallevels::gdobj::{
        Event, GDObjConfig, GDObject, GDValue, ObjectProperties,
        gameplay::{flag, float, int},
        ids::{objects::*, properties::*},
        object_descriptor,
        structs::*,
    },
    core::rand::check_seed_advanced_random,
};

// convenience functions for manually implementing `from_object` for ObjectProperties.
macro_rules! get_property {
    // get gdvalue intermediate then cast to type (b implements try_from)
    ($obj:expr, $prop:expr => $a:ident => $b:ty) => {
        match $obj.get_property($prop) {
            Some(GDValue::$a(v)) => <$b>::try_from(v).unwrap_or_default(),
            _ => <$b>::default(),
        }
    };
    // get gdvalue intermediate then cast to type (b implements from) - for to_i32
    ($obj:expr, $prop:expr => $a:ident => into $b:ty) => {
        match $obj.get_property($prop) {
            Some(GDValue::$a(v)) => <$b>::from(v),
            _ => <$b>::default(),
        }
    };
    // get gdvalue intermediate then cast to type (b is a vector type)
    ($obj:expr, $prop:expr => $a:ident => vec $b:ty) => {
        match $obj.get_property($prop) {
            Some(GDValue::$a(v)) => <$b>::try_from(v.into_vec()).unwrap_or_default(),
            _ => <$b>::default(),
        }
    };
    // special case for `Event`
    ($obj:expr, $prop:expr => Events => $b:ty) => {
        match $obj.get_property($prop) {
            Some(GDValue::Events(v)) => <$b>::try_from(v.into()).unwrap_or_default(),
            _ => <$b>::default(),
        }
    };
    // get gdvalue intermediate then cast to type (optional)
    ($obj:expr, $prop:expr => $a:ident => opt $b:ty) => {
        $obj.get_property($prop).map(|maybe_val| match maybe_val {
            GDValue::$a(v) => <$b>::try_from(v).unwrap_or_default(),
            _ => <$b>::default(),
        })
    };
}

// reads a property that may be stored as any integer-like `GDValue`.
// some objects store an integer-like property under a different variant than the property table
// (e.g. objects built by hand with `GDObject::new`), so accept any of them.
fn get_int_like(obj: &GDObject, prop: u16) -> Option<i32> {
    match obj.get_property(prop)? {
        GDValue::Int(v) => Some(v),
        GDValue::Short(v) | GDValue::Group(v) | GDValue::Item(v) => Some(v as i32),
        GDValue::ColourChannel(c) => Some(i16::from(c) as i32),
        _ => None,
    }
}

// shorthand for reading a bool property that defaults to false.
fn get_flag(obj: &GDObject, prop: u16) -> bool {
    matches!(obj.get_property(prop), Some(GDValue::Bool(true)))
}

// reads a colour channel property. `ColourTrigger::serialise` writes `COLOUR_CHANNEL` as `Short`,
// but the property type table parses it as `ColourChannel`, so both are accepted.
fn get_colour_channel(obj: &GDObject, prop: u16) -> Option<ColourChannel> {
    match obj.get_property(prop)? {
        GDValue::ColourChannel(c) => Some(c),
        other => {
            let v = match other {
                GDValue::Int(v) => v as i16,
                GDValue::Short(v) | GDValue::Group(v) | GDValue::Item(v) => v,
                _ => return None,
            };
            Some(ColourChannel::from(v))
        }
    }
}

// parses the HSV string stored in `COPY_COLOUR_SPECS`. falls back to an unmodified HSV if missing or malformed.
fn get_hsv(obj: &GDObject) -> HSVColour {
    match obj.get_property(COPY_COLOUR_SPECS) {
        Some(GDValue::String(s)) => HSVColour::parse(&s),
        _ => None,
    }
    .unwrap_or(HSVColour {
        hue_shift: 0,
        saturation_mult: 1.0,
        brightness_mult: 1.0,
        static_sat_scalar: false,
        static_bright_scalar: false,
    })
}

// reads the player-or-group target used by the targeting/directional move modes.
fn get_move_target(obj: &GDObject) -> MoveTarget {
    if get_flag(obj, CONTROLLING_PLAYER_1) {
        MoveTarget::Player1
    } else if get_flag(obj, CONTROLLING_PLAYER_2) {
        MoveTarget::Player2
    } else {
        MoveTarget::Group(get_property!(obj, TARGET_ITEM_2 => Group => i16))
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Moves objects
pub struct MoveTrigger {
    /// Details for the movement of the target group. See [`MoveMode`] struct
    pub move_config: MoveMode,
    /// Move time of group.
    pub time: f32,
    /// Group that is moving.
    pub target_group: i16,
    /// Skips collision checking with the player(s) in the path of its motion. Useful for reducing lag.
    ///
    /// **WARNING**: If this option is used with dynamic collision blocks, the game can crash!
    pub silent: bool,
    /// Updates location of the target group in real time for target/directional move modes.
    pub dynamic: bool,
    /// Eases motion
    pub easing: Easing,
}

impl ObjectProperties for MoveTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![
            (TARGET_ITEM, GDValue::Group(self.target_group)),
            (DURATION_GROUP_TRIGGER_CHANCE, GDValue::Float(self.time)),
            (SMALL_STEP, GDValue::Bool(true)),
            (DYNAMIC_MOVE, GDValue::Bool(self.dynamic)),
            (SILENT_MOVE, GDValue::Bool(self.silent)),
        ];

        add_easing(&mut properties, self.easing);

        match &self.move_config {
            MoveMode::Default(config) => {
                if let Some(lock) = config.x_lock {
                    properties.extend_from_slice(&[
                        match lock {
                            MoveLock::Player => (FOLLOW_PLAYERS_X_MOVEMENT, GDValue::Bool(true)),
                            MoveLock::Camera => (FOLLOW_CAMERAS_X_MOVEMENT, GDValue::Bool(true)),
                        },
                        (X_MOVEMENT_MULTIPLIER, GDValue::Float(config.dx)),
                    ]);
                } else {
                    properties.push((MOVE_UNITS_X, GDValue::Float(config.dx)));
                }

                if let Some(lock) = config.y_lock {
                    properties.extend_from_slice(&[
                        match lock {
                            MoveLock::Player => (FOLLOW_PLAYERS_Y_MOVEMENT, GDValue::Bool(true)),
                            MoveLock::Camera => (FOLLOW_CAMERAS_Y_MOVEMENT, GDValue::Bool(true)),
                        },
                        (Y_MOVEMENT_MULTIPLIER, GDValue::Float(config.dy)),
                    ]);
                } else {
                    properties.push((MOVE_UNITS_Y, GDValue::Float(config.dy)));
                }
            }
            MoveMode::Targeting(config) => {
                properties.push((TARGET_MOVE_MODE, GDValue::Bool(true)));
                if let Some(id) = config.center_group_id {
                    properties.push((CENTER_GROUP_ID, GDValue::Group(id)));
                }

                if let Some(axis) = config.axis_only {
                    properties.push((TARGET_MOVE_MODE_AXIS_LOCK, GDValue::AxisOnlyMove(axis)));
                }

                properties.push(match config.target_group_id {
                    MoveTarget::Player1 => (CONTROLLING_PLAYER_1, GDValue::Bool(true)),
                    MoveTarget::Player2 => (CONTROLLING_PLAYER_2, GDValue::Bool(true)),
                    MoveTarget::Group(id) => (TARGET_ITEM_2, GDValue::Group(id)),
                });
            }
            MoveMode::Directional(config) => {
                if let Some(id) = config.center_group_id {
                    properties.push((CENTER_GROUP_ID, GDValue::Group(id)));
                }

                properties.extend_from_slice(&[
                    match config.target_group_id {
                        MoveTarget::Player1 => (CONTROLLING_PLAYER_1, GDValue::Bool(true)),
                        MoveTarget::Player2 => (CONTROLLING_PLAYER_2, GDValue::Bool(true)),
                        MoveTarget::Group(id) => (TARGET_ITEM_2, GDValue::Group(id)),
                    },
                    (DIRECTIONAL_MOVE_MODE, GDValue::Bool(true)),
                    (DIRECTIONAL_MODE_DISTANCE, GDValue::Float(config.distance)),
                ]);
            }
        }

        properties
    }

    fn object_id(&self) -> i32 {
        MOVE_TRIGGER
    }

    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != MOVE_TRIGGER {
            return None;
        }

        // center group is only written when it is `Some`; GD may also store an unset center as 0.
        let center_group_id = match obj.get_property(CENTER_GROUP_ID) {
            Some(GDValue::Group(id)) if id != 0 => Some(id),
            _ => None,
        };

        let move_config = if get_flag(obj, TARGET_MOVE_MODE) {
            MoveMode::Targeting(TargetMove {
                target_group_id: get_move_target(obj),
                center_group_id,
                axis_only: get_property!(obj, TARGET_MOVE_MODE_AXIS_LOCK => AxisOnlyMove => opt AxisOnlyMove),
            })
        } else if get_flag(obj, DIRECTIONAL_MOVE_MODE) {
            MoveMode::Directional(DirectionalMove {
                target_group_id: get_move_target(obj),
                center_group_id,
                distance: get_property!(obj, DIRECTIONAL_MODE_DISTANCE => Float => f32),
            })
        } else {
            // when an axis is locked, its delta is stored as a float multiplier instead of integer units.
            let x_lock = if get_flag(obj, FOLLOW_PLAYERS_X_MOVEMENT) {
                Some(MoveLock::Player)
            } else if get_flag(obj, FOLLOW_CAMERAS_X_MOVEMENT) {
                Some(MoveLock::Camera)
            } else {
                None
            };
            let y_lock = if get_flag(obj, FOLLOW_PLAYERS_Y_MOVEMENT) {
                Some(MoveLock::Player)
            } else if get_flag(obj, FOLLOW_CAMERAS_Y_MOVEMENT) {
                Some(MoveLock::Camera)
            } else {
                None
            };

            let dx = match x_lock {
                Some(_) => get_property!(obj, X_MOVEMENT_MULTIPLIER => Float => f32),
                None => get_property!(obj, MOVE_UNITS_X => Float => f32),
            };
            let dy = match y_lock {
                Some(_) => get_property!(obj, Y_MOVEMENT_MULTIPLIER => Float => f32),
                None => get_property!(obj, MOVE_UNITS_Y => Float => f32),
            };

            MoveMode::Default(DefaultMove {
                dx,
                dy,
                x_lock,
                y_lock,
            })
        };

        Some(Self {
            move_config,
            time: get_property!(obj, DURATION_GROUP_TRIGGER_CHANCE => Float => f32),
            target_group: get_property!(obj, TARGET_ITEM => Group => i16),
            silent: get_flag(obj, SILENT_MOVE),
            dynamic: get_flag(obj, DYNAMIC_MOVE),
            easing: Easing::from_object(obj),
        })
    }
}

/// Starts the player at some arbitrary position in the level. If there are multiple in the same level, the one that is furthest to the right and not disabled starts the player.
#[derive(Debug, Default, Clone, Copy)]
#[allow(missing_docs)]
pub struct StartposConfig {
    /// Starting speed of player
    pub start_speed: Speed,
    pub starting_gamemode: Gamemode,
    pub starting_as_mini: bool,
    pub starting_as_dual: bool,
    pub starting_mirrored: bool,
    pub reset_camera: bool,
    pub rotate_gameplay: bool,
    pub reverse_gameplay: bool,
    pub target_order: i32,
    pub target_channel: i32,
    /// Startpos won't start the player here.
    pub disabled: bool,
}

impl ObjectProperties for StartposConfig {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        vec![
            (STARTPOS_SPEED, GDValue::Speed(self.start_speed)),
            (STARTPOS_GAMEMODE, GDValue::Gamemode(self.starting_gamemode)),
            (STARTPOS_MINI_MODE, GDValue::Bool(self.starting_as_mini)),
            (STARTPOS_DUAL_MODE, GDValue::Bool(self.starting_as_dual)),
            (STARTPOS_IS_DISABLED, GDValue::Bool(self.disabled)),
            (STARTPOS_MIRROR_MODE, GDValue::Bool(self.starting_mirrored)),
            (
                STARTPOS_ROTATE_GAMEPLAY,
                GDValue::Bool(self.rotate_gameplay),
            ),
            (
                STARTPOS_REVERSE_GAMEPLAY,
                GDValue::Bool(self.reverse_gameplay),
            ),
            (STARTPOS_TARGET_ORDER, GDValue::Int(self.target_order)),
            (STARTPOS_TARGET_CHANNEL, GDValue::Int(self.target_channel)),
            (STARTPOS_RESET_CAMERA, GDValue::Bool(self.reset_camera)),
            // not sure what these properties do but they are required for the trigger to work
            // 10000 + x => `kAx`
            // i suspect that these might be related to the level start string somehow
            (10010, GDValue::Int(0)),
            (10011, GDValue::String(String::new())),
            (10022, GDValue::Int(0)),
            (10023, GDValue::Int(0)),
            (10024, GDValue::Int(0)),
            (10027, GDValue::Int(1)),
            (10031, GDValue::Int(1)),
            (10032, GDValue::Int(1)),
            (10033, GDValue::Int(1)),
            (10034, GDValue::Int(1)),
            (10036, GDValue::Int(0)),
            (10037, GDValue::Int(1)),
            (10038, GDValue::Int(1)),
            (10039, GDValue::Int(1)),
            (10040, GDValue::Int(1)),
            (10041, GDValue::Int(1)),
            (10042, GDValue::Int(1)),
            (10043, GDValue::Int(0)),
            (10044, GDValue::Int(0)),
            (10045, GDValue::Int(1)),
            (10046, GDValue::Int(0)),
            (10009, GDValue::Int(1)),
        ]
    }

    fn object_id(&self) -> i32 {
        START_POSITION
    }
    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != START_POSITION {
            return None;
        }

        let start_speed = get_property!(obj, STARTPOS_SPEED => Speed => Speed);
        let starting_gamemode = get_property!(obj, STARTPOS_GAMEMODE => Gamemode => Gamemode);
        let starting_as_mini = get_property!(obj, STARTPOS_MINI_MODE => Bool => bool);
        let starting_as_dual = get_property!(obj, STARTPOS_DUAL_MODE => Bool => bool);
        let disabled = get_property!(obj, STARTPOS_IS_DISABLED => Bool => bool);
        let starting_mirrored = get_property!(obj, STARTPOS_MIRROR_MODE => Bool => bool);
        let rotate_gameplay = get_property!(obj, STARTPOS_ROTATE_GAMEPLAY => Bool => bool);
        let reverse_gameplay = get_property!(obj, STARTPOS_REVERSE_GAMEPLAY => Bool => bool);
        let target_order = get_property!(obj, STARTPOS_TARGET_ORDER => Int => i32);
        let target_channel = get_property!(obj, STARTPOS_TARGET_CHANNEL => Int => i32);
        let reset_camera = get_property!(obj, STARTPOS_RESET_CAMERA => Bool => bool);

        // the rest of the properties that are required to serialize this object correctly will be filled in in `self.serialize`
        // since they are all unknown, they are not parsed

        Some(Self {
            start_speed,
            starting_gamemode,
            starting_as_mini,
            starting_as_dual,
            starting_mirrored,
            reset_camera,
            rotate_gameplay,
            reverse_gameplay,
            target_order,
            target_channel,
            disabled,
        })
    }
}
/// Sets the colour of a colour channel.
#[derive(Debug, Clone, PartialEq)]
pub struct ColourTrigger {
    /// The new colour of the target channel. This field is an (R, G, B) tuple of `u8`s (which can also be obtained from a hexcode string via [`Colour::from_hex`]).
    pub colour: Colour,
    /// The channel to change the colour of
    pub channel: ColourChannel,
    /// Opacity of colour: 0.0 = transparent, 1.0 = opaque.
    pub opacity: f32,
    /// Use blending for this colour
    pub blending: bool,
    /// Use player colour 1 instead of the specified colour.
    pub use_player_col_1: bool,
    /// Use player colour 2 instead of the specified colour.
    pub use_player_col_2: bool,
    /// Amount of time in seconds that it takes to fade from the old colour to the new colour.
    pub fade_time: f32,
    /// Optional setup for copying a colour from another colour channel.
    pub copy_colour: Option<CopyColourConfig>,
}

impl ObjectProperties for ColourTrigger {
    fn object_id(&self) -> i32 {
        COLOR_TRIGGER
    }
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![
            (
                DURATION_GROUP_TRIGGER_CHANCE,
                GDValue::Float(self.fade_time),
            ),
            (USING_PLAYER_COLOUR_1, GDValue::Bool(self.use_player_col_1)),
            (USING_PLAYER_COLOUR_2, GDValue::Bool(self.use_player_col_2)),
            (COLOUR_CHANNEL, GDValue::ColourChannel(self.channel)),
            (OPACITY, GDValue::Float(self.opacity)),
            (BLENDING_ENABLED, GDValue::Bool(self.blending)),
            (RED, GDValue::Int(self.colour.red as i32)),
            (GREEN, GDValue::Int(self.colour.green as i32)),
            (BLUE, GDValue::Int(self.colour.blue as i32)),
        ];

        if let Some(ref config) = self.copy_colour {
            let cfg_string = config.hsv_config.to_string();
            if !config.use_legacy_hsv {
                properties.push((NO_LEGACY_HSV, GDValue::Bool(true)));
            }

            properties.push((COPY_OPACITY, GDValue::Bool(config.copy_opacity)));
            properties.push((COPY_COLOUR_SPECS, GDValue::String(cfg_string)));
            properties.push((
                COPY_COLOUR_FROM_CHANNEL,
                GDValue::ColourChannel(config.original_ch),
            ));
        }
        properties
    }

    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != COLOR_TRIGGER {
            return None;
        }

        // copy colour is only serialised when it is `Some`, and always includes the source channel.
        let copy_colour =
            get_colour_channel(obj, COPY_COLOUR_FROM_CHANNEL).map(|original_ch| CopyColourConfig {
                original_ch,
                hsv_config: get_hsv(obj),
                use_legacy_hsv: !get_flag(obj, NO_LEGACY_HSV),
                copy_opacity: get_flag(obj, COPY_OPACITY),
            });

        let colour = Colour {
            red: get_property!(obj, RED => Int => u8),
            green: get_property!(obj, GREEN => Int => u8),
            blue: get_property!(obj, BLUE => Int => u8),
        };

        // GD's default opacity is 1.0, so don't fall back to 0.0 (fully transparent).
        let opacity = match obj.get_property(OPACITY) {
            Some(GDValue::Float(o)) => o,
            _ => 1.0,
        };

        Some(Self {
            colour,
            channel: get_colour_channel(obj, COLOUR_CHANNEL).unwrap_or_default(),
            opacity,
            blending: get_flag(obj, BLENDING_ENABLED),
            use_player_col_1: get_flag(obj, USING_PLAYER_COLOUR_1),
            use_player_col_2: get_flag(obj, USING_PLAYER_COLOUR_2),
            fade_time: get_property!(obj, DURATION_GROUP_TRIGGER_CHANCE => Float => f32),
            copy_colour,
        })
    }
}

/// Temporarily changes the colour of a colour channel/group by fading the colour in/out.
#[derive(Debug, Clone, PartialEq)]
pub struct PulseTrigger {
    /// Fade-in time of the pulse in seconds  
    pub pulse_fade_in_time: f32,
    /// How long the pulsed colour stays before fading out (in seconds).  
    pub pulse_hold_time: f32,
    /// Fade-out time of the pulse in seconds  
    pub pulse_fade_out_time: f32,
    /// Disable all other pulses of the same ID when this trigger is activated.
    pub exclusive_pulse: bool,
    /// Target group/channel of pulse. See [`PulseTarget`]
    pub pulse_target: PulseTarget,
    /// Colour settings of this pulse. See [`PulseMode`]
    pub pulse_mode: PulseMode,
}

impl ObjectProperties for PulseTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![
            (PULSE_FADE_IN_TIME, GDValue::Float(self.pulse_fade_in_time)),
            (PULSE_HOLD_TIME, GDValue::Float(self.pulse_hold_time)),
            (
                PULSE_FADE_OUT_TIME,
                GDValue::Float(self.pulse_fade_out_time),
            ),
            (EXCLUSIVE_PULSE_MODE, GDValue::Bool(self.exclusive_pulse)),
        ];
        match self.pulse_target {
            PulseTarget::Channel(c) => properties.push((TARGET_ITEM, GDValue::Group(c.id()))),
            PulseTarget::Group(g) => {
                properties.extend_from_slice(&[
                    (
                        PULSE_DETAIL_COLOUR_ONLY,
                        GDValue::Bool(g.detail_colour_only),
                    ),
                    (PULSE_MAIN_COLOUR_ONLY, GDValue::Bool(g.main_colour_only)),
                    (TARGET_ITEM, GDValue::Group(g.group_id)),
                ]);
            }
        }

        match &self.pulse_mode {
            PulseMode::Colour(c) => properties.extend_from_slice(&c.to_properties()),
            PulseMode::HSV(h) => {
                properties.extend_from_slice(&[
                    (NO_LEGACY_HSV, GDValue::Bool(h.use_static_hsv)),
                    (COPY_COLOUR_SPECS, GDValue::String(h.hsv_config.to_string())),
                    (
                        COPY_COLOUR_FROM_CHANNEL,
                        GDValue::ColourChannel(h.colour_id),
                    ),
                ]);
            }
        }
        properties
    }

    fn object_id(&self) -> i32 {
        PULSE_TRIGGER
    }

    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != PULSE_TRIGGER {
            return None;
        }

        let target_id = get_property!(obj, TARGET_ITEM => Group => i16);

        // GD marks group pulses with `PULSE_GROUP`. `serialise` doesn't write that flag, but it always
        // writes the main/detail-only flags for group targets, so their presence also means "group".
        let is_group = get_flag(obj, PULSE_GROUP)
            || obj.has_property(PULSE_MAIN_COLOUR_ONLY)
            || obj.has_property(PULSE_DETAIL_COLOUR_ONLY);

        let pulse_target = if is_group {
            PulseTarget::Group(PulseGroup {
                group_id: target_id,
                main_colour_only: get_flag(obj, PULSE_MAIN_COLOUR_ONLY),
                detail_colour_only: get_flag(obj, PULSE_DETAIL_COLOUR_ONLY),
            })
        } else {
            PulseTarget::Channel(ColourChannel::from(target_id))
        };

        // same idea as above: GD sets `HSV_IS_ENABLED`, `serialise` only writes the HSV string.
        let is_hsv = get_flag(obj, HSV_IS_ENABLED) || obj.has_property(COPY_COLOUR_SPECS);

        let pulse_mode = if is_hsv {
            PulseMode::HSV(PulseHSV {
                hsv_config: get_hsv(obj),
                use_static_hsv: get_flag(obj, NO_LEGACY_HSV),
                colour_id: get_colour_channel(obj, COPY_COLOUR_FROM_CHANNEL).unwrap_or_default(),
            })
        } else {
            PulseMode::Colour(Colour {
                red: get_property!(obj, RED => Int => u8),
                green: get_property!(obj, GREEN => Int => u8),
                blue: get_property!(obj, BLUE => Int => u8),
            })
        };

        Some(Self {
            pulse_fade_in_time: get_property!(obj, PULSE_FADE_IN_TIME => Float => f32),
            pulse_hold_time: get_property!(obj, PULSE_HOLD_TIME => Float => f32),
            pulse_fade_out_time: get_property!(obj, PULSE_FADE_OUT_TIME => Float => f32),
            exclusive_pulse: get_flag(obj, EXCLUSIVE_PULSE_MODE),
            pulse_target,
            pulse_mode,
        })
    }
}

object_descriptor!(
    /// Stop trigger
    StopTrigger: STOP_TRIGGER => {
        /// Target group to stop/pause/resume
        target_group: i16 => Group TARGET_ITEM,
        /// Stop mode (see [`StopMode`] struct)
        stop_mode: StopMode => StopMode STOP_MODE,
        /// Only stops certain triggers within a group if enabled.
        use_control_id: bool => Bool USE_CONTROL_ID
    }
);

object_descriptor!(
    /// Alpha trigger
    AlphaTrigger: ALPHA_TRIGGER => {
        /// Target group to change opacity of
        target_group: i16 => Group TARGET_ITEM,
        /// Opacity to set group at
        opacity: f32 => Float OPACITY,
        /// Time to fade to the opacity
        fade_time: f32 => Float DURATION_GROUP_TRIGGER_CHANCE
    }
);

object_descriptor!(
    /// Toggle trigger
    ToggleTrigger: TOGGLE_TRIGGER => {
        /// Target group to toggle
        target_group: i16 => Group TARGET_ITEM,
        /// Active group instead of deactivating?
        activate_group: bool => Bool ACTIVATE_GROUP
    }
);

/// Sets a transition mode for objects on an edge of the screen.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TransitionTrigger {
    /// Type of transition
    pub transition: TransitionType,
    /// Which objects the transition applies to
    pub mode: TransitionMode,
    /// Transition only applies to objects on this channel. Channel 0 applies to all objects.
    pub channel: i32,
}

impl ObjectProperties for TransitionTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        vec![
            (
                ENTEREXIT_TRANSITION_CONFIG,
                GDValue::TransitionMode(self.mode),
            ),
            (TARGET_TRANSITION_CHANNEL, GDValue::Int(self.channel)),
        ]
    }
    fn object_id(&self) -> i32 {
        self.transition as i32
    }
    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        Some(Self {
            transition: TransitionType::try_from(obj.id).ok()?,
            mode: get_property!(obj, ENTEREXIT_TRANSITION_CONFIG => TransitionMode => TransitionMode),
            channel: get_property!(obj, TARGET_TRANSITION_CHANNEL => Int => i32),
        })
    }
}

// misc stuff

object_descriptor!(
    /// This object ensures that if any one of the objects in the group is visible, then all are loaded
    LinkVisibleTrigger: LINK_VISIBLE_TRIGGER => {
        /// group that is linked visibly
        target_group: i16 => Group TARGET_ITEM
    }
);

object_descriptor!(
    /// Timewarp trigger
    TimewarpTrigger: TIMEWARP_TRIGGER => {
        /// How much to speed up/slow down time by. 1.0 is the default
        time_scale: f32 => Float TIMEWARP_AMOUNT
    }
);

// these have no params so we don't need a struct for them

/// Returns a reverse gameplay trigger
/// # Arguments
/// * `config`: General object options, such as position and scale
#[inline]
pub fn reverse_gameplay(config: &GDObjConfig) -> GDObject {
    GDObject::new(REVERSE_TRIGGER, config, vec![])
}

/// Returns a trigger that shows the player
/// # Arguments
/// * `config`: General object options, such as position and scale
#[inline]
pub fn show_player(config: &GDObjConfig) -> GDObject {
    GDObject::new(SHOW_PLAYER_TRIGGER, config, vec![])
}

/// Returns a trigger that hides the player
/// # Arguments
/// * `config`: General object options, such as position and scale
#[inline]
pub fn hide_player(config: &GDObjConfig) -> GDObject {
    GDObject::new(HIDE_PLAYER_TRIGGER, config, vec![])
}

/// Returns a trigger that shows the player trail
/// # Arguments
/// * `config`: General object options, such as position and scale
#[inline]
pub fn show_player_trail(config: &GDObjConfig) -> GDObject {
    GDObject::new(ENABLE_GHOST_TRAIL, config, vec![])
}

/// Returns a trigger that hides the player trail
/// # Arguments
/// * `config`: General object options, such as position and scale
#[inline]
pub fn hide_player_trail(config: &GDObjConfig) -> GDObject {
    GDObject::new(DISABLE_GHOST_TRAIL, config, vec![])
}

/// Returns a trigger that enables the background effect
/// # Arguments
/// * `config`: General object options, such as position and scale
#[inline]
pub fn bg_effect_on(config: &GDObjConfig) -> GDObject {
    GDObject::new(BACKGROUND_EFFECT_ON_TRIGGER, config, vec![])
}

/// Returns a trigger that disables the background effect
/// # Arguments
/// * `config`: General object options, such as position and scale
#[inline]
pub fn bg_effect_off(config: &GDObjConfig) -> GDObject {
    GDObject::new(BACKGROUND_EFFECT_OFF_TRIGGER, config, vec![])
}

object_descriptor!(
    /// Group reset trigger
    GroupResetTrigger: RESET_TRIGGER => {
        /// group that is to be reset
        target_group: i16 => Group TARGET_ITEM
    }
);

object_descriptor!(
    /// Shake trigger
    ShakeTrigger: SHAKE_TRIGGER => {
        /// Strength of shake
        strength: f32 => Float SHAKE_STRENGTH,
        /// Interval in seconds between each shake in seconds (range given in editor: 0.00 - 0.10)
        interval: f32 => Float SHAKE_INTERVAL,
        /// Total duration of shaking
        duration: f32 => Float DURATION_GROUP_TRIGGER_CHANCE
    }
);

object_descriptor!(
    /// Background speed trigger
    BGSpeedTrigger: BACKGROUND_SPEED_TRIGGER => {
        /// X-axis speed of BG in terms of player speed. Default is 0.3
        mod_x: f32 => Float X_MOVEMENT_MULTIPLIER,
        /// Y-axis speed of BG in terms of player speed. Default is 0.5
        mod_y: f32 => Float Y_MOVEMENT_MULTIPLIER
    }
);

object_descriptor!(
    /// Middleground speed trigger
    MGSpeedTrigger: MIDDLEGROUND_SPEED_TRIGGER => {
        /// X-axis speed of MG in terms of player speed. Default is 0.3
        mod_x: f32 => Float X_MOVEMENT_MULTIPLIER,
        /// Y-axis speed of MG in terms of player speed. Default is 0.5
        mod_y: f32 => Float Y_MOVEMENT_MULTIPLIER
    }
);

object_descriptor!(
    /// Controls what the player can and can't do. Useful for suppressing player input.
    PlayerControlTrigger: PLAYER_CONTROL_TRIGGER => {
        /// Enables these controls for player 1
        p1: bool => Bool CONTROLLING_PLAYER_1,
        /// Enables these controls for player 2
        p2: bool => Bool CONTROLLING_PLAYER_2,
        /// Cancel's the player's current jump
        stop_jump: bool => Bool STOP_PLAYER_JUMP,
        /// Stops the player from moving
        stop_move: bool => Bool STOP_PLAYER_MOVEMENT,
        /// Stops the player's rotation
        stop_rotation: bool => Bool STOP_PLAYER_ROTATION,
        /// Stops the player from sliding after a force
        stop_slide: bool => Bool STOP_PLAYER_SLIDING
    }
);

/// Sets the gravity intensity.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GravityTrigger {
    /// Intensity of gravity. 0 = no gravity, <1 = decreased gravity, 1 = normal gravity >1 = boosted gravity
    pub gravity: f32,
    /// Optional player to assign gravity to. The two players can have different gravities.
    pub target_player: Option<TargetPlayer>,
}

impl ObjectProperties for GravityTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![(GRAVITY, GDValue::Float(self.gravity))];

        if let Some(player) = self.target_player {
            properties.push((player as u16, GDValue::Bool(true)));
        }
        properties
    }
    fn object_id(&self) -> i32 {
        GRAVITY_TRIGGER
    }
    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != GRAVITY_TRIGGER {
            return None;
        }

        let target_player = if obj.has_property(TargetPlayer::Player1 as u16) {
            Some(TargetPlayer::Player1)
        } else if obj.has_property(TargetPlayer::Player2 as u16) {
            Some(TargetPlayer::Player2)
        } else if obj.has_property(TargetPlayer::PlayerTarget as u16) {
            Some(TargetPlayer::PlayerTarget)
        } else {
            None
        };

        Some(Self {
            gravity: get_property!(obj, GRAVITY => Float => f32),
            target_player,
        })
    }
}

object_descriptor!(
    /// Initiates level ending
    EndTrigger: END_TRIGGER => {
        /// Optional group to spawn once the end trigger is activated
        "opt" spawn_id: i16 => Group TARGET_ITEM,
        /// Optional group for the player to grabitate to upon finishing
        "opt" target_pos: i16 => Group TARGET_ITEM_2,
        /// Disables visual end effects
        no_effects: bool => Bool NO_END_EFFECTS,
        /// Instantly finishes the level when triggered
        instant: bool => Bool INSTANT_END,
        /// Disable end sound effects
        no_sfx: bool => Bool NO_END_SOUND_EFFECTS,
    }
);

// items and counters

/// Visual item display. Helpful when trying to see what value an item has.
#[derive(Debug, Clone, PartialEq)]
pub struct CounterLabel {
    /// Item to display
    pub item: Item,
    /// Visual alignment of label. See [`ItemAlign`].
    pub align: ItemAlign,
    /// Only show whole seconds if the item is a timer
    pub seconds_only: bool,
}

impl ObjectProperties for CounterLabel {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![
            (SECONDS_ONLY, GDValue::Bool(self.seconds_only)),
            (COUNTER_ALIGNMENT, GDValue::ItemAlign(self.align)),
        ];

        match self.item {
            n @ (Item::Attempts | Item::MainTime | Item::Points) => {
                properties.push((
                    SPECIAL_COUNTER_MODE,
                    GDValue::CounterMode(n.as_special_mode().unwrap()),
                ));
            }
            Item::Counter(c) => {
                properties.push((INPUT_ITEM_1, GDValue::Item(c)));
            }
            Item::Timer(t) => {
                properties.extend_from_slice(&[
                    (INPUT_ITEM_1, GDValue::Item(t)),
                    (IS_TIMER, GDValue::Bool(true)),
                ]);
            }
        }
        properties
    }

    fn object_id(&self) -> i32 {
        COUNTER_LABEL
    }

    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != COUNTER_LABEL {
            return None;
        }

        let item = if let Some(GDValue::CounterMode(c)) = obj.get_property(SPECIAL_COUNTER_MODE) {
            Item::from_counter_mode(c)
        } else {
            let id = match obj.get_property(INPUT_ITEM_1) {
                Some(GDValue::Item(c)) => c,
                _ => 0,
            };

            match obj.get_property(IS_TIMER) {
                Some(GDValue::Bool(b)) if b => Item::Timer(id),
                _ => Item::Counter(id),
            }
        };

        Some(Self {
            seconds_only: get_property!(obj, SECONDS_ONLY => Bool => bool),
            align: get_property!(obj, COUNTER_ALIGNMENT => ItemAlign => ItemAlign),
            item,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Performs an atomic operation to mutate an item's value.
///
/// The value that is set to the target item is evaluated like so:
/// 1. The value of each specified operand is fetched and an intermediate result (referred to as the operand result in the struct's remaining documentation) is computed.
///     * In the case that no operands are specified, this result is not computed.
///     * In the case that one operand is specified, this result is the value of that operand.
///     * In the case that two operands are specified, this result = `first <op> second`, where `op` is the `id_op`.
/// 2. The operand result is then modified according to the value of the modifier and `multiply_mod`. If the operand result was not computed, the operand result is now set to the value of the modifier.
///    Otherwise, the operand result becomes `operand result <op> modifier` where `op` is multiplication if `multiply_mod` is enabled and division if not.
/// 3. The operand result is rounded according to `id_rounding` and then its sign is modified according to `id_sign`.
/// 4. If `assign_op` is set to something other than `Op::Set`, the operand result becomes `current target item value <op> operand result` where `op` is `assign_op`.
/// 5. If step 4 executed, the operand result is rounded again according to `result_rounding` and then its sign is modified according to `result_sign`.
/// 6. Finally, the value of the target item is set to the operand result.
pub struct ItemEditTrigger {
    /// Left-hand operand
    pub operand1: Option<Item>,
    /// Right-hand operand
    pub operand2: Option<Item>,
    /// Item that will be assigned to when the trigger finishes executing
    pub target: Item,
    /// An immediate value that can be used to modify the value directly. For example, using `=` as the assignment operator with both operands set to None will simply set the value of the target to the modifier.
    /// This value can also be used to multiply the result after adding the two operands together as well as a number of other things.
    pub modifier: f32,
    /// Operator for modifying target; see [`Op`] enum. This operator determines how the computed result from the operands is assigned to the target item.
    /// When set to `Op::Set` (assignment, `=` in-game), the result will simply be assigned to the target item.
    /// When set to an arithmetic operator, the target item will be set according to the equation `previous value <operator> computed value`.
    /// For example, when set to `Op::Add`, the target's existing value will be updated by adding the computed value between the operands to itself.
    pub assign_op: Op,
    /// Determines whether the modifier should multiply to the operand result or divide it. If `true`, the operand result is multiplied by the modifier; otherwise the operand result is divided by the modifier.
    ///
    /// Note: This value is also an operator, however it only works properly with `Op::Mul` and `Op::Div`. For this reason, the parameter was collapsed to a boolean.
    /// Nobody knows why RobTop didn't also support adding and subtracting the modifier from the operand result as those are also perfectly valid operations and would allow for more flexibility within this trigger.
    /// Maybe one day RobTop will regain his senses and finally add support for this.
    pub multiply_mod: bool,
    /// Operator that determines the result of the first step. Accepts all values of [`Op`] except for `Op::Set`.
    pub id_op: Op,
    /// How the result from the second step is rounded. See [`RoundMode`].
    pub id_rounding: RoundMode,
    /// How the result from the fourth step is rounded. See [`RoundMode`].
    pub result_rounding: RoundMode,
    /// How the sign of the result from the second step is set. This happens after rounding. See [`SignMode`].
    pub id_sign: SignMode,
    /// How the sign of the result from the fourth step is set. This happens after rounding. See [`SignMode`].
    pub result_sign: SignMode,
}

impl ObjectProperties for ItemEditTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        // transmute to compare operator since `COMPARE_OPERATOR` is used for this property
        let mod_op = CompareOp::try_from(match self.multiply_mod {
            true => Op::Mul as i32,
            false => Op::Div as i32,
        })
        .unwrap();

        let mut properties = vec![
            (TARGET_ITEM, GDValue::Group(self.target.id())),
            (TARGET_ITEM_TYPE, GDValue::ItemType(self.target.get_type())),
            (MODIFIER, GDValue::Float(self.modifier)),
            (LEFT_OPERATOR, GDValue::ItemEditOperator(self.assign_op)),
            (RIGHT_OPERATOR, GDValue::ItemEditOperator(self.id_op)),
            (COMPARE_OPERATOR, GDValue::ItemCompareOperator(mod_op)),
            (
                LEFT_ROUND_MODE,
                GDValue::ItemEditRoundMode(self.id_rounding),
            ),
            (
                RIGHT_ROUND_MODE,
                GDValue::ItemEditRoundMode(self.result_rounding),
            ),
            (LEFT_SIGN_MODE, GDValue::ItemEditSignMode(self.id_sign)),
            (RIGHT_SIGN_MODE, GDValue::ItemEditSignMode(self.result_sign)),
        ];

        if let Some(item) = self.operand1 {
            properties.extend_from_slice(&[
                (INPUT_ITEM_1, GDValue::Item(item.id())),
                (FIRST_ITEM_TYPE, GDValue::ItemType(item.get_type())),
            ]);
        }

        if let Some(item) = self.operand2 {
            properties.extend_from_slice(&[
                (INPUT_ITEM_2, GDValue::Item(item.id())),
                (SECOND_ITEM_TYPE, GDValue::ItemType(item.get_type())),
            ]);
        }
        properties
    }
    fn object_id(&self) -> i32 {
        ITEM_EDIT_TRIGGER
    }

    fn from_object(obj: &GDObject) -> Option<ItemEditTrigger> {
        if obj.id != ITEM_EDIT_TRIGGER {
            return None;
        }

        // A counter or timer operand is only present if its ID != 0.
        // Points, attempts and main time have no ID (it's always 0), so their type alone marks them as present.
        let read_item = |id_prop, type_prop| -> Option<Item> {
            let item_type = match obj.get_property(type_prop) {
                Some(GDValue::ItemType(t)) => t,
                _ => ItemType::default(),
            };
            let id = match obj.get_property(id_prop) {
                Some(GDValue::Item(id)) => id,
                _ => 0,
            };
            match item_type {
                ItemType::Points | ItemType::Attempts | ItemType::MainTime => {
                    Some(Item::from_id_type(0, item_type))
                }
                _ if id != 0 => Some(Item::from_id_type(id, item_type)),
                _ => None,
            }
        };

        let operand1 = read_item(INPUT_ITEM_1, FIRST_ITEM_TYPE);
        let operand2 = read_item(INPUT_ITEM_2, SECOND_ITEM_TYPE);

        // target is required, so fall back to a default rather than returning None.
        let target = {
            let id = match obj.get_property(TARGET_ITEM) {
                Some(GDValue::Group(id)) => id,
                _ => 0,
            };
            let item_type = match obj.get_property(TARGET_ITEM_TYPE) {
                Some(GDValue::ItemType(t)) => t,
                _ => ItemType::default(),
            };
            Item::from_id_type(id, item_type)
        };

        let modifier = match obj.get_property(MODIFIER) {
            Some(GDValue::Float(m)) => m,
            _ => 1.0,
        };

        // transmutate COMPARE_OPERATOR since this property has type of ItemCompareOperator (we want ItemEditOperator).
        let multiply_mod = match obj.get_property(COMPARE_OPERATOR) {
            Some(GDValue::ItemCompareOperator(CompareOp::Less)) => true, // Op::Mul
            Some(GDValue::ItemCompareOperator(CompareOp::LessOrEquals)) => false, // Op::Div
            _ => false,
        };

        let assign_op = match obj.get_property(LEFT_OPERATOR) {
            Some(GDValue::ItemEditOperator(op)) => op,
            _ => Op::Set,
        };
        let id_op = match obj.get_property(RIGHT_OPERATOR) {
            Some(GDValue::ItemEditOperator(op)) => op,
            _ => Op::Add,
        };

        let id_rounding = match obj.get_property(LEFT_ROUND_MODE) {
            Some(GDValue::ItemEditRoundMode(m)) => m,
            _ => RoundMode::default(),
        };
        let result_rounding = match obj.get_property(RIGHT_ROUND_MODE) {
            Some(GDValue::ItemEditRoundMode(m)) => m,
            _ => RoundMode::default(),
        };

        let id_sign = match obj.get_property(LEFT_SIGN_MODE) {
            Some(GDValue::ItemEditSignMode(m)) => m,
            _ => SignMode::default(),
        };
        let result_sign = match obj.get_property(RIGHT_SIGN_MODE) {
            Some(GDValue::ItemEditSignMode(m)) => m,
            _ => SignMode::default(),
        };

        Some(ItemEditTrigger {
            operand1,
            operand2,
            target,
            modifier,
            assign_op,
            multiply_mod,
            id_op,
            id_rounding,
            result_rounding,
            id_sign,
            result_sign,
        })
    }
}

impl ItemEditTrigger {
    /// Evaluates the result between two given items according to the configuration of this object. The first two parameters correspond to the values of `self.operand1` and `self.operand2` respectively.
    /// The returned result is what would be written to the target item had this been in a real item edit trigger.
    ///
    /// The parameters are typed `f64`, which is a type that stores both `f32` and `i32` at full precision. Please cast your counter/timer value with this in mind.
    ///
    /// Depending on the configuration of this object, the two parameters don't always get used (for example, if `self.operand2` is `None`). In the case that a parameter is not used, it can have any value.
    pub fn eval_result(&self, operand1: f64, operand2: f64, current_value_at_target: f64) -> f64 {
        let get_item_value = |field: Item, current_value: f64| -> f64 {
            if field.get_type() == ItemType::Counter {
                (current_value).trunc() // integer conversion
            } else {
                current_value
            }
        };

        let mut id_result = match (self.operand1, self.operand2) {
            (None, None) => self.modifier as f64,
            (Some(o1), None) => get_item_value(o1, operand1),
            (None, Some(o2)) => get_item_value(o2, operand2),
            (Some(o1), Some(o2)) => self
                .id_op
                .eval(get_item_value(o1, operand1), get_item_value(o2, operand2)),
        };

        if !(self.operand1.is_none() && self.operand2.is_none()) {
            id_result = if self.multiply_mod { Op::Mul } else { Op::Div }
                .eval(id_result, self.modifier as f64);
        }

        id_result = self.id_sign.eval(self.id_rounding.eval(id_result));
        if self.assign_op != Op::Set {
            id_result = self.assign_op.eval(current_value_at_target, id_result);
            id_result = self.result_sign.eval(self.result_rounding.eval(id_result));
        }

        id_result
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Spawns groups based on a comparsion between two items.
///
/// The comparison evalutes both sides at the time of being called. Each side is evaluted as follows:
/// 1. The item's value is read
/// 2. Based on the modifying operator, the value is then also modified with the second operator being the modifier value. For example, it may get multiplied by 0.75 if the modifier is 0.75 and the modifying operand is multiplication.
/// 3. The result is rounded based on the [`RoundMode`]
/// 4. The result's sign is modified based on the [`SignMode`]
pub struct ItemCompareTrigger {
    /// Group that is activated when the comparison is true. Set to 0 to not spawn a group.
    pub true_id: i16,
    /// Group that is activated when the comparison is false. Set to 0 to not spawn a group.
    pub false_id: i16,
    /// Left-hand operand of comparison. See [`CompareOperand`].
    pub lhs: CompareOperand,
    /// Right-hand operand of comparison. See [`CompareOperand`].
    pub rhs: CompareOperand,
    /// Operator used to compare the two sides. See [`CompareOp`] enum.
    pub compare_op: CompareOp,
    /// Tolerant range of comparsion. Comparsion will be true if the resulting value is off by at most this value.
    pub tolerance: f32,
}

impl ObjectProperties for ItemCompareTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        vec![
            (TARGET_ITEM, GDValue::Group(self.true_id)),
            (TARGET_ITEM_2, GDValue::Group(self.false_id)),
            (INPUT_ITEM_1, GDValue::Item(self.lhs.operand_item.id())),
            (INPUT_ITEM_2, GDValue::Item(self.rhs.operand_item.id())),
            (
                FIRST_ITEM_TYPE,
                GDValue::ItemType(self.lhs.operand_item.get_type()),
            ),
            (
                SECOND_ITEM_TYPE,
                GDValue::ItemType(self.rhs.operand_item.get_type()),
            ),
            (MODIFIER, GDValue::Float(self.lhs.modifier)),
            (SECOND_MODIFIER, GDValue::Float(self.rhs.modifier)),
            (LEFT_OPERATOR, GDValue::ItemEditOperator(self.lhs.mod_op)),
            (RIGHT_OPERATOR, GDValue::ItemEditOperator(self.rhs.mod_op)),
            (
                COMPARE_OPERATOR,
                GDValue::ItemCompareOperator(self.compare_op),
            ),
            (TOLERANCE, GDValue::Float(self.tolerance)),
            (
                LEFT_ROUND_MODE,
                GDValue::ItemEditRoundMode(self.lhs.rounding),
            ),
            (
                RIGHT_ROUND_MODE,
                GDValue::ItemEditRoundMode(self.rhs.rounding),
            ),
            (LEFT_SIGN_MODE, GDValue::ItemEditSignMode(self.lhs.sign)),
            (RIGHT_SIGN_MODE, GDValue::ItemEditSignMode(self.rhs.sign)),
        ]
    }

    fn object_id(&self) -> i32 {
        ITEM_COMPARE_TRIGGER
    }

    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != ITEM_COMPARE_TRIGGER {
            return None;
        }

        let lhs = CompareOperand {
            operand_item: Item::from_id_type(
                get_property!(obj, INPUT_ITEM_1 => Item => i16),
                get_property!(obj, FIRST_ITEM_TYPE => ItemType => ItemType),
            ),
            modifier: get_property!(obj, MODIFIER => Float => f32),
            mod_op: get_property!(obj, LEFT_OPERATOR => ItemEditOperator => Op),
            rounding: get_property!(obj, LEFT_ROUND_MODE => ItemEditRoundMode => RoundMode),
            sign: get_property!(obj, LEFT_SIGN_MODE => ItemEditSignMode => SignMode),
        };

        let rhs = CompareOperand {
            operand_item: Item::from_id_type(
                get_property!(obj, INPUT_ITEM_2 => Item => i16),
                get_property!(obj, SECOND_ITEM_TYPE => ItemType => ItemType),
            ),
            modifier: get_property!(obj, SECOND_MODIFIER => Float => f32),
            mod_op: get_property!(obj, RIGHT_OPERATOR => ItemEditOperator => Op),
            rounding: get_property!(obj, RIGHT_ROUND_MODE => ItemEditRoundMode => RoundMode),
            sign: get_property!(obj, RIGHT_SIGN_MODE => ItemEditSignMode => SignMode),
        };

        let true_id = get_property!(obj, TARGET_ITEM => Group => i16);
        let false_id = get_property!(obj, TARGET_ITEM_2 => Group => i16);

        let compare_op = get_property!(obj, COMPARE_OPERATOR => ItemCompareOperator => CompareOp);
        let tolerance = get_property!(obj, TOLERANCE => Float => f32);

        Some(Self {
            true_id,
            false_id,
            lhs,
            rhs,
            compare_op,
            tolerance,
        })
    }
}

impl ItemCompareTrigger {
    /// Returns the group that is to be activated when this trigger is called. The two required parameters are the values of the left- and right-hand side items respectively at the instant that this trigger is called.
    ///
    /// Note: DO NOT call `.eval_operand()` on the trigger's operands (`lhs`, `rhs`). This function requires the *raw* values of each item that is used.
    ///
    /// This implementation was ripped directly from the source code of GD version 2.2081.
    pub fn eval_self(&self, val1: f64, val2: f64) -> i16 {
        let lhs_value = self.lhs.eval_operand(val1);
        let rhs_value = self.rhs.eval_operand(val2);
        let tolerance = round_3dp(self.tolerance as f64);
        let comparison_result = match self.compare_op {
            CompareOp::Equals => (lhs_value - rhs_value).abs() <= tolerance,
            CompareOp::Greater => rhs_value < tolerance + lhs_value,
            CompareOp::GreaterOrEquals => rhs_value <= tolerance + lhs_value,
            CompareOp::Less => rhs_value > lhs_value - tolerance,
            CompareOp::LessOrEquals => rhs_value >= lhs_value - tolerance,
            CompareOp::NotEquals => tolerance < (lhs_value - rhs_value).abs(),
        };
        if comparison_result {
            self.true_id
        } else {
            self.false_id
        }
    }
}

object_descriptor!(
    /// Enables the value of items to persist across attempts.
    PersistentItemTrigger: PERSISTENT_ITEM_SETUP_TRIGGER => {
        /// Target item ID
        item_id: i16 => Group TARGET_ITEM,
        /// Targets a timer with the corresponding ID if enabled
        timer: bool => Bool TIMER,
        /// make this item persistent?
        persistent: bool => Bool SET_PERSISTENT_ITEM,
        /// Target all persistent items?
        target_all: bool => Bool TARGET_ALL_PERSISTENT_ITEMS,
        /// Reset item(s) to 0?
        reset: bool => Bool RESET_ITEM_TO_0
    }
);

// spawners

object_descriptor!(
    /// Randomly picks between triggering two groups.
    ///
    /// This trigger uses [`crate::core::rand::check_seed_random`] to determine the group to trigger. The first target group's chance of being spawned is determined by the `chance` parameter.
    /// If the chance is 42%, then the first target group has a 42% chance of being spawned. The second target group has a `1 - chance`, or 58% chance in this example of being toggled.
    ///
    /// If it is desirable not to activate a group, use 0 as the ID. This trigger will not activate any group ID 0.
    RandomTrigger: RANDOM_TRIGGER => {
        /// Float in the range [0.0, 1.0] to spawn the first target group
        chance: f32 => Float DURATION_GROUP_TRIGGER_CHANCE,
        /// Has a `chance` chance to be spawned
        target_group1: i16 => Group TARGET_ITEM,
        /// Has a `1 - chance` chance to be spawned
        target_group2: i16 => Group TARGET_ITEM_2
    }
);

object_descriptor!(
    /// Spawns a group with some options.
    ///
    /// Spawnable triggers are spawned in order on the same frame based on X position. If "spawn ordered" is used, triggers are activated at different moments in time based on their x-position. See [`crate::cclocallevels::consts::SPAWN_ORDER`].
    /// * If X position is the same, it uses the order of triggers placed, where older triggers are activated first.
    /// * The X position difference must be >= 1 units.
    SpawnTrigger: SPAWN_TRIGGER => {
        /// Spawns this group
        spawn_id: i16 => Group TARGET_ITEM,
        /// Delay between beign triggered and spawning the group
        delay: f32 => Float SPAWN_DELAY,
        /// Random variation on delay
        delay_variation: f32 => Float SPAWN_DELAY_VARIATION,
        /// Resets the remapping of group IDs
        reset_remap: bool => Bool RESET_REMAP,
        /// Spawns constituents of group in the order of x-position
        spawn_ordered: bool => Bool SPAWN_ORDERED,
        /// Prevents the trigger's resulting spawns from being rendered in editor preview
        preview_disable: bool => Bool DISABLE_PREVIEW,
        /// List of ID remaps: (old, new). When a group is triggered with remaps, it will use new IDs
        spawn_remaps: Vec<(i32, i32)> => IntPairList SPAWN_ID_REMAPS
    }
);

object_descriptor!(
    /// Activates a group on player death
    OnDeathTrigger: ON_DEATH_TRIGGER => {
        /// Spawns this group
        target_group: i16 => Group TARGET_ITEM,
        /// Activate this group instead of toggling it off
        activate_group: bool => Bool ACTIVATE_GROUP
    }
);

/// Spawns a group of particles at another group's location. I rate this trigger 7/10
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct ParticleSpawnTrigger {
    /// (x, y) tuple for offsets from their original spawn location.
    ///   Note: all particle objects spawn in the same position, regardless of their offsets within their group.
    pub position_offsets: Option<(i32, i32)>,
    /// (x, y) tuple for range of possible random positional variation.
    pub position_variation: Option<(i32, i32)>,
    /// (rotation, variation) tuple that describes the rotation of the particles + random offset range
    pub rotation_config: Option<(i32, i32)>,
    /// (scale, variation) tuple that describes the scale of the particles + random offset range
    pub scale_config: Option<(f32, f32)>,
    /// Makes all of the particles in the group be rotated in the same direction.
    pub match_rotation: bool,
    /// Group that contains the particle objects
    pub particle_group: i16,
    /// Group at which the particles will be spawned
    pub position_group: i16,
}

impl ObjectProperties for ParticleSpawnTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![
            (TARGET_ITEM, GDValue::Group(self.particle_group)),
            (TARGET_ITEM_2, GDValue::Group(self.position_group)),
            (
                MATCH_ROTATION_OF_SPAWNED_PARTICLES,
                GDValue::Bool(self.match_rotation),
            ),
        ];

        if let Some((x, y)) = self.position_offsets {
            properties.push((X_OFFSET_OF_SPAWNED_PARTICLES, GDValue::Int(x)));
            properties.push((Y_OFFSET_OF_SPAWNED_PARTICLES, GDValue::Int(y)));
        }

        if let Some((x, y)) = self.position_variation {
            properties.push((X_OFFSET_VARIATION_OF_SPAWNED_PARTICLES, GDValue::Int(x)));
            properties.push((Y_OFFSET_VARIATION_OF_SPAWNED_PARTICLES, GDValue::Int(y)));
        }

        if let Some((rot, var)) = self.rotation_config {
            properties.push((ROTATION_OF_SPAWNED_PARTICLES, GDValue::Int(rot)));
            properties.push((ROTATION_VARIATION_OF_SPAWNED_PARTICLES, GDValue::Int(var)));
        }

        if let Some((scale, var)) = self.scale_config {
            properties.push((SCALE_OF_SPAWNED_PARTICLES, GDValue::Float(scale)));
            properties.push((SCALE_VARIATION_OF_SPAWNED_PARTICLES, GDValue::Float(var)));
        }
        properties
    }
    fn object_id(&self) -> i32 {
        SPAWN_PARTICLE_TRIGGER
    }

    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != SPAWN_PARTICLE_TRIGGER {
            return None;
        }

        // each optional pair is `Some` if either half of it is present.
        let int_pair = |a: u16, b: u16| -> Option<(i32, i32)> {
            (obj.has_property(a) || obj.has_property(b)).then(|| {
                (
                    get_property!(obj, a => Int => i32),
                    get_property!(obj, b => Int => i32),
                )
            })
        };

        let scale_config = (obj.has_property(SCALE_OF_SPAWNED_PARTICLES)
            || obj.has_property(SCALE_VARIATION_OF_SPAWNED_PARTICLES))
        .then(|| {
            (
                get_property!(obj, SCALE_OF_SPAWNED_PARTICLES => Float => f32),
                get_property!(obj, SCALE_VARIATION_OF_SPAWNED_PARTICLES => Float => f32),
            )
        });

        Some(Self {
            position_offsets: int_pair(
                X_OFFSET_OF_SPAWNED_PARTICLES,
                Y_OFFSET_OF_SPAWNED_PARTICLES,
            ),
            position_variation: int_pair(
                X_OFFSET_VARIATION_OF_SPAWNED_PARTICLES,
                Y_OFFSET_VARIATION_OF_SPAWNED_PARTICLES,
            ),
            rotation_config: int_pair(
                ROTATION_OF_SPAWNED_PARTICLES,
                ROTATION_VARIATION_OF_SPAWNED_PARTICLES,
            ),
            scale_config,
            match_rotation: get_flag(obj, MATCH_ROTATION_OF_SPAWNED_PARTICLES),
            particle_group: get_property!(obj, TARGET_ITEM => Group => i16),
            position_group: get_property!(obj, TARGET_ITEM_2 => Group => i16),
        })
    }
}

// collision blocks

object_descriptor!(
    /// Collision block object
    CollisionBlock: COLLISION_BLOCK => {
        /// Collision block ID
        id: i16 => Item INPUT_ITEM_1,
        /// Whether this block registers collisions with other collision blocks
        dynamic: bool => Bool DYNAMIC_BLOCK
    }
);

object_descriptor!(
    /// Block that detects player input while the player is inside
    ToggleBlock: PLAYER_TOUCH_TOGGLE_BLOCK => {
        /// Group to activate/deactivate
        target_group: i16 => Group TARGET_ITEM,
        /// Activate/spawn group instead of deactivating
        activate_group: bool => Bool ACTIVATE_GROUP,
        /// Disable buffer clicking to activate this block
        claim_touch: bool => Bool CLAIM_TOUCH,
        /// Allows multiple activations
        multi_activate: bool => Bool MULTI_ACTIVATE,
        /// Spawn only without toggling
        spawn_only: bool => Bool SPAWN_ONLY
    }
);

object_descriptor!(
    /// Block that changes state based on whether the player is inside it or not.
    StateBlock: COLLISION_STATE_BLOCK => {
        /// Group that is activated when the player enters this block's hitbox
        state_on: i16 => Group TARGET_ITEM,
        /// Group that is activated when the player exits this block's hitbox
        state_off: i16 => Group TARGET_ITEM_2
    }
);

object_descriptor!(
    /// Triggers a group when it detects a collision between two collision blocks or optionally players.
    ///
    /// **Note**: At least one of the collider blocks must be dynamic for this collision to register.
    CollisionTrigger: COLLISION_TRIGGER => {
        /// ID of first collision block
        collider1: i16 => Item INPUT_ITEM_1,
        /// ID of second collision block
        collider2: i16 => Item INPUT_ITEM_2,
        /// ID of group that is activated when the two colliders collide
        target_id: i16 => Group TARGET_ITEM,
        /// Whether to check for collision with player 1 instead of collider 1
        collide_player1: bool => Bool CONTROLLING_PLAYER_1,
        /// Whether to check for collision with player 2 instead of collider 1.
        ///   Does not override collision checking with player 1 if `collide_player1` is also true.
        collide_player2: bool => Bool CONTROLLING_PLAYER_2,
        /// Whether to check for collision between the two players instead of two collision blocks
        collide_both_players: bool => Bool CONTROLLING_TARGET_PLAYER,
        /// whether this trigger will activate or deactivate the target group
        activate_group: bool => Bool ACTIVATE_GROUP,
        /// activates group when the two colliders' hitboxes stop overlapping after collision
        ///   instead of when they start colliding.
        on_trigger_exit: bool => Bool TRIGGER_ON_EXIT
    }
);

object_descriptor!(
    /// Instant collision trigger
    ///
    /// Checks for the collision between two colliders at one instant.
    /// This trigger must be called to detect collision
    InstantCollTrigger: INSTANT_COLLISION_TRIGGER => {
        /// ID of first collision block
        collider1: i16 => Item INPUT_ITEM_1,
        /// ID of second collision block
        collider2: i16 => Item INPUT_ITEM_2,
        /// ID of group that is activated if the two colliders are currently colliding
        true_id: i16 => Group TARGET_ITEM,
        /// ID of group that is activated if the two colliders are not currently colliding
        false_id: i16 => Group TARGET_ITEM_2,
        /// Whether to check for collision with player 1 instead of collider 1
        collide_player1: bool => Bool CONTROLLING_PLAYER_1,
        /// Whether to check for collision with player 2 instead of collider 1.
        ///   Does not override collision checking with player 1 if `collide_player1` is also true.
        collide_player2: bool => Bool CONTROLLING_PLAYER_2,
        /// Whether to check for collision between the two players instead of two collision blocks
        collide_both_players: bool => Bool CONTROLLING_TARGET_PLAYER
    }
);

impl InstantCollTrigger {
    /// Creates a new instance of this object from two collision block IDs
    pub fn two_colliders(
        collider1_id: i16,
        collider2_id: i16,
        true_id: i16,
        false_id: i16,
    ) -> Self {
        Self {
            collider1: collider1_id,
            collider2: collider2_id,
            collide_player1: false,
            collide_player2: false,
            collide_both_players: false,
            true_id,
            false_id,
        }
    }
}

// time triggers

object_descriptor!(
    /// Time trigger
    TimeTrigger: TIME_TRIGGER => {
        /// Starting time of target timer that will be set on activation of the trigger
        start_time: f32 => Float START_TIME,
        /// Time at which to call the target group
        stop_time: f32 => Float TARGET_TIME,
        /// Whether or not to pause the timer once it reaches the stop time
        pause_when_reached: bool => Bool PAUSE_AT_TARGET_TIME,
        /// Time multiplier for this timer
        time_mod: f32 => Float TIME_VALUE_MULTIPLER,
        /// Target timer ID
        timer_id: i16 => Item INPUT_ITEM_1,
        /// Group that is activated when the timer reaches the target value
        target_group: i16 => Group TARGET_ITEM,
        /// Toggles ignoring global timewarp
        ignore_timewarp: bool => Bool IGNORE_TIMEWARP,
        /// Starts this timer paused, which allows a time control trigger to un-pause it
        start_paused: bool => Bool START_PAUSED_TIMER,
        /// Only starts the timer if any of these are met:
        ///
        /// 1. Target timer is at 0.00
        /// 2. The `start_paused` option is on
        /// 3. The timer is not currently counting
        dont_override: bool => Bool DONT_OVERRIDE
    }
);

object_descriptor!(
    /// Time control trigger
    TimeControlTrigger: TIME_CONTROL_TRIGGER => {
        /// Timer ID
        id: i16 => Item INPUT_ITEM_1,
        /// If enabled, stops the timer; otherwise, starts the timer.
        stop: bool => Bool STOP_TIME_COUNTER
    }
);

object_descriptor!(
    /// Triggers a group when a given timer reaches a specific time.
    TimeEventTrigger: TIME_EVENT_TRIGGER => {
        /// Timer ID
        id: i16 => Item INPUT_ITEM_1,
        /// Group that is triggered
        target_group: i16 => Group TARGET_ITEM,
        /// At what time the timer should be to activate objects in `target_group`.
        target_time: f32 => Float TARGET_TIME,
        /// Whether this event should be triggerable multiple times
        multi_activate: bool => Bool MULTIACTIVATABLE_TIME_EVENT
    }
);

// camera triggers

/// Zooms the camera
#[derive(Debug, Clone, PartialEq)]
pub struct CameraZoomTrigger {
    /// How far to zoom the camera. Values above 1 zoom in, values below 1 zoom out. This value must be positive.
    pub zoom: f32,
    /// Time to zoom
    pub time: f32,
    /// Zoom easing
    pub easing: Easing,
}

impl ObjectProperties for CameraZoomTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![
            (DURATION_GROUP_TRIGGER_CHANCE, GDValue::Float(self.time)),
            (CAMERA_ZOOM, GDValue::Float(self.zoom)),
        ];

        add_easing(&mut properties, self.easing);
        properties
    }
    fn object_id(&self) -> i32 {
        ZOOM_CAMERA_TRIGGER
    }
    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != ZOOM_CAMERA_TRIGGER {
            return None;
        }

        let mut easing = Easing::default();

        let time = get_property!(obj, DURATION_GROUP_TRIGGER_CHANCE => Float => f32);
        let zoom = get_property!(obj, CAMERA_ZOOM => Float => f32);

        if let Some(GDValue::Easing(e)) = obj.get_property(MOVE_EASING) {
            easing.easing = e;
        }
        if let Some(GDValue::Float(rate)) = obj.get_property(EASING_RATE) {
            easing.easing_rate = rate;
        }

        Some(Self { time, zoom, easing })
    }
}

object_descriptor!(
    /// Visual guide for the camera in the editor
    CameraGuide: CAMERA_GUIDE => {
        /// Zoom of camera guide
        zoom: f32 => Float CAMERA_ZOOM,
        /// Center offset from this object in x axis
        offset_x: f32 => Float MOVE_UNITS_X,
        /// Center offset from this object in y axis
        offset_y: f32 => Float MOVE_UNITS_Y,
        /// Opacity of guidelines
        opacity: f32 => Float CAMERA_GUIDE_PREVIEW_OPACITY
    }
);

object_descriptor!(
    /// Makes a group of objets follow another group
    FollowTrigger: FOLLOW_TRIGGER => {
        /// Multiplier for x-axis movement of follow group
        x_mod: f32 => Float XAXIS_FOLLOW_MOD,
        /// Multiplier for y-axis movement of follow group
        y_mod: f32 => Float YAXIS_FOLLOW_MOD,
        /// Time that the follow group is followed for. -1.0 = infinite.
        follow_time: f32 => Float DURATION_GROUP_TRIGGER_CHANCE,
        /// Group that is following
        target_group: i16 => Group TARGET_ITEM,
        /// Group that is being followed
        follow_group: i16 => Group TARGET_ITEM_2
    }
);

object_descriptor!(
    /// Sets animation modes for objects with animations such as (but not limited to) bats and spikeballs.
    AnimateTrigger: ANIMATE_TRIGGER => {
        /// Objects to animate
        target_group: i16 => Group TARGET_ITEM,
        /// When parsed with [`Self::from_object`], this ID will be cast to [`Anim::Other`]
        animation: Anim => to_i32 ANIMATION_ID
    }
);

object_descriptor!(
    /// Actiavtes/deactivates a group when an item reaches a specific count. The condition for doing so is checked every tick.
    CountTrigger: COUNT_TRIGGER => {
        /// Checks this item
        item_id: i16 => Item INPUT_ITEM_1,
        /// Target group to activate
        target_id: i16 => Group TARGET_ITEM,
        /// Target count of item at `item_id`
        target_count: i32 => Int TARGET_COUNT,
        /// Whether or not to activate the target group
        activate_group: bool => Bool ACTIVATE_GROUP,
        /// Whether or not this trigger is multi-activatable
        multi_activate: bool => Bool MULTI_ACTIVATE
    }
);

object_descriptor!(
    AdvancedRandomTrigger: ADVANCED_RANDOM_TRIGGER => {
        /// List of tuples: (target group, chance to trigger this group).
        ///
        /// Chances are considered relative to each other, meaning that they are not
        /// precentage-based. Two groups with the same relative chance will have the same
        /// (50-50) chance to be triggered
        probabilities: Vec<(i32, i32)> => IntPairList RANDOM_PROBABILITIES_LIST
    }
);

impl AdvancedRandomTrigger {
    /// Returns what group will be called when this trigger is spawned, given a seed.
    ///
    /// This function uses [`check_seed_advanced_random`] internally.
    pub fn determine_spawn_from_seed(&self, seed: u64) -> Option<i32> {
        check_seed_advanced_random(seed, &self.probabilities)
    }
}

object_descriptor!(
    /// UI config trigger
    UIConfigTrigger: UI_TRIGGER => {
        /// the UI objects
        target_group: i16 => Group TARGET_ITEM,
        /// Group with a single object that is a reference for the center of the camera.
        ui_reference_obj: i16 => Group TARGET_ITEM_2,
        /// Reference position for the element on the X-axis. To ensure that this object serializes correctly, only use one of these variants: `XAuto`, `XCenter`, `Left`, `Right`
        x_reference: UIReferencePos => UIReferencePos X_REFERENCE_POSITION,
        /// Reference position for the element on the Y-axis. To ensure that this object serializes correctly, only use one of these variants: `YAuto`, `YCenter`, `Bottom`, `Top`
        y_reference: UIReferencePos => UIReferencePos Y_REFERENCE_POSITION,
        /// Whether or not the x-axis position scales with aspect ratio
        x_ref_relative: bool => Bool X_REFERENCE_IS_RELATIVE,
        /// Whether or not the y-axis position scales with aspect ratio
        y_ref_relative: bool => Bool Y_REFERENCE_IS_RELATIVE
    }
);

#[derive(Debug, Clone, PartialEq)]
/// Rotates a group of objects.
pub struct RotateTrigger {
    /// How long the rotation should take in total
    pub move_time: f32,
    /// How to rotate the objects. See [`RotationMode`]
    pub rotation_mode: RotationMode,
    /// Update location of aim group every tick
    pub dynamic_mode: bool,
    /// Prevent target object from rotating around its center
    pub lock_object_rotation: bool,
    /// Easing mode for rotation.
    pub easing: Easing,
    /// Group to rotate.
    pub target_group: i16,
    /// Group to rotate around. The rotation will not work if this group has no objects in it. Leave as 0 to rotate around the target group's center instead.
    pub center_group_id: i16,
    /// Restricts the rotation in a box where the left, bottom, right, and top edges respectively are the first, second, third and fourth group's position.
    /// The four fields in the tuple correspond to `MinX`, `MinY`, `MaxX`, `MaxY` in the rotation trigger in that order.
    /// If this field is specified, the target group will stop rotating once their center's position exceeds the position of `MaxX` or `MaxY` group and inversely for `MinX` and `MinY`.   
    pub bounding_box: Option<(i16, i16, i16, i16)>,
}

impl ObjectProperties for RotateTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![
            (
                DURATION_GROUP_TRIGGER_CHANCE,
                GDValue::Float(self.move_time),
            ),
            (DYNAMIC_MOVE, GDValue::Bool(self.dynamic_mode)),
            (
                LOCK_OBJECT_ROTATION,
                GDValue::Bool(self.lock_object_rotation),
            ),
            (TARGET_ITEM, GDValue::Group(self.target_group)),
            (TARGET_ITEM_2, GDValue::Group(self.center_group_id)),
        ];

        match &self.rotation_mode {
            RotationMode::Aim(cfg) => {
                properties.extend_from_slice(&[
                    (TARGET_MOVE_MODE, GDValue::Bool(true)),
                    (ROTATION_TARGET_ID, GDValue::Group(cfg.aim_target)),
                    (ROTATION_OFFSET, GDValue::Float(cfg.rot_offset)),
                ]);

                if let Some(player) = cfg.player_target {
                    properties.push(match player {
                        RotationPlayerTarget::Player1 => {
                            (CONTROLLING_PLAYER_1, GDValue::Bool(true))
                        }
                        RotationPlayerTarget::Player2 => {
                            (CONTROLLING_PLAYER_2, GDValue::Bool(true))
                        }
                    });
                }
            }
            RotationMode::Follow(cfg) => {
                properties.extend_from_slice(&[
                    (DIRECTIONAL_MOVE_MODE, GDValue::Bool(true)),
                    (ROTATION_TARGET_ID, GDValue::Group(cfg.aim_target)),
                    (ROTATION_OFFSET, GDValue::Float(cfg.rot_offset)),
                ]);

                if let Some(player) = cfg.player_target {
                    properties.push(match player {
                        RotationPlayerTarget::Player1 => {
                            (CONTROLLING_PLAYER_1, GDValue::Bool(true))
                        }
                        RotationPlayerTarget::Player2 => {
                            (CONTROLLING_PLAYER_2, GDValue::Bool(true))
                        }
                    });
                }
            }
            RotationMode::Default(cfg) => {
                properties.extend_from_slice(&[
                    (ROTATE_DEGREES, GDValue::Float(cfg.degrees)),
                    (ROTATE_X360, GDValue::Int(cfg.x360)),
                ]);
            }
        }

        add_easing(&mut properties, self.easing);
        if let Some((min_x, min_y, max_x, max_y)) = self.bounding_box {
            properties.extend_from_slice(&[
                (MINX_ID, GDValue::Group(min_x)),
                (MINY_ID, GDValue::Group(min_y)),
                (MAXX_ID, GDValue::Group(max_x)),
                (MAXY_ID, GDValue::Group(max_y)),
            ]);
        }

        properties
    }

    fn object_id(&self) -> i32 {
        ROTATE_TRIGGER
    }

    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != ROTATE_TRIGGER {
            return None;
        }

        let read_aim = || RotationAim {
            aim_target: get_int_like(obj, ROTATION_TARGET_ID).unwrap_or(0) as i16,
            rot_offset: get_property!(obj, ROTATION_OFFSET => Float => f32),
            player_target: if get_flag(obj, CONTROLLING_PLAYER_1) {
                Some(RotationPlayerTarget::Player1)
            } else if get_flag(obj, CONTROLLING_PLAYER_2) {
                Some(RotationPlayerTarget::Player2)
            } else {
                None
            },
        };

        let rotation_mode = if get_flag(obj, TARGET_MOVE_MODE) {
            RotationMode::Aim(read_aim())
        } else if get_flag(obj, DIRECTIONAL_MOVE_MODE) {
            RotationMode::Follow(read_aim())
        } else {
            RotationMode::Default(RotationNormal {
                degrees: get_property!(obj, ROTATE_DEGREES => Float => f32),
                x360: get_property!(obj, ROTATE_X360 => Int => i32),
            })
        };

        // the bounding box is `Some` if any of its four groups are present.
        let bounding_box = [MINX_ID, MINY_ID, MAXX_ID, MAXY_ID]
            .iter()
            .any(|p| obj.has_property(*p))
            .then(|| {
                (
                    get_property!(obj, MINX_ID => Group => i16),
                    get_property!(obj, MINY_ID => Group => i16),
                    get_property!(obj, MAXX_ID => Group => i16),
                    get_property!(obj, MAXY_ID => Group => i16),
                )
            });

        Some(Self {
            move_time: get_property!(obj, DURATION_GROUP_TRIGGER_CHANCE => Float => f32),
            rotation_mode,
            dynamic_mode: get_flag(obj, DYNAMIC_MOVE),
            lock_object_rotation: get_flag(obj, LOCK_OBJECT_ROTATION),
            easing: Easing::from_object(obj),
            target_group: get_property!(obj, TARGET_ITEM => Group => i16),
            center_group_id: get_property!(obj, TARGET_ITEM_2 => Group => i16),
            bounding_box,
        })
    }
}

// util fn to add easing to properties if it is specified
fn add_easing(properties: &mut Vec<(u16, GDValue)>, easing: Easing) {
    properties.extend_from_slice(&[
        (MOVE_EASING, GDValue::Easing(easing.easing)),
        (EASING_RATE, GDValue::Float(easing.easing_rate)),
    ]);
}

#[derive(Debug, Clone, PartialEq)]
/// Changes object size
pub struct ScaleTrigger {
    /// Parameters for scaling itself. See [`ScaleConfig`]
    pub scale_config: ScaleConfig,
    /// Easing for scaling motion. See [`Easing`]
    pub easing: Easing,
    /// Center of group that is being scaled. Leave as 0 for the target group's center
    pub center_group_id: i16,
    /// Objects to scale
    pub target_group: i16,
    /// How long the scaling will take in seconds
    pub duration: f32,
}

impl ObjectProperties for ScaleTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![
            (NEW_X_SCALE, GDValue::Float(self.scale_config.x_scale)),
            (NEW_Y_SCALE, GDValue::Float(self.scale_config.y_scale)),
            (
                DIV_BY_VALUE_X,
                GDValue::Bool(self.scale_config.div_by_value_x),
            ),
            (
                DIV_BY_VALUE_Y,
                GDValue::Bool(self.scale_config.div_by_value_y),
            ),
            (TARGET_ITEM, GDValue::Group(self.target_group)),
            (TARGET_ITEM_2, GDValue::Group(self.center_group_id)),
            (DURATION_GROUP_TRIGGER_CHANCE, GDValue::Float(self.duration)),
            (ONLY_MOVE, GDValue::Bool(self.scale_config.only_move)),
            (
                RELATIVE_SCALE,
                GDValue::Bool(self.scale_config.relative_scale),
            ),
            (
                RELATIVE_ROTATION,
                GDValue::Bool(self.scale_config.relative_rotation),
            ),
        ];

        add_easing(&mut properties, self.easing);
        properties
    }

    fn object_id(&self) -> i32 {
        SCALE_TRIGGER
    }

    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != SCALE_TRIGGER {
            return None;
        }

        let x_scale = get_property!(obj, NEW_X_SCALE => Float => f32);
        let y_scale = get_property!(obj, NEW_Y_SCALE => Float => f32);
        let div_by_value_x = get_property!(obj, DIV_BY_VALUE_X => Bool => bool);
        let div_by_value_y = get_property!(obj, DIV_BY_VALUE_Y => Bool => bool);
        let target_group = get_property!(obj, TARGET_ITEM => Group => i16);
        let center_group_id = get_property!(obj, TARGET_ITEM_2 => Group => i16);
        let duration = get_property!(obj, DURATION_GROUP_TRIGGER_CHANCE => Float => f32);
        let only_move = get_property!(obj, ONLY_MOVE => Bool => bool);
        let relative_scale = get_property!(obj, RELATIVE_SCALE => Bool => bool);
        let relative_rotation = get_property!(obj, RELATIVE_ROTATION => Bool => bool);

        let mut easing = Easing::default();

        if let Some(GDValue::Easing(e)) = obj.get_property(MOVE_EASING) {
            easing.easing = e;
        }
        if let Some(GDValue::Float(rate)) = obj.get_property(EASING_RATE) {
            easing.easing_rate = rate;
        }

        Some(Self {
            scale_config: ScaleConfig {
                x_scale,
                y_scale,
                div_by_value_x,
                div_by_value_y,
                only_move,
                relative_scale,
                relative_rotation,
            },
            easing,
            center_group_id,
            target_group,
            duration,
        })
    }
}

object_descriptor!(
    /// Makes an object follow the player on the y-axis
    FollowPlayerYTrigger: FOLLOW_PLAYER_Y_TRIGGER => {
        /// Follow speed in the range \[0.0, 1.0]; 1.0 = instantaneously snaps to player y-pos
        speed: f32 => Float FOLLOW_SPEED,
        /// Delay of the following group
        delay: f32 => Float FOLLOW_DELAY,
        /// Y offset of the following group
        offset: i32 => Int FOLLOW_OFFSET,
        /// Speed limit of the following group
        max_speed: f32 => Float MAX_FOLLOW_SPEED,
        /// How long the group will follow the player
        move_time: f32 => Float DURATION_GROUP_TRIGGER_CHANCE,
        /// The group that is following the player's y-pos
        target_group: i16 => Group TARGET_ITEM
    }
);

/// Moves the middleground.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MiddleGroundConfigTrigger {
    /// Where to move it relative to its normal position
    pub offset_y: f32,
    /// Easing for moving the middleground
    pub easing: Easing,
}

impl ObjectProperties for MiddleGroundConfigTrigger {
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![(MOVE_UNITS_Y, GDValue::Float(self.offset_y))];
        add_easing(&mut properties, self.easing);
        properties
    }
    fn object_id(&self) -> i32 {
        EDIT_MIDDLEGROUND_TRIGGER
    }
    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != EDIT_MIDDLEGROUND_TRIGGER {
            return None;
        }

        Some(Self {
            offset_y: get_property!(obj, MOVE_UNITS_Y => Float => f32),
            easing: Easing::from_object(obj),
        })
    }
}

object_descriptor!(
    /// Event config trigger
    EventTrigger: EVENT_TRIGGER => {
        /// Group to target
        target_group: i16 => Group TARGET_ITEM,
        /// Events that will activate this trigger. Only one has to be present to meet the condition for activation.
        events: Vec<Event> => Events EVENT_LISTENERS,
        /// Activates group only if the player interacts with certain objects. For example, landing on an object with a specific material ID will activate the group if this ID is set to its material ID.
        /// If this ID is set, blocks with other material IDs will not cause the group to activate
        extra_id: i16 => Group EVENT_EXTRA_ID,
        /// Applies to a specific player. See [`ExtraID2`]
        extra_id2: ExtraID2 => ExtraID2 EVENT_EXTRA_ID_2
    }
);

object_descriptor!(
    /// Changes the middle ground
    MiddleGroundTrigger: CHANGE_MIDDLEGROUND_TRIGGER => {
        /// Change to this middleground
        middleground: MiddleGround => to_i32 NEW_BACK_MIDDLE_GROUND
    }
);

object_descriptor!(
    /// Toggles a group of objects when the player clicks.
    TouchTrigger: TOUCH_TRIGGER => {
        /// Group that is activated when the trigger registers a click
        target_group: i16 => Group TARGET_ITEM,
        /// Toggles target group on holding and releasing instead of clicking
        hold_mode: bool => Bool TOUCH_HOLD_MODE,
        /// Blocks 2nd player's clicks. Deprecated in favour of [`OptionalPlayerTarget::Player1`]
        dual_mode: bool => Bool TOUCH_DUAL_MODE,
        /// Toggles a specific activation mode. See [`TouchToggle`]
        toggle: TouchToggle => TouchToggle TOUCH_TOGGLE_ONOFF,
        /// Only registers clicks from one player. See [`OptionalPlayerTarget`]
        target_player: OptionalPlayerTarget => PlayerTarget TOUCH_PLAYER_ONLY
    }
);

object_descriptor!(
    /// Stops an area effect
    AreaStopTrigger: AREA_STOP_TRIGGER => {
        effect_id: i16 => Group TARGET_ITEM
    }
);

object_descriptor!(
    /// Visual guide for keeping objects synced with the beat of the song.
    BPMGuide: BPM_TRIGGER => {
        /// Beats per minute
        bpm: i32 => Int BEATS_PER_MINUTE,
        /// Beats per bar
        bpb: i32 => Int BEATS_PER_BAR,
        /// How many seconds forward to show the guide
        duration: f32 => Float DURATION_GROUP_TRIGGER_CHANCE,
        /// Speed at which to show the bpm guide
        speed: BPMSpeed => BPMSpeed BPM_GUIDE_SPEED,
        /// Disables the guide
        disabled: bool => Bool BPM_GUIDE_DISABLED
    }
);

object_descriptor!(
    /// Rotates the gameplay direction
    RotateGameplayTrigger: GAMEPLAY_ROTATION_TRIGGER => {
        /// Enables the `override_velocity` and `velocity_modifier` paramaters.
        edit_velocity: bool => Bool EDIT_VELOCITY,
        /// Sets the velocity of the player instead of multipling the player's current velocity. Uses `velocity_modifier` for each respective axis of motion.
        override_velocity: bool => Bool OVERRIDE_VELOCITY,
        /// Modifier of velocity. Applied to the player when the trigger is activated
        velocity_modifier_x: f32 => Float X_VELOCITY_MODIFIER,
        /// Modifier of velocity. Applied to the player when the trigger is activated
        velocity_modifier_y: f32 => Float Y_VELOCITY_MODIFIER,
        /// Change to a different gameplay channel when the trigger is activated. Enables `channel_only` and `target_channel`.
        change_channel: bool => Bool CHANGE_CHANNEL,
        /// Change to the channel without rotating gameplay
        channel_only: bool => Bool CHANNEL_ONLY,
        /// Channel to change to
        target_channel: i32 => Int ROTATE_GAMEPLAY_TARGET_CHANNEL,
        /// Don't slide (???)
        dont_slide: bool => Bool DONT_SLIDE,
        /// Instantly rotates the camera to reflect gameplay rotation
        instant_offset: bool => Bool INSTANT_OFFSET
    }
);

object_descriptor!(
    /// The poor man's ItemEditTrigger.
    PickupTrigger: PICKUP_TRIGGER => {
        /// Item to modify
        item_id: i16 => Item INPUT_ITEM_1,
        count: i32 => Int TARGET_COUNT,
        /// What the item's value is multiplied/divided by when using one of those modes in the trigger
        modifier: f32 => Float PICKUP_MODIFIER,
        /// Which operation to do
        mode: PickupTriggerMode => as_i32 PICKUP_COUNT_MODE,
        /// Set the item's value to the count directly.
        override_value: bool => Bool PICKUP_OVERRIDE_VALUE,
    }
);

object_descriptor!(
    /// Activates/deactivates objects in the target group if the comparison between the item's value and the target count is true at the time this trigger is called.
    InstantCountTrigger: INSTANT_COUNT_TRIGGER => {
        item_id: i16 => Item INPUT_ITEM_1,
        target_group: i16 => Group TARGET_ITEM,
        target_count: i32 => Int TARGET_COUNT,
        /// Spawns objects in the group instead of deactivating them
        activate_group: bool => Bool ACTIVATE_GROUP,
        /// Which operator to use for the comparison condition. See [`InstantCountComparison`]. Example: using `Smaller` activates the group when the item's value becomes smaller than the target count.
        comparison: InstantCountComparison => as_i32 PICKUP_COUNT_MODE
    }
);

/// Teleports the player somewhere far, far away.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TeleportTrigger {
    // this one is pretty self-explanatory
    /// @nodoc
    pub teleport_config: TeleportConfig,
}

impl ObjectProperties for TeleportTrigger {
    fn object_id(&self) -> i32 {
        TELEPORT_TRIGGER
    }
    fn serialise(&self) -> Vec<(u16, GDValue)> {
        self.teleport_config.to_properties()
    }

    fn from_object(obj: &GDObject) -> Option<Self>
    where
        Self: Sized,
    {
        if obj.id != TELEPORT_TRIGGER {
            return None;
        }

        Some(Self {
            teleport_config: TeleportConfig::from_object(obj),
        })
    }
}

object_descriptor!(
    /// Spawns groups in some sequence each time it is activated.
    SequenceTrigger: SEQUENCE_TRIGGER => {
        /// Sequence of groups that will be spawned - `(group ID, spawn count)`. The sequence is iterated through once every time this trigger is activated. The sequence `g2 x3, g5 x2` will need 5 activations to be completed.
        sequence: Vec<(i32, i32)> => IntPairList TRIGGER_SEQUENCE,
        /// Minimum interval between activations of sequence groups.
        minimum_interval: f32 => Float SEQUENCE_TRIGGER_MINIMUM_INTERVAL,
        /// Resets the sequence if activations do not happen with this amount of seconds of each other. See `SequenceTrigger.reset_step`
        reset_interval: f32 => Float SEQUENCE_TRIGGER_RESET_INTERVAL,
        /// What the trigger does once the sequence is over. See [`SequenceMode`].
        mode: SequenceMode => SequenceMode SEQUENCE_TRIGGER_MODE,
        /// If true, reset back to the previous step when the reset interval is not hit. This continues until either the trigger is activated again or it reaches the very first step.
        ///
        /// If false, the whole sequence is restarted.
        reset_step: bool => Bool SEQUENCE_TRIGGER_RESET_FULLSTEP,
        /// With this option enabled, all remapped IDs have a unique sequence they follow and will not be influenced by other IDs activating it.
        unique_remap: bool => Bool SEQUENCE_TRIGGER_UNIQUE_REMAP,
    }
);

object_descriptor!(
    /// Changes the background of a level.
    ChangeBackgroundTrigger: CHANGE_BACKGROUND_TRIGGER => {
        background: Background => to_i32 NEW_BACK_MIDDLE_GROUND,
    }
);

object_descriptor!(
    /// Changes the ground of a level. This trigger applies to both G1 and G2.
    ChangeGroundTrigger: CHANGE_GROUND_TRIGGER => {
        ground: Ground => to_i32 NEW_BACK_MIDDLE_GROUND,
    }
);

object_descriptor!(
    /// Sets level configuration options at runtime
    OptionsTrigger: OPTIONS_TRIGGER => {
        streak_additive: Toggle => Toggle OPTION_STREAK_ADDITIVE,
        hide_ground: Toggle => Toggle OPTION_HIDE_GROUND,
        hide_mg: Toggle => Toggle OPTION_HIDE_MG,
        hide_p1: Toggle => Toggle OPTION_HIDE_P1,
        hide_p2: Toggle => Toggle OPTION_HIDE_P2,
        disable_p1_controls: Toggle => Toggle OPTION_DISABLE_P1_CONTROLS,
        disable_p2_controls: Toggle => Toggle OPTION_DISABLE_P2_CONTROLS,
        unlink_dual_gravity: Toggle => Toggle OPTION_UNLINK_DUAL_GRAVITY,
        hide_attempts: Toggle => Toggle OPTION_HIDE_ATTEMPTS,
        audio_on_death: Toggle => Toggle OPTION_AUDIO_ON_DEATH,
        no_death_sfx: Toggle => Toggle OPTION_NO_DEATH_SFX,
        edit_respawn_time: Toggle => Toggle OPTION_EDIT_RESPAWN_TIME,
        boost_slide: Toggle => Toggle OPTION_BOOST_SLIDE,
        respawn_time: f32 => Float OPTION_RESPAWN_TIME,
    }
);

// percent trigger
// 1,3663,2,435,3,165,36,1                               ;  base percent trigger
// 1,3663,2,435,3,165,36,1,602,47                        ;  + [602] percent: 47
// 1,3663,2,435,3,165,36,1,602,47,      605,1            ;  + [605] input: true
// 1,3663,2,435,3,165,36,1,602,47,603,1,605,1            ;  + [603] add: true
// 1,3663,2,435,3,165,36,1,602,47,603,1,605,1,      95,11;  + [95]  item_id: 11
// 1,3663,2,435,3,165,36,1,602,47,603,1,605,1,80,36,95,11;  + [80]  target item id: 36

object_descriptor!(
    /// Sets progress percentage on platformer levels. This trigger is ignored if it attempts to set a lower progress value than the player currently has.
    PercentTrigger: PERCENT_TRIGGER => {
        /// The value that the progress is set to.
        percent: i32 => Int PERCENT_TRIGGER_PERCENT,
        /// Sets progress from `input_item_id` instead of `percent`.
        use_input: bool => Bool PERCENT_TRIGGER_INPUT,
        /// Increase the current progress amount by `percent`.
        add_mode: bool => Bool PERCENT_TRIGGER_ADD,
        /// If `use_input` is enabled, the player's progress is set to the value in stored in this item (counter).
        input_item_id: i16 => Item INPUT_ITEM_2,
        /// Progress is also written to this item.
        target_item_id: i16 => Item INPUT_ITEM_1
    }
);

/// Options for camera motion (used in gameplay portals)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraModeTrigger {
    /// Disables the default behaviour of the camera snapping onto the nearest grid space when a portal is activated.
    ///
    /// If this setting is left disabled, the camera will center on the nearest block on the y-axis when the portal is hit.
    pub disable_gridsnap: bool,
    /// Removes borders for some gamemodes like ball and spider
    pub free_mode: bool,
    /// Tuple of two items - (easing, padding)
    /// * Easing: smoothness of camera motion
    /// * Padding: how close the player has to be to the edge of the screen for the camera to move
    pub edit_camera_settings: Option<(i32, f32)>,
}

impl ObjectProperties for CameraModeTrigger {
    fn object_id(&self) -> i32 {
        MODE_CAMERA_TRIGGER
    }
    fn from_object(obj: &GDObject) -> Option<Self> {
        if ![
            DISABLE_GRIDSNAP,
            PORTAL_FREE_MODE,
            PORTAL_EDIT_CAMERA_SETTINGS,
        ]
        .iter()
        .any(|p| obj.has_property(*p))
        {
            return None;
        }

        Some(Self {
            disable_gridsnap: flag(obj, DISABLE_GRIDSNAP),
            free_mode: flag(obj, PORTAL_FREE_MODE),
            edit_camera_settings: flag(obj, PORTAL_EDIT_CAMERA_SETTINGS).then(|| {
                (
                    int(obj, PORTAL_CAMERA_EASING),
                    float(obj, PORTAL_CAMERA_PADDING, 0.0),
                )
            }),
        })
    }

    fn serialise(&self) -> Vec<(u16, GDValue)> {
        let mut properties = vec![
            (DISABLE_GRIDSNAP, GDValue::Bool(self.disable_gridsnap)),
            (PORTAL_FREE_MODE, GDValue::Bool(self.free_mode)),
        ];
        if let Some((easing, padding)) = self.edit_camera_settings {
            properties.extend_from_slice(&[
                (PORTAL_EDIT_CAMERA_SETTINGS, GDValue::Bool(true)),
                (PORTAL_CAMERA_EASING, GDValue::Int(easing)),
                (PORTAL_CAMERA_PADDING, GDValue::Float(padding)),
            ]);
        }
        properties
    }
}

pub(crate) use get_property;

/* TODO: trigger constructors
 * Animation triggers
 * advanced follow
 * edit advanced follow
 * re-target advanced follow
 * keyframe setup trigger
 * keyframe setup object
 *
 * Area triggers
 * area move
 * area rotate
 * area scale
 * area fade
 * area tint
 * edit area move
 * edit area rotate
 * edit area scale
 * edit area fade
 * edit area tint
 * enter area move
 * enter area rotate
 * enter area scale
 * enter area fade
 * enter area tint
 * enter area stop
 *
 * Camera
 * static camera
 * offset camera
 * gameplay offset camera
 * rotate camera
 * edge camera
 *
 * Sound triggers
 * song trigger
 * edit song trigger
 * sfx trigger
 * edit sfx trigger
 *
 * Misc.
 * gradient
 *
 * Shaders
 * shader setup
 * shock wave shader
 * shock line shader
 * glitch shader
 * chromatic shader
 * chromatic glitch shader
 * pixelate shader
 * lens circle shader
 * radial bulb shader
 * motion blur shader
 * bulge shader
 * pinch shader
 * gray scale shader
 * sepia shader
 * invert colour shader
 * hue shader
 * edit colour shader
 * split screen shader
 */
