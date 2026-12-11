# CI clippy errors run 48782561134 (commit 31f8e19)

error[E0255]: the name `DrawState` is defined multiple times
   --> apps/rubric/src/ui/app_canvas.rs:278:1
    |
 15 |     session::{DrawState, InspectorMode, MarkupLayerFilter, StatusKind, TextEditState},
    |               --------- previous import of the type `DrawState` here
    | ^^^^^^^^^^^^^^^^^^^^^^^^^ `DrawState` redefined here
    |
    = note: `DrawState` must be defined only once in the type namespace of this module
help: you can use `as` to change the binding name of the import
    |
 15 |     session::{DrawState as OtherDrawState, InspectorMode, MarkupLayerFilter, StatusKind, TextEditState},
    |                         +++++++++++++++++

error[E0252]: the name `StatusKind` is defined multiple times
  --> apps/rubric/src/ui/app_canvas.rs:15:60
   |
   |     ------------------- previous import of the type `StatusKind` here
   |                                                            ^^^^^^^^^^--
   |                                                            |
   |                                                            `StatusKind` reimported here
   |                                                            help: remove unnecessary import
   |
   = note: `StatusKind` must be defined only once in the type namespace of this module



error[E0252]: the name `StatusKind` is defined multiple times
  --> apps/rubric/src/ui/canvas.rs:18:60
   |
   |     ------------------- previous import of the type `StatusKind` here
   |                                                            ^^^^^^^^^^--
   |                                                            |
   |                                                            `StatusKind` reimported here
   |                                                            help: remove unnecessary import
   |
   = note: `StatusKind` must be defined only once in the type namespace of this module



error[E0252]: the name `StatusKind` is defined multiple times
  --> apps/rubric/src/ui/tool_chest.rs:28:60
   |
   |     ------------------- previous import of the type `StatusKind` here
   |                                                            ^^^^^^^^^^--
   |                                                            |
   |                                                            `StatusKind` reimported here
   |                                                            help: remove unnecessary import
   |
   = note: `StatusKind` must be defined only once in the type namespace of this module



error[E0432]: unresolved imports `cpui::Point`, `cpui::Vec2`
  --> apps/rubric/src/data/render.rs:13:27
   |
   |                           ^^^^^        ^^^^ no `Vec2` in the root
   |                           |
   |                           no `Point` in the root
   |
   = help: consider importing this variant instead:
           crate::domain::MeasureUnit::Point



error[E0432]: unresolved import `render::rasterize_primitives`
  --> apps/rubric/src/data/mod.rs:26:9
   |
   |         ^^^^^^^^--------------------
   |                 |
   |                 no `rasterize_primitives` in `data::render`



error[E0432]: unresolved imports `cpui::Align2`, `cpui::Event`, `cpui::Modifiers`, `cpui::Point`, `cpui::PointerButton`, `cpui::Tooltip`, `cpui::Vec2`
  --> apps/rubric/src/ui/app.rs:9:5
   |
 9 |     Align2, App, AppControl, Appearance, Bitmap, Color, Event, Key, Modifiers, Options, Point,
   |     ^^^^^^                                              ^^^^^       ^^^^^^^^^           ^^^^^ no `Point` in the root
   |     |                                                   |           |
   |     |                                                   |           no `Modifiers` in the root
   |     no `Align2` in the root                             no `Event` in the root
   |     ^^^^^^^^^^^^^                                                         ^^^^^^^      ^^^^ no `Vec2` in the root
   |     |                                                                     |
   |     no `PointerButton` in the root                                        no `Tooltip` in the root
   |

error[E0432]: unresolved imports `cpui::Point`, `cpui::Vec2`
 --> apps/rubric/src/ui/app_canvas.rs:5:41
  |
  |                                         ^^^^^ no `Point` in the root       ^^^^ no `Vec2` in the root
  |
  = help: consider importing this variant instead:
          crate::ui::app_canvas::MeasureUnit::Point



