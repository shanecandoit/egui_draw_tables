use eframe::egui;
use std::collections::HashSet;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([800.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Infinite Canvas",
        options,
        Box::new(|cc| {
            Ok(Box::new(MyApp::new(cc)))
        }),
    )
}

#[derive(PartialEq, Eq)]
enum Tool {
    Pan,
    Select,
    Box,
}

struct MyApp {
    boxes: Vec<egui::Rect>,
    /// Pan offset: Screen = World + Pan
    pan: egui::Vec2,
    /// World position where the current box started
    current_box_start: Option<egui::Pos2>,
    /// We can query ctx.style().visuals.dark_mode, but let's keep a local toggle state if we want to force it
    /// Or just toggle the global style.
    dark_mode: bool,
    tool: Tool,
    
    // Selection state
    selected_indices: HashSet<usize>,
    selection_start: Option<egui::Pos2>,
    
    // Drag/Move state
    is_dragging_box: bool,
    drag_start: Option<egui::Pos2>,
}

impl MyApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Initialize with dark mode mainly because the prompt asked for "dark mode tool bar"
        // implying control over it.
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        
        Self {
            boxes: vec![
                egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(150.0, 100.0)),
            ],
            pan: egui::Vec2::ZERO,
            current_box_start: None,
            dark_mode: true,
            tool: Tool::Box,
            selected_indices: HashSet::new(),
            selection_start: None,
            is_dragging_box: false,
            drag_start: None,
        }
    }
}

