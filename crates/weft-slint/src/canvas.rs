//! Several embedded screens in one Slint window: the editing surface of T69 milestone 2.
//!
//! The window is a view. `weft_studio::Canvas` holds the frames, the pan, the zoom and the ruler
//! ticks; a host copies them into the window's `in` properties when they change. Both use the same
//! coordinates, with the origin at the top left of the window: `screen = canvas * zoom + pan`. The
//! rulers lie over the top and left edge.
//!
//! A frame's box is sized by `zoom`. The screen inside keeps its own size and gets
//! `transform-scale`, because the generator writes lengths in px. Slint's software renderer does
//! not apply transforms (Slint 1.18.1), so on that renderer the frame grows or shrinks and the
//! screen stays at its size, cut off at the frame's edge.

use std::collections::{BTreeSet, HashSet};

use crate::generate::EmbeddedComponent;
use crate::names::{properties, string};

/// The component [`assemble_canvas`] exports.
pub const CANVAS_COMPONENT: &str = "WeftCanvas";
/// The distance between two grid lines at zoom 1.
const GRID: u32 = 48;
/// How far the rulers reach into the window.
const RULER: u32 = 24;

/// One screen of a canvas and its frame, in canvas space.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasScreen {
    /// From [`crate::generate_embedded`]. Two screens of one canvas need different names.
    pub component: EmbeddedComponent,
    /// The first argument of `perform` for the events of this screen.
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// One mark on a ruler, as `weft_studio::Tick`.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasTick {
    /// Position along the ruler, in screen pixels.
    pub screen: f64,
    pub label: String,
}

/// The view the window starts with. A host changes it later through the window's properties.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasView {
    pub pan_x: f64,
    pub pan_y: f64,
    /// 1 is the size the screens were generated at.
    pub zoom: f64,
    /// The index of the frame to outline.
    pub selected: Option<usize>,
    /// The ticks of the top ruler.
    pub ruler_x: Vec<CanvasTick>,
    /// The ticks of the side ruler.
    pub ruler_y: Vec<CanvasTick>,
}