error[E0432]: unresolved imports `cpui::Point`, `cpui::Vec2`
 --> apps/rubric/src/ui/canvas.rs:8:40
  |
  |                                        ^^^^^ no `Point` in the root           ^^^^ no `Vec2` in the root
  |
  = help: consider importing this variant instead:
          crate::domain::MeasureUnit::Point



error[E0432]: unresolved imports `super::theme::TEXT_SIZE_BODY_SMALL`, `super::theme::TEXT_SIZE_LARGE`
  --> apps/rubric/src/ui/canvas.rs:23:30
   |
   |                              ^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^ no `TEXT_SIZE_LARGE` in `ui::theme`
   |                              |
   |                              no `TEXT_SIZE_BODY_SMALL` in `ui::theme`



error[E0432]: unresolved import `cpui_render`
  --> apps/rubric/src/ui/canvas.rs:33:5
   |
   |     ^^^^^^^^^^^ use of unresolved module or unlinked crate `cpui_render`
   |
   = help: if you wanted to use a crate named `cpui_render`, use `cargo add cpui_render` to add it to your `Cargo.toml`



error[E0432]: unresolved imports `cpui::Point`, `cpui::Vec2`
 --> apps/rubric/src/ui/canvas_draw.rs:6:32
  |
  |                                ^^^^^                ^^^^ no `Vec2` in the root
  |                                |
  |                                no `Point` in the root
  |
  = help: consider importing this variant instead:
          crate::domain::MeasureUnit::Point



error[E0432]: unresolved import `cpui_render`
 --> apps/rubric/src/ui/canvas_draw.rs:7:5
  |
  |     ^^^^^^^^^^^ use of unresolved module or unlinked crate `cpui_render`
  |
  = help: if you wanted to use a crate named `cpui_render`, use `cargo add cpui_render` to add it to your `Cargo.toml`



error[E0432]: unresolved imports `crate::ui::theme::TEXT_SIZE_BODY_SMALL`, `crate::ui::theme::TEXT_SIZE_SECONDARY`
  --> apps/rubric/src/ui/canvas_draw.rs:14:32
   |
   |                                ^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^ no `TEXT_SIZE_SECONDARY` in `ui::theme`
   |                                |
   |                                no `TEXT_SIZE_BODY_SMALL` in `ui::theme`



error[E0432]: unresolved imports `cpui::Point`, `cpui::Vec2`
 --> apps/rubric/src/ui/canvas_geom.rs:7:12
  |
  |            ^^^^^        ^^^^ no `Vec2` in the root
  |            |
  |            no `Point` in the root
  |
  = help: consider importing this variant instead:
          crate::domain::MeasureUnit::Point



error[E0432]: unresolved imports `cpui::Point`, `cpui::Vec2`
 --> apps/rubric/src/ui/canvas_hit.rs:6:12
  |
  |            ^^^^^        ^^^^ no `Vec2` in the root
  |            |
  |            no `Point` in the root
  |
  = help: consider importing this variant instead:
          crate::domain::MeasureUnit::Point



error[E0432]: unresolved imports `cpui::Color32`, `cpui::Sense`, `cpui::Vec2`
 --> apps/rubric/src/ui/dock_strip.rs:6:27
  |
  |                           ^^^^^^^  ^^^^^             ^^^^ no `Vec2` in the root
  |                           |        |
  |                           |        no `Sense` in the root
  |                           no `Color32` in the root
  |
help: a similar name exists in the module
  |
  |


error[E0432]: unresolved import `cpui::Vec2`
 --> apps/rubric/src/ui/floating_panel.rs:5:38
  |
  |                                      ^^^^ no `Vec2` in the root



error[E0432]: unresolved imports `cpui::Layout`, `cpui::Vec2`
  --> apps/rubric/src/ui/markups_list.rs:15:26
   |
   |                          ^^^^^^                      ^^^^ no `Vec2` in the root
   |                          |
   |                          no `Layout` in the root
   |
   = help: consider importing this struct instead:
           std::alloc::Layout
