use crate::core::Color;
use crate::custom::CustomElementRegistry;
use crate::input::pointer::PointerShape;
use crate::tree::node::{FlexDirection, NodeStyle, TextStroke, UiNode};
use crate::tree::widgets::{ElementKind, PopupConfig, TreeNodeItem};
use mlua::{Lua, LuaSerdeExt, Result, Table, Value};

pub struct NodeParser<'a> {
    lua: &'a Lua,
    custom_registry: &'a CustomElementRegistry,
}

impl<'a> NodeParser<'a> {
    pub fn new(lua: &'a Lua, custom_registry: &'a CustomElementRegistry) -> Self {
        Self { lua, custom_registry }
    }

    pub fn parse_color(&self, tbl: &Option<Table>) -> Option<Color> {
        tbl.as_ref().map(|c| Color {
            r: c.get("r").unwrap_or(1.0),
            g: c.get("g").unwrap_or(1.0),
            b: c.get("b").unwrap_or(1.0),
            a: c.get("a").unwrap_or(1.0),
        })
    }

    pub fn parse_stroke(&self, tbl: &Option<Table>) -> Option<TextStroke> {
        if let Some(st) = tbl {
            let color_tbl: Option<Table> = st.get("color").ok();
            let color = self.parse_color(&color_tbl).unwrap_or(Color::BLACK);
            let width: f32 = st.get("width").unwrap_or(1.0);
            Some(TextStroke { color, width })
        } else {
            None
        }
    }

    pub fn parse_tree_node_item(&self, tbl: &Table) -> TreeNodeItem {
        let id: String = tbl.get("id").unwrap_or_else(|_| "node".to_string());
        let label: String = tbl.get("label").unwrap_or_else(|_| "Item".to_string());
        let icon: Option<String> = tbl.get("icon").ok();
        let is_expanded: bool = tbl.get("is_expanded").unwrap_or(false);
        let is_selected: bool = tbl.get("is_selected").unwrap_or(false);

        let mut children = Vec::new();
        if let Ok(children_tbl) = tbl.get::<Table>("children") {
            for val in children_tbl.sequence_values::<Table>() {
                if let Ok(child_tbl) = val {
                    children.push(self.parse_tree_node_item(&child_tbl));
                }
            }
        }

        TreeNodeItem {
            id,
            label,
            icon,
            is_expanded,
            is_selected,
            children,
        }
    }