impl Default for CanvasView {
    fn default() -> CanvasView {
        CanvasView {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            selected: None,
            ruler_x: vec![],
            ruler_y: vec![],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AssembleError {
    /// One file cannot hold two components of one name. `GenerateOptions::name` gives another.
    #[error("two screens of the canvas are named `{0}`")]
    Duplicate(String),
    /// A position, a size, the pan or the zoom is not a number Slint can take.
    #[error("{0} is not a usable number")]
    Number(&'static str),
}

/// The `.slint` source of one window that shows `screens`, in paint order.
///
/// It exports [`CANVAS_COMPONENT`] with the `in` properties `pan-x`, `pan-y`, `zoom`,
/// `selected-frame` (-1 for none), `ruler-x` and `ruler-y` (`[{ at: length, label: string }]`) and
/// the callback `perform(screen, action, id)`. Each data property of a screen is a property of the
/// window too, as `screen-<index>-<name>`.
pub fn assemble_canvas(
    screens: &[CanvasScreen],
    view: &CanvasView,
) -> Result<String, AssembleError> {
    let mut imports = BTreeSet::from(["Palette"]);
    let mut names = HashSet::new();
    let mut components = String::new();
    let mut data = String::new();
    let mut frames = String::new();
    for (index, screen) in screens.iter().enumerate() {
        let component = &screen.component;
        if !names.insert(component.name.as_str()) {
            return Err(AssembleError::Duplicate(component.name.clone()));
        }
        imports.extend(component.imports.iter().copied());
        components.push_str(&component.source);
        components.push('\n');
        for (name, ty) in properties(&component.source) {
            let property = data_property(index, name);
            data.push_str(&format!(
                "    in-out property <{ty}> {property} <=> screen-{index}.{name};\n"
            ));
        }
        frames.push_str(&frame(index, screen)?);
    }
    let imports: Vec<&str> = imports.into_iter().collect();
    let zoom = number(view.zoom, "the zoom")?;
    if view.zoom <= 0.0 {
        return Err(AssembleError::Number("the zoom"));
    }
    let pan_x = number(view.pan_x, "the pan")?;
    let pan_y = number(view.pan_y, "the pan")?;
    let selected = match view.selected {
        Some(index) => index.to_string(),
        None => "-1".to_owned(),
    };
    let ruler_x = ticks(&view.ruler_x)?;
    let ruler_y = ticks(&view.ruler_y)?;
    Ok(format!(
        r#"import {{ {imports} }} from "std-widgets.slint";

{components}export component {CANVAS_COMPONENT} inherits Window {{
    preferred-width: 960px;
    preferred-height: 640px;
    background: Palette.alternate-background;
    in property <length> pan-x: {pan_x}px;
    in property <length> pan-y: {pan_y}px;
    in property <float> zoom: {zoom};
    in property <int> selected-frame: {selected};
    in property <[{{ at: length, label: string }}]> ruler-x: {ruler_x};
    in property <[{{ at: length, label: string }}]> ruler-y: {ruler_y};
{data}    callback perform(string, string, string);

    // The lower limit keeps the number of lines finite.
    property <length> cell: max(root.zoom, 0.1) * {GRID}px;
    for column in ceil(root.width / root.cell): Rectangle {{
        x: mod(root.pan-x, root.cell) + column * root.cell;
        y: 0px;
        width: 1px;
        height: root.height;
        background: Palette.border;
    }}
    for row in ceil(root.height / root.cell): Rectangle {{
        x: 0px;
        y: mod(root.pan-y, root.cell) + row * root.cell;
        width: root.width;
        height: 1px;
        background: Palette.border;
    }}

{frames}
    Rectangle {{
        x: 0px;
        y: 0px;
        width: root.width;
        height: {RULER}px;
        background: Palette.background;
        clip: true;
        // A click on a ruler does not reach the screen below it.
        TouchArea {{}}
        for tick in root.ruler-x: Rectangle {{
            x: tick.at;
            y: 16px;
            width: 1px;
            height: 8px;
            background: Palette.foreground;
            Text {{ x: 3px; y: -14px; text: tick.label; font-size: 9px; color: Palette.foreground; }}
        }}
    }}
    Rectangle {{
        x: 0px;
        y: 0px;
        width: {RULER}px;
        height: root.height;
        background: Palette.background;
        clip: true;
        TouchArea {{}}
        for tick in root.ruler-y: Rectangle {{
            x: 16px;
            y: tick.at;
            width: 8px;
            height: 1px;
            background: Palette.foreground;
            Text {{ x: -15px; y: 2px; text: tick.label; font-size: 9px; color: Palette.foreground; }}
        }}
    }}
    Rectangle {{
        x: 0px;
        y: 0px;
        width: {RULER}px;
        height: {RULER}px;
        background: Palette.background;
    }}
}}
"#,
        imports = imports.join(", "),
    ))
}

/// The name of a screen's data property on the canvas window.
pub(crate) fn data_property(index: usize, name: &str) -> String {
    format!("screen-{index}-{name}")
}

fn frame(index: usize, screen: &CanvasScreen) -> Result<String, AssembleError> {
    let x = number(screen.x, "a frame's position")?;
    let y = number(screen.y, "a frame's position")?;
    let width = number(screen.width, "a frame's size")?;
    let height = number(screen.height, "a frame's size")?;
    Ok(format!(
        r#"    Rectangle {{
        x: root.pan-x + {x}px * root.zoom;
        y: root.pan-y + {y}px * root.zoom;
        width: {width}px * root.zoom;
        height: {height}px * root.zoom;
        background: Palette.background;
        border-width: 1px;
        border-color: root.selected-frame == {index} ? Palette.accent-background : Palette.border;
        clip: true;
        screen-{index} := {component} {{
            x: 0px;
            y: 0px;
            width: {width}px;
            height: {height}px;
            transform-origin: {{ x: 0px, y: 0px }};
            transform-scale: root.zoom;
            perform(action, id) => {{ root.perform({id}, action, id); }}
        }}
    }}
"#,
        component = screen.component.name,
        id = string(&screen.id),
    ))
}

fn ticks(ticks: &[CanvasTick]) -> Result<String, AssembleError> {
    let items = ticks
        .iter()
        .map(|tick| {
            let at = number(tick.screen, "a ruler tick")?;
            Ok(format!("{{ at: {at}px, label: {} }}", string(&tick.label)))
        })
        .collect::<Result<Vec<_>, AssembleError>>()?;
    Ok(format!("[{}]", items.join(", ")))
}

/// `value` as a Slint number. `Display` never writes an exponent, which Slint does not read.
/// Slint keeps lengths as `f32`.
fn number(value: f64, what: &'static str) -> Result<String, AssembleError> {
    if (value as f32).is_finite() {
        Ok(value.to_string())
    } else {
        Err(AssembleError::Number(what))
    }
}