help: a similar name exists in the module
   |
   |

error[E0432]: unresolved imports `cpui::Align2`, `cpui::FontId`, `cpui::Sense`, `cpui::StrokeKind`, `cpui::TextureHandle`, `cpui::Vec2`
 --> apps/rubric/src/ui/pages.rs:6:12
  |
  |            ^^^^^^                 ^^^^^^        ^^^^^  ^^^^^^^^^^  ^^^^^^^^^^^^^      ^^^^ no `Vec2` in the root
  |            |                      |             |      |           |
  |            |                      |             |      |           no `TextureHandle` in the root
  |            |                      |             |      no `StrokeKind` in the root
  |            |                      |             no `Sense` in the root
  |            |                      no `FontId` in the root
  |            no `Align2` in the root
  |
help: a similar name exists in the module

error[E0432]: unresolved import `cpui::Sense`
 --> apps/rubric/src/ui/panel_access_bar.rs:8:27
  |
  |                           ^^^^^ no `Sense` in the root



error[E0432]: unresolved import `cpui::Modifiers`
 --> apps/rubric/src/ui/panel_shortcuts.rs:5:17
  |
  |                 ^^^^^^^^^ no `Modifiers` in the root



error[E0432]: unresolved import `cpui::Scroll`
  --> apps/rubric/src/ui/profile_manager_dialog.rs:11:78
   |
   |                                                                              ^^^^^^ no `Scroll` in the root



error[E0432]: unresolved imports `cpui::Scroll`, `cpui::Vec2`
  --> apps/rubric/src/ui/quantities_panel.rs:10:37
   |
   |                                     ^^^^^^                   ^^^^ no `Vec2` in the root
   |                                     |
   |                                     no `Scroll` in the root



error[E0432]: unresolved imports `cpui::Layout`, `cpui::Scroll`
 --> apps/rubric/src/ui/release_notes.rs:7:35
  |
  |                                   ^^^^^^  ^^^^^^ no `Scroll` in the root
  |                                   |
  |                                   no `Layout` in the root
  |
  = help: consider importing this struct instead:
          std::alloc::Layout
help: a similar name exists in the module
  |
  |

error[E0432]: unresolved imports `cpui::FontId`, `cpui::Pos2`, `cpui::Vec2`
 --> apps/rubric/src/ui/split_wheel.rs:5:19
  |
  |                   ^^^^^^  ^^^^            ^^^^ no `Vec2` in the root
  |                   |       |
  |                   |       no `Pos2` in the root
  |                   no `FontId` in the root
  |
help: a similar name exists in the module
  |
  |


error[E0432]: unresolved import `cpui::Modifiers`
  --> apps/rubric/src/ui/tool_chest.rs:21:24
   |
   |                        ^^^^^^^^^ no `Modifiers` in the root



error[E0432]: unresolved imports `super::theme::to_color32`, `super::theme::TEXT_CAPTION`
  --> apps/rubric/src/ui/tool_chest.rs:32:20
   |
   |                    ^^^^^^^^^^  ^^^^^^^^^^^^ no `TEXT_CAPTION` in `ui::theme`
   |                    |
   |                    no `to_color32` in `ui::theme`
   |
help: a similar name exists in the module
   |
   |



error[E0432]: unresolved imports `cpui::Scroll`, `cpui::Separator`
 --> apps/rubric/src/ui/toolbar_customize_dialog.rs:4:57
  |
  |                                                         ^^^^^^  ^^^^^^^^^ no `Separator` in the root
  |                                                         |
  |                                                         no `Scroll` in the root



error[E0432]: unresolved import `workspace::PanelLayout`
  --> apps/rubric/src/domain/mod.rs:99:30
   |
   |                              ^^^^^^^^^^^ no `PanelLayout` in `domain::workspace`
   |
   = help: consider importing this struct instead:
           crate::domain::panel::PanelLayout