impl eframe::App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // --- Hotkeys ---
        if ctx.input(|i| i.key_pressed(egui::Key::Num1)) {
            self.tool = Tool::Select;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Num2)) {
            self.tool = Tool::Box;
        }

        // --- Toolbar ---
        let toolbar_width = 300.0;
        let toolbar_rect = egui::Rect::from_min_size(
             ctx.screen_rect().center_top() + egui::vec2(-toolbar_width / 2.0, 10.0), 
             egui::vec2(toolbar_width, 40.0)
        );
        
        egui::Window::new("Toolbar")
            .fixed_rect(toolbar_rect)
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tool, Tool::Pan, "✋ Pan");
                    ui.selectable_value(&mut self.tool, Tool::Select, "↗ Select (1)");
                    ui.selectable_value(&mut self.tool, Tool::Box, "⬜ Box (2)");
                    
                    ui.separator();
                    
                    if ui.button(if self.dark_mode { "☀" } else { "🌙" }).clicked() {
                         self.dark_mode = !self.dark_mode;
                         if self.dark_mode {
                             ctx.set_visuals(egui::Visuals::dark());
                         } else {
                             ctx.set_visuals(egui::Visuals::light());
                         }
                    }
                });
            });

        // --- Central Canvas ---
        egui::CentralPanel::default().show(ctx, |ui| {
            // We want a canvas that fills the available space
            let (response, painter) = ui.allocate_painter(ui.available_size_before_wrap(), egui::Sense::drag());
            
            let pointer_pos = response.interact_pointer_pos();

            // 1. Handle Panning
            // Right mouse always pans
            if response.dragged_by(egui::PointerButton::Secondary) {
                self.pan += response.drag_delta();
            }
            // Left mouse pans if in Pan tool
            if self.tool == Tool::Pan && response.dragged_by(egui::PointerButton::Primary) {
                self.pan += response.drag_delta();
            }

            // 2. Handle Tools (Box & Select)
            if self.tool == Tool::Box {
                if let Some(mouse_pos) = pointer_pos {
                     let world_pos = mouse_pos - self.pan;

                     if response.drag_started_by(egui::PointerButton::Primary) {
                         self.current_box_start = Some(world_pos);
                         // Deselect when starting to draw a new box?
                         self.selected_indices.clear();
                     }
                }
                
                if response.drag_stopped_by(egui::PointerButton::Primary) && self.current_box_start.is_some() {
                     if let Some(start) = self.current_box_start {
                         if let Some(mouse_pos) = pointer_pos {
                             let end = mouse_pos - self.pan;
                             let rect = egui::Rect::from_two_pos(start, end);
                             if rect.width() > 1.0 && rect.height() > 1.0 {
                                 self.boxes.push(rect);
                             }
                         }
                     }
                     self.current_box_start = None;
                }
            } else if self.tool == Tool::Select {
                if let Some(mouse_pos) = pointer_pos {
                    let world_pos = mouse_pos - self.pan;
                    
                    // --- Hit Testing ---
                    // Find the top-most box under the cursor
                    // We check edges first, then bodies
                    let mut hovered_box = None; // (index, is_edge)
                    let margin = 5.0; // Margin for edge detection

                    for (i, box_rect) in self.boxes.iter().enumerate().rev() {
                         let rect = *box_rect;
                         let expanded = rect.expand(margin);
                         let shrunk = rect.shrink(margin);

                         if expanded.contains(world_pos) {
                             if !shrunk.contains(world_pos) {
                                 // On edge
                                 hovered_box = Some((i, true));
                                 break;
                             } else if rect.contains(world_pos) {
                                 // On body
                                 if hovered_box.is_none() {
                                      hovered_box = Some((i, false));
                                      // Don't break yet, finding edge of another box on top > body of this box?
                                      // Actually, simplified logic: Topmost box wins. 
                                      // If we stand on body of top box, we hit body. 
                                      break; 
                                 }
                             }
                         }
                    }

                    // --- Cursor Logic ---
                    if !self.is_dragging_box && self.selection_start.is_none() {
                         if let Some((idx, is_edge)) = hovered_box {
                             if is_edge {
                                 ctx.set_cursor_icon(egui::CursorIcon::Move);
                             } else if self.selected_indices.contains(&idx) {
                                 // Body of selected box
                                 ctx.set_cursor_icon(egui::CursorIcon::Move);
                             }
                         }
                    } else if self.is_dragging_box {
                        ctx.set_cursor_icon(egui::CursorIcon::Move);
                    }

                    // --- Interaction Logic ---
                    if response.drag_started_by(egui::PointerButton::Primary) {
                        if let Some((idx, is_edge)) = hovered_box {
                            let is_selected = self.selected_indices.contains(&idx);
                            
                            // Condition to start moving:
                            // 1. Click on Edge (regardless of selection)
                            // 2. Click on Body of ALREADY selected box
                            if is_edge || is_selected {
                                self.is_dragging_box = true;
                                self.drag_start = Some(world_pos);
                                
                                // If not selected (clicked edge of unselected), select it
                                // If shift is properly handled, we might want to add to selection?
                                // For now, if unselected, just select it exclusively or add if shift?
                                // Prompt said: "if i hover over the edge of a non selected box my mouse turns into a move cursor."
                                // implying we can move it. Usually moving implies selecting.
                                if !is_selected {
                                     if !ctx.input(|i| i.modifiers.shift) {
                                         self.selected_indices.clear();
                                     }
                                     self.selected_indices.insert(idx);
                                }
                            } else {
                                // Clicked on body of unselected box -> Start marquee
                                self.selection_start = Some(world_pos);
                                if !ctx.input(|i| i.modifiers.shift) {
                                    self.selected_indices.clear();
                                }
                            }
                        } else {
                            // Clicked on empty space -> Start marquee
                            self.selection_start = Some(world_pos);
                            if !ctx.input(|i| i.modifiers.shift) {
                                self.selected_indices.clear();
                            }
                        }
                    }
                    
                    // --- Dragging Action ---
                    if self.is_dragging_box {
                        if response.dragged_by(egui::PointerButton::Primary) {
                            let delta = response.drag_delta();
                            for idx in &self.selected_indices {
                                if let Some(rect) = self.boxes.get_mut(*idx) {
                                    *rect = rect.translate(delta);
                                }
                            }
                        }
                    }
                }
                
                // Stop dragging
                if response.drag_stopped_by(egui::PointerButton::Primary) {
                    self.is_dragging_box = false;
                    self.drag_start = None;
                    
                    // Marquee logic
                    if self.selection_start.is_some() {
                         // Finalize selection
                         if let Some(start) = self.selection_start {
                             if let Some(mouse_pos) = pointer_pos {
                                 let end = mouse_pos - self.pan;
                                 let selection_rect = egui::Rect::from_two_pos(start, end);
                                 
                                 // Find intersecting boxes
                                 for (i, box_rect) in self.boxes.iter().enumerate() {
                                     if selection_rect.intersects(*box_rect) {
                                         self.selected_indices.insert(i);
                                     }
                                 }
                             }
                         }
                         self.selection_start = None;
                    }
                }
            } else {
                // If we switched tools while interacting, cancel
                self.current_box_start = None;
                self.selection_start = None;
                self.is_dragging_box = false;
            }

            // 3. Render
            
            // Draw a faint grid
            let grid_size = 50.0;
            let scroll_offset = self.pan;
            let visible_rect = ui.clip_rect(); // Use clip_rect to know what's visible
            
            let grid_color = ui.visuals().weak_text_color().linear_multiply(0.2);
            let grid_stroke = egui::Stroke::new(1.0, grid_color);
            
            // Vertical lines
            let start_x = (scroll_offset.x % grid_size) - grid_size;
            let mut x = start_x;
            while x < visible_rect.max.x {
                painter.line_segment(
                    [egui::pos2(x, visible_rect.min.y), egui::pos2(x, visible_rect.max.y)],
                    grid_stroke,
                );
                x += grid_size;
            }

            // Horizontal lines
            let start_y = (scroll_offset.y % grid_size) - grid_size;
            let mut y = start_y;
            while y < visible_rect.max.y {
                 painter.line_segment(
                    [egui::pos2(visible_rect.min.x, y), egui::pos2(visible_rect.max.x, y)],
                    grid_stroke,
                );
                y += grid_size;
            }

            // Draw all existing boxes
            let selection_bounds = self.draw_boxes(ui, &painter);

            // Draw dashed rectangle around selection if multiple items selected
            self.draw_selection_group(&painter, selection_bounds);

            // Draw current box being dragged
            if let Some(start) = self.current_box_start {
                if let Some(mouse_pos) = ctx.pointer_latest_pos() {
                    let screen_start = start + self.pan;
                    let screen_rect = egui::Rect::from_two_pos(screen_start, mouse_pos);
                    painter.rect_stroke(screen_rect, 0.0, egui::Stroke::new(1.0, ui.visuals().warn_fg_color));
                }
            }
            
            // Draw current selection rect
            if let Some(start) = self.selection_start {
                 if let Some(mouse_pos) = ctx.pointer_latest_pos() {
                    let screen_start = start + self.pan;
                    let screen_rect = egui::Rect::from_two_pos(screen_start, mouse_pos);
                    
                    let fill_color = egui::Color32::from_rgba_unmultiplied(100, 150, 255, 50); // Semi-transparent blue
                    let stroke_color = egui::Color32::from_rgb(100, 150, 255);
                    
                    painter.rect(screen_rect, 0.0, fill_color, egui::Stroke::new(1.0, stroke_color));
                }
            }
        });

        // Debug Window
        egui::Window::new("Debug")
            .anchor(egui::Align2::RIGHT_BOTTOM, [-10.0, -10.0])
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(format!("FPS: {:.1}", 1.0 / ctx.input(|i| i.stable_dt)));
                ui.label(format!("Boxes: {}", self.boxes.len()));
                ui.label(format!("Selected: {}", self.selected_indices.len()));
                ui.label(format!("Pan: {:.1}, {:.1}", self.pan.x, self.pan.y));
            });
    }
}