    pub fn parse_ui_node(&self, tbl: &Table) -> Result<UiNode> {
        let id: String = tbl.get("id").unwrap_or_else(|_| "node".to_string());
        let class_name: Option<String> = tbl.get("class").ok();

        let style_tbl: Option<Table> = tbl.get("style").ok();
        let style = if let Some(st) = style_tbl {
            let flex_dir_str: String = st.get("flex_direction").unwrap_or_else(|_| "Column".to_string());
            let flex_direction = if flex_dir_str.eq_ignore_ascii_case("Row") {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            };

            let bg_tbl: Option<Table> = st.get("background_color").ok();
            let border_tbl: Option<Table> = st.get("border_color").ok();
            let stroke_tbl: Option<Table> = st.get("text_stroke").ok();
            let cursor_str: Option<String> = st.get("cursor").ok();
            let cursor = cursor_str.as_deref().map(PointerShape::from_str_name);

            NodeStyle {
                x: st.get("x").ok(),
                y: st.get("y").ok(),
                width: st.get("width").ok(),
                height: st.get("height").ok(),
                flex_direction,
                padding: st.get("padding").unwrap_or(0.0),
                margin: st.get("margin").unwrap_or(0.0),
                gap: st.get("gap").unwrap_or(0.0),
                border_radius: st.get("border_radius").unwrap_or(0.0),
                border_width: st.get("border_width").unwrap_or(0.0),
                border_color: self.parse_color(&border_tbl),
                background_color: self.parse_color(&bg_tbl),
                font_family: st.get("font_family").ok(),
                text_stroke: self.parse_stroke(&stroke_tbl),
                cursor,
            }
        } else {
            NodeStyle::default()
        };

        let kind = if let Ok(kind_str) = tbl.get::<String>("kind") {
            if kind_str == "Container" {
                ElementKind::Container
            } else if kind_str == "Image" {
                let src: String = tbl.get("src").unwrap_or_default();
                let width: Option<f32> = tbl.get("width").ok();
                let height: Option<f32> = tbl.get("height").ok();
                let tint = self.parse_color(&tbl.get("tint").ok());
                ElementKind::Image { src, width, height, tint }
            } else {
                ElementKind::Container
            }
        } else if let Ok(kind_tbl) = tbl.get::<Table>("kind") {
            if let Ok(img_tbl) = kind_tbl.get::<Table>("Image") {
                let src: String = img_tbl.get("src").unwrap_or_default();
                let width: Option<f32> = img_tbl.get("width").ok();
                let height: Option<f32> = img_tbl.get("height").ok();
                let tint = self.parse_color(&img_tbl.get("tint").ok());
                ElementKind::Image { src, width, height, tint }
            } else if let Ok(text_tbl) = kind_tbl.get::<Table>("Text") {
                let color_tbl: Option<Table> = text_tbl.get("color").ok();
                let stroke_tbl: Option<Table> = text_tbl.get("stroke").ok();
                ElementKind::Text {
                    text: text_tbl.get("text").unwrap_or_default(),
                    font_size: text_tbl.get("font_size").unwrap_or(14.0),
                    color: self.parse_color(&color_tbl).unwrap_or(Color::WHITE),
                    font: text_tbl.get("font").ok(),
                    stroke: self.parse_stroke(&stroke_tbl),
                }
            } else if let Ok(btn_tbl) = kind_tbl.get::<Table>("Button") {
                ElementKind::Button {
                    label: btn_tbl.get("label").unwrap_or_default(),
                    on_click: btn_tbl.get("on_click").ok(),
                    font: btn_tbl.get("font").ok(),
                }
            } else if let Ok(chk_tbl) = kind_tbl.get::<Table>("Checkbox") {
                ElementKind::Checkbox {
                    label: chk_tbl.get("label").unwrap_or_default(),
                    checked: chk_tbl.get("checked").unwrap_or(false),
                    on_change: chk_tbl.get("on_change").ok(),
                }
            } else if let Ok(radio_tbl) = kind_tbl.get::<Table>("RadioButton") {
                ElementKind::RadioButton {
                    label: radio_tbl.get("label").unwrap_or_default(),
                    selected: radio_tbl.get("selected").unwrap_or(false),
                    group: radio_tbl.get("group").ok(),
                    on_select: radio_tbl.get("on_select").ok(),
                }
            } else if let Ok(sld_tbl) = kind_tbl.get::<Table>("Slider") {
                ElementKind::Slider {
                    label: sld_tbl.get("label").unwrap_or_default(),
                    min: sld_tbl.get("min").unwrap_or(0.0),
                    max: sld_tbl.get("max").unwrap_or(100.0),
                    value: sld_tbl.get("value").unwrap_or(0.0),
                    on_change: sld_tbl.get("on_change").ok(),
                }
            } else if let Ok(cp_tbl) = kind_tbl.get::<Table>("ColorPicker") {
                let c_tbl: Option<Table> = cp_tbl.get("color").ok();
                let pop_tbl: Option<Table> = cp_tbl.get("popup").ok();
                let popup = if let Some(p) = pop_tbl {
                    PopupConfig {
                        is_open: p.get("is_open").unwrap_or(false),
                        title: p.get("title").ok(),
                        x: p.get("x").ok(),
                        y: p.get("y").ok(),
                        width: p.get("width").unwrap_or(230.0),
                        height: p.get("height").unwrap_or(240.0),
                        draggable: p.get("draggable").unwrap_or(true),
                        close_on_click_outside: p.get("close_on_click_outside").unwrap_or(true),
                        on_close: p.get("on_close").ok(),
                        on_move: p.get("on_move").ok(),
                    }
                } else {
                    PopupConfig::default()
                };

                ElementKind::ColorPicker {
                    label: cp_tbl.get("label").unwrap_or_default(),
                    color: self.parse_color(&c_tbl).unwrap_or(Color::WHITE),
                    popup,
                    on_change: cp_tbl.get("on_change").ok(),
                    on_toggle: cp_tbl.get("on_toggle").ok(),
                }
            } else if let Ok(combo_tbl) = kind_tbl.get::<Table>("ComboBox") {
                let items = combo_tbl.get::<Vec<String>>("items").unwrap_or_default();
                let selected_index = combo_tbl.get::<usize>("selected_index").unwrap_or(0);
                let is_open = combo_tbl.get::<bool>("is_open").unwrap_or(false);
                ElementKind::ComboBox {
                    label: combo_tbl.get("label").unwrap_or_default(),
                    items,
                    selected_index,
                    is_open,
                    on_select: combo_tbl.get("on_select").ok(),
                    on_toggle: combo_tbl.get("on_toggle").ok(),
                }
            } else if let Ok(list_tbl) = kind_tbl.get::<Table>("SelectableList") {
                let items = list_tbl.get::<Vec<String>>("items").unwrap_or_default();
                let selected_index = list_tbl.get::<Option<usize>>("selected_index").ok().flatten();
                ElementKind::SelectableList {
                    items,
                    selected_index,
                    on_select: list_tbl.get("on_select").ok(),
                }
            } else if let Ok(listbox_tbl) = kind_tbl.get::<Table>("ListBox") {
                let items = listbox_tbl.get::<Vec<String>>("items").unwrap_or_default();
                let selected_index = listbox_tbl.get::<Option<usize>>("selected_index").ok().flatten();
                let visible_items = listbox_tbl.get::<usize>("visible_items").unwrap_or(5);
                ElementKind::ListBox {
                    label: listbox_tbl.get("label").unwrap_or_default(),
                    items,
                    selected_index,
                    visible_items,
                    on_select: listbox_tbl.get("on_select").ok(),
                }
            } else if let Ok(tt_tbl) = kind_tbl.get::<Table>("Tooltip") {
                ElementKind::Tooltip {
                    text: tt_tbl.get("text").unwrap_or_default(),
                    is_visible: tt_tbl.get("is_visible").unwrap_or(true),
                }
            } else if let Ok(tree_tbl) = kind_tbl.get::<Table>("TreeView") {
                let mut items = Vec::new();
                if let Ok(items_tbl) = tree_tbl.get::<Table>("items") {
                    for val in items_tbl.sequence_values::<Table>() {
                        if let Ok(item_t) = val {
                            items.push(self.parse_tree_node_item(&item_t));
                        }
                    }
                }
                ElementKind::TreeView {
                    items,
                    on_toggle: tree_tbl.get("on_toggle").ok(),
                    on_select: tree_tbl.get("on_select").ok(),
                }
            } else if let Ok(inp_tbl) = kind_tbl.get::<Table>("InputText") {
                ElementKind::InputText {
                    label: inp_tbl.get("label").unwrap_or_default(),
                    value: inp_tbl.get("value").unwrap_or_default(),
                    placeholder: inp_tbl.get("placeholder").unwrap_or_default(),
                    is_focused: inp_tbl.get("is_focused").unwrap_or(false),
                    cursor_pos: inp_tbl.get("cursor_pos").unwrap_or(0),
                    on_change: inp_tbl.get("on_change").ok(),
                }
            } else if let Ok(num_tbl) = kind_tbl.get::<Table>("InputNumber") {
                ElementKind::InputNumber {
                    label: num_tbl.get("label").unwrap_or_default(),
                    value: num_tbl.get("value").unwrap_or(0.0),
                    step: num_tbl.get("step").unwrap_or(1.0),
                    min: num_tbl.get("min").ok(),
                    max: num_tbl.get("max").ok(),
                    format: num_tbl.get("format").unwrap_or_else(|_| "%.0f".to_string()),
                    on_change: num_tbl.get("on_change").ok(),
                }
            } else if let Ok(sep_tbl) = kind_tbl.get::<Table>("Separator") {
                ElementKind::Separator {
                    label: sep_tbl.get("label").ok(),
                }
            } else if let Ok(pop_tbl) = kind_tbl.get::<Table>("Popup") {
                let popup = PopupConfig {
                    is_open: pop_tbl.get("is_open").unwrap_or(false),
                    title: pop_tbl.get("title").ok(),
                    x: pop_tbl.get("x").ok(),
                    y: pop_tbl.get("y").ok(),
                    width: pop_tbl.get("width").unwrap_or(240.0),
                    height: pop_tbl.get("height").unwrap_or(200.0),
                    draggable: pop_tbl.get("draggable").unwrap_or(true),
                    close_on_click_outside: pop_tbl.get("close_on_click_outside").unwrap_or(true),
                    on_close: pop_tbl.get("on_close").ok(),
                    on_move: pop_tbl.get("on_move").ok(),
                };
                ElementKind::Popup(popup)
            } else if let Ok(tbl_tbl) = kind_tbl.get::<Table>("Table") {
                let headers = tbl_tbl.get::<Vec<String>>("headers").unwrap_or_default();
                let rows = tbl_tbl.get::<Vec<Vec<String>>>("rows").unwrap_or_default();
                ElementKind::Table { headers, rows }
            } else if let Ok(custom_tbl) = kind_tbl.get::<Table>("Custom") {
                let type_name: String = custom_tbl.get("type_name").unwrap_or_default();
                if let Some(widget) = self.custom_registry.get_widget(&type_name) {
                    ElementKind::Widget(widget)
                } else {
                    let payload_val: Value = custom_tbl.get("payload").unwrap_or(Value::Nil);
                    let json_payload: serde_json::Value = self.lua.from_value(payload_val).unwrap_or(serde_json::Value::Null);
                    let renderer = self.custom_registry.get(&type_name);
                    ElementKind::Custom {
                        type_name,
                        payload: json_payload,
                        renderer,
                    }
                }
            } else {
                ElementKind::Container
            }
        } else {
            ElementKind::Container
        };

        let mut children = Vec::new();
        if let Ok(children_tbl) = tbl.get::<Table>("children") {
            for val in children_tbl.sequence_values::<Table>() {
                if let Ok(child_tbl) = val {
                    children.push(self.parse_ui_node(&child_tbl)?);
                }
            }
        }

        let flags_val: u32 = tbl.get("flags").unwrap_or(0);
        Ok(UiNode {
            id,
            class_name,
            draggable: tbl.get("draggable").unwrap_or(false),
            resizable: tbl.get("resizable").unwrap_or(false),
            flags: crate::tree::node::WindowFlags(flags_val),
            min_width: tbl.get("min_width").unwrap_or(80.0),
            min_height: tbl.get("min_height").unwrap_or(60.0),
            on_resize: tbl.get("on_resize").ok(),
            style,
            kind,
            children,
        })
    }
}