error[E0433]: cannot find module or crate `cpui_render` in this scope
   --> apps/rubric/src/ui/canvas.rs:329:48
    |
    |                                                ^^^^^^^^^^^ use of unresolved module or unlinked crate `cpui_render`
    |
    = help: if you wanted to use a crate named `cpui_render`, use `cargo add cpui_render` to add it to your `Cargo.toml`



error[E0433]: cannot find `PointerButton` in `cpui`
    --> apps/rubric/src/ui/canvas.rs:1407:59
     |
     |                                                           ^^^^^^^^^^^^^ could not find `PointerButton` in `cpui`



error[E0433]: cannot find `PointerButton` in `cpui`
    --> apps/rubric/src/ui/canvas.rs:1464:66
     |
     |                                                                  ^^^^^^^^^^^^^ could not find `PointerButton` in `cpui`



error[E0433]: cannot find `PointerButton` in `cpui`
    --> apps/rubric/src/ui/canvas.rs:1922:34
     |
     |                                  ^^^^^^^^^^^^^ could not find `PointerButton` in `cpui`



error[E0433]: cannot find `Pos2` in `cpui`
  --> apps/rubric/src/ui/floating_panel.rs:27:24
   |
   |                        ^^^^ could not find `Pos2` in `cpui`



error[E0433]: cannot find `ColorImage` in `cpui`
  --> apps/rubric/src/ui/pages.rs:40:31
   |
   |                               ^^^^^^^^^^ could not find `ColorImage` in `cpui`



error[E0433]: cannot find `TextureOptions` in `cpui`
  --> apps/rubric/src/ui/pages.rs:44:77
   |
   |                                                                             ^^^^^^^^^^^^^^ could not find `TextureOptions` in `cpui`



error[E0433]: cannot find `WidgetInfo` in `cpui`
   --> apps/rubric/src/ui/pages.rs:103:31
    |
    |                               ^^^^^^^^^^ could not find `WidgetInfo` in `cpui`



error[E0433]: cannot find `Role` in `cpui`
   --> apps/rubric/src/ui/pages.rs:104:35
    |
    |                             ^^^^ could not find `Role` in `cpui`



error[E0433]: cannot find `Sense` in `cpui`
   --> apps/rubric/src/ui/quantities_panel.rs:116:81
    |
    |                                                                                 ^^^^^ could not find `Sense` in `cpui`



error[E0433]: cannot find `StrokeKind` in `cpui`
   --> apps/rubric/src/ui/quantities_panel.rs:122:23
    |
    |                       ^^^^^^^^^^ could not find `StrokeKind` in `cpui`



error[E0433]: cannot find `StrokeKind` in `cpui`
   --> apps/rubric/src/ui/split_wheel.rs:105:65
    |
    |                                                                 ^^^^^^^^^^ could not find `StrokeKind` in `cpui`



error[E0433]: cannot find `Align2` in `cpui`
   --> apps/rubric/src/ui/split_wheel.rs:113:27
    |
    |                           ^^^^^^ could not find `Align2` in `cpui`
    |
help: an enum with a similar name exists
    |
    |



error[E0433]: cannot find `Align2` in `cpui`
   --> apps/rubric/src/ui/split_wheel.rs:119:27
    |
    |                           ^^^^^^ could not find `Align2` in `cpui`
    |
help: an enum with a similar name exists
    |
    |



error[E0433]: cannot find `Align2` in `cpui`
   --> apps/rubric/src/ui/split_wheel.rs:125:27
    |
    |                           ^^^^^^ could not find `Align2` in `cpui`
    |
help: an enum with a similar name exists
    |
    |



error[E0433]: cannot find `Align2` in `cpui`
   --> apps/rubric/src/ui/split_wheel.rs:131:27
    |
    |                           ^^^^^^ could not find `Align2` in `cpui`
    |