impl MyApp {
    fn draw_boxes(&self, ui: &egui::Ui, painter: &egui::Painter) -> egui::Rect {
        let default_stroke = egui::Stroke::new(2.0, ui.visuals().text_color());
        let mut selection_bounds = egui::Rect::NOTHING;

        for (i, box_rect) in self.boxes.iter().enumerate() {
            let screen_rect = box_rect.translate(self.pan);

            // Draw the box content/border itself
            painter.rect_stroke(screen_rect, 0.0, default_stroke);

            if self.selected_indices.contains(&i) {
                // Extend the selection bounds for the group dashed line
                selection_bounds = selection_bounds.union(screen_rect);

                // Draw individual selection border
                // Expand by a couple of pixels to draw "around" the box
                let selection_rect = screen_rect.expand(2.0);
                let selection_color = egui::Color32::from_rgba_unmultiplied(100, 150, 255, 128);
                painter.rect_stroke(selection_rect, 0.0, egui::Stroke::new(2.0, selection_color));
            }
        }
        selection_bounds
    }

    fn draw_selection_group(&self, painter: &egui::Painter, selection_bounds: egui::Rect) {
        if self.selected_indices.len() > 1 && selection_bounds.is_positive() {
            let margin = 5.0;
            let rect = selection_bounds.expand(margin);
            let stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(150, 200, 255));
            let dash_len = 5.0;
            let gap_len = 5.0;

            // Helper to draw dashed line
            let draw_dashed_line = |p1: egui::Pos2, p2: egui::Pos2| {
                let vec = p2 - p1;
                let len = vec.length();
                let dir = vec / len;
                let mut current_len = 0.0;

                while current_len < len {
                    let next_len = (current_len + dash_len).min(len);
                    painter.line_segment(
                        [p1 + dir * current_len, p1 + dir * next_len],
                        stroke,
                    );
                    current_len += dash_len + gap_len;
                }
            };

            // Draw 4 sides
            let min = rect.min;
            let max = rect.max;
            // Top
            draw_dashed_line(min, egui::pos2(max.x, min.y));
            // Right
            draw_dashed_line(egui::pos2(max.x, min.y), max);
            // Bottom
            draw_dashed_line(max, egui::pos2(min.x, max.y));
            // Left
            draw_dashed_line(egui::pos2(min.x, max.y), min);
        }
    }
}