help: an enum with a similar name exists
    |
    |



error[E0425]: cannot find type `HashSet` in this scope
  --> apps/rubric/src/ui/app_canvas.rs:94:26
   |
   |                          ^^^^^^^ not found in this scope
   |
help: consider importing this struct
   |
 5 + use std::collections::HashSet;
   |



error[E0433]: cannot find type `HashSet` in this scope
   --> apps/rubric/src/ui/app_canvas.rs:215:23
    |
    |                       ^^^^^^^ use of undeclared type `HashSet`
    |
help: consider importing this struct
    |
  5 + use std::collections::HashSet;
    |



error[E0425]: cannot find type `PathBuf` in this scope
   --> apps/rubric/src/ui/app_canvas.rs:326:28
    |
    |                            ^^^^^^^ not found in this scope
    |
help: consider importing this struct
    |
  5 + use std::path::PathBuf;
    |



error[E0425]: cannot find type `HashMap` in this scope
   --> apps/rubric/src/ui/app_canvas.rs:327:31
    |
    |                               ^^^^^^^ not found in this scope
    |
help: consider importing this struct
    |
  5 + use std::collections::HashMap;
    |



error[E0425]: cannot find type `HashSet` in this scope
   --> apps/rubric/src/ui/app_canvas.rs:328:38
    |
    |                                      ^^^^^^^ not found in this scope
    |
help: consider importing this struct
    |
  5 + use std::collections::HashSet;
    |



error[E0425]: cannot find type `HashSet` in this scope
   --> apps/rubric/src/ui/app_canvas.rs:331:35
    |
    |                                   ^^^^^^^ not found in this scope
    |
help: consider importing this struct
    |
  5 + use std::collections::HashSet;
    |



error[E0425]: cannot find type `PathBuf` in this scope
   --> apps/rubric/src/ui/app_canvas.rs:333:45
    |
    |                                             ^^^^^^^ not found in this scope
    |
help: consider importing this struct
    |
  5 + use std::path::PathBuf;
    |



error[E0425]: cannot find type `RenderResult` in module `crate::domain::thumb_render`
   --> apps/rubric/src/ui/app_canvas.rs:351:46
    |
    |                                              ^^^^^^^^^^^^ not found in `crate::domain::thumb_render`



error[E0425]: cannot find type `Frame` in this scope
   --> apps/rubric/src/ui/app_canvas.rs:379:47
    |
    |                                               ^^^^^ not found in this scope



error[E0433]: cannot find module or crate `cpui_render` in this scope
   --> apps/rubric/src/ui/canvas.rs:316:40
    |
    |                                        ^^^^^^^^^^^ use of unresolved module or unlinked crate `cpui_render`
    |
    = help: if you wanted to use a crate named `cpui_render`, use `cargo add cpui_render` to add it to your `Cargo.toml`
help: consider importing this struct
    |
  5 + use std::path::Path;
    |
help: if you import `Path`, refer to it directly
    |

error[E0425]: cannot find type `Pos2` in crate `cpui`
  --> apps/rubric/src/ui/floating_panel.rs:17:20
   |
   |                    ^^^^ not found in `cpui`



error[E0433]: cannot find `Layout` in `cpui`
  --> apps/rubric/src/ui/pages.rs:78:30
   |
   |                              ^^^^^^ could not find `Layout` in `cpui`
   |
help: consider importing this struct
   |
 6 + use std::alloc::Layout;
   |
help: if you import `Layout`, refer to it directly
   |
   |

error[E0425]: cannot find function `pos2` in crate `cpui`
   --> apps/rubric/src/ui/pages.rs:165:62
    |
    |                                                ^^^^ not found in `cpui`



error[E0425]: cannot find function `pos2` in crate `cpui`
   --> apps/rubric/src/ui/pages.rs:165:84
    |
    |                                                                      ^^^^ not found in `cpui`



error[E0425]: cannot find value `TEXT_SIZE_SECONDARY` in module `crate::ui::theme`
   --> apps/rubric/src/ui/pages.rs:205:64
    |
    |                                                                ^^^^^^^^^^^^^^^^^^^ not found in `crate::ui::theme`



error[E0425]: cannot find value `SPACING_8` in module `theme`
   --> apps/rubric/src/ui/release_notes.rs:126:29
    |
    |                             ^^^^^^^^^ not found in `theme`
    |
note: similarly named constant `SPACING` defined here
   --> apps/rubric/src/ui/theme.rs:53:1
    |
 53 | const SPACING: f32 = 8.0;
    | ^^^^^^^^^^^^^^^^^^^^^^^^^
help: a constant with a similar name exists
    |

error[E0425]: cannot find value `SPACING_8` in module `theme`
   --> apps/rubric/src/ui/release_notes.rs:143:29
    |
    |                             ^^^^^^^^^ not found in `theme`
    |
note: similarly named constant `SPACING` defined here
   --> apps/rubric/src/ui/theme.rs:53:1
    |
 53 | const SPACING: f32 = 8.0;
    | ^^^^^^^^^^^^^^^^^^^^^^^^^
help: a constant with a similar name exists
    |

error[E0425]: cannot find value `SPACING_8` in module `theme`
   --> apps/rubric/src/ui/release_notes.rs:148:36
    |
    |                                    ^^^^^^^^^ not found in `theme`
    |
note: similarly named constant `SPACING` defined here
   --> apps/rubric/src/ui/theme.rs:53:1
    |
 53 | const SPACING: f32 = 8.0;
    | ^^^^^^^^^^^^^^^^^^^^^^^^^
help: a constant with a similar name exists
    |

error[E0425]: cannot find value `SPACING_4` in module `theme`
   --> apps/rubric/src/ui/release_notes.rs:159:41
    |
    |                                         ^^^^^^^^^ not found in `theme`
    |
note: similarly named constant `SPACING` defined here
   --> apps/rubric/src/ui/theme.rs:53:1
    |
 53 | const SPACING: f32 = 8.0;
    | ^^^^^^^^^^^^^^^^^^^^^^^^^
help: a constant with a similar name exists
    |

error[E0425]: cannot find value `SPACING_4` in module `theme`
   --> apps/rubric/src/ui/release_notes.rs:166:45
    |
    |                                             ^^^^^^^^^ not found in `theme`
    |
note: similarly named constant `SPACING` defined here
   --> apps/rubric/src/ui/theme.rs:53:1
    |
 53 | const SPACING: f32 = 8.0;
    | ^^^^^^^^^^^^^^^^^^^^^^^^^
help: a constant with a similar name exists
    |

error[E0433]: cannot find type `StatusKind` in this scope
   --> apps/rubric/src/ui/save_profile_dialog.rs:102:28
    |
    |                            ^^^^^^^^^^ use of undeclared type `StatusKind`
    |
help: consider importing this enum through its public re-export
    |
  5 + use crate::domain::StatusKind;
    |



error[E0433]: cannot find type `StatusKind` in this scope
   --> apps/rubric/src/ui/save_profile_dialog.rs:107:17
    |
    |                 ^^^^^^^^^^ use of undeclared type `StatusKind`
    |
help: consider importing this enum through its public re-export
    |
  5 + use crate::domain::StatusKind;
    |



error[E0425]: cannot find type `Align2` in crate `cpui`
   --> apps/rubric/src/ui/split_wheel.rs:109:50
    |
    |                                                  ^^^^^^ not found in `cpui`
    |
note: similarly named enum `Align` defined here
   --> /home/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/cpui-0.1.4/src/style.rs:147:1
    |
    | ^^^^^^^^^^^^^^
help: an enum with a similar name exists
    |
    |

error[E0425]: cannot find function `pos2` in crate `cpui`
   --> apps/rubric/src/ui/split_wheel.rs:112:27
    |
    |                           ^^^^ not found in `cpui`



error[E0425]: cannot find function `pos2` in crate `cpui`
   --> apps/rubric/src/ui/split_wheel.rs:118:27
    |
    |                           ^^^^ not found in `cpui`



error[E0425]: cannot find function `pos2` in crate `cpui`
   --> apps/rubric/src/ui/split_wheel.rs:124:27
    |
    |                           ^^^^ not found in `cpui`



error[E0425]: cannot find function `pos2` in crate `cpui`
   --> apps/rubric/src/ui/split_wheel.rs:130:27
    |
    |                           ^^^^ not found in `cpui`



error[E0603]: constant `ACCENT` is private
  --> apps/rubric/src/ui/canvas_draw.rs:14:24
   |
   |                        ^^^^^^ private constant
   |
note: the constant `ACCENT` is defined here
  --> apps/rubric/src/ui/theme.rs:13:1
   |
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^



error[E0603]: enum import `StatusKind` is private
   --> apps/rubric/src/ui/app_status.rs:9:33
    |
  9 | use crate::ui::app::{RubricApp, StatusKind};
    |                                 ^^^^^^^^^^ private enum import
    |
note: the enum import `StatusKind` is defined here...
   --> apps/rubric/src/ui/app.rs:21:60
    |
 21 |     session::{DrawState, InspectorMode, MarkupLayerFilter, StatusKind, TextEditState},
    |                                                            ^^^^^^^^^^
note: ...and refers to the enum `StatusKind` which is defined here

error[E0603]: enum import `StatusKind` is private
   --> apps/rubric/src/ui/quantities_panel.rs:16:22
    |
 16 | use crate::ui::app::{StatusKind, UiState};
    |                      ^^^^^^^^^^ private enum import
    |
note: the enum import `StatusKind` is defined here...
   --> apps/rubric/src/ui/app.rs:21:60
    |
 21 |     session::{DrawState, InspectorMode, MarkupLayerFilter, StatusKind, TextEditState},
    |                                                            ^^^^^^^^^^
note: ...and refers to the enum `StatusKind` which is defined here

error[E0603]: enum import `StatusKind` is private
   --> apps/rubric/src/ui/auto_save_profile.rs:73:41
    |
 73 |                         crate::ui::app::StatusKind::Error,
    |                                         ^^^^^^^^^^ private enum import
    |
note: the enum import `StatusKind` is defined here...
   --> apps/rubric/src/ui/app.rs:21:60
    |
 21 |     session::{DrawState, InspectorMode, MarkupLayerFilter, StatusKind, TextEditState},
    |                                                            ^^^^^^^^^^
note: ...and refers to the enum `StatusKind` which is defined here

error[E0433]: cannot find type `Align2` in this scope
   --> apps/rubric/src/ui/canvas_draw.rs:228:26
    |
    |                          ^^^^^^ use of undeclared type `Align2`



error[E0433]: cannot find type `Align2` in this scope
   --> apps/rubric/src/ui/canvas_draw.rs:229:25
    |
    |                         ^^^^^^ use of undeclared type `Align2`



error[E0433]: cannot find type `Align2` in this scope
   --> apps/rubric/src/ui/canvas_draw.rs:230:27
    |
    |                           ^^^^^^ use of undeclared type `Align2`



error[E0433]: cannot find type `Align2` in this scope
   --> apps/rubric/src/ui/canvas_draw.rs:231:26
    |
    |                          ^^^^^^ use of undeclared type `Align2`



error[E0433]: cannot find type `Align` in this scope
  --> apps/rubric/src/ui/pages.rs:78:52
   |
   |                                                    ^^^^^ use of undeclared type `Align`

For more information about an error, try `rustc --explain E0252`.


error: could not compile `rubric` (lib) due to 82 previous errors
