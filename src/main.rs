use eframe::egui;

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
        }
    }
}

impl eframe::App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
                    ui.selectable_value(&mut self.tool, Tool::Select, "↗ Select");
                    ui.selectable_value(&mut self.tool, Tool::Box, "⬜ Box");
                    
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

            // 1. Handle Panning
            // Right mouse always pans
            if response.dragged_by(egui::PointerButton::Secondary) {
                self.pan += response.drag_delta();
            }
            // Left mouse pans if in Pan tool
            if self.tool == Tool::Pan && response.dragged_by(egui::PointerButton::Primary) {
                self.pan += response.drag_delta();
            }

            // 2. Handle Box Drawing (Left Mouse Button)
            let pointer_pos = response.interact_pointer_pos();
            
            if self.tool == Tool::Box {
                if let Some(mouse_pos) = pointer_pos {
                     let world_pos = mouse_pos - self.pan;

                     if response.drag_started_by(egui::PointerButton::Primary) {
                         self.current_box_start = Some(world_pos);
                     }
                }
                
                if response.drag_stopped_by(egui::PointerButton::Primary) && self.current_box_start.is_some() {
                     if let Some(start) = self.current_box_start {
                         if let Some(mouse_pos) = pointer_pos {
                             let end = mouse_pos - self.pan;
                             let rect = egui::Rect::from_two_pos(start, end);
                             // precise sizing check?
                             if rect.width() > 1.0 && rect.height() > 1.0 {
                                 self.boxes.push(rect);
                             }
                         }
                     }
                     self.current_box_start = None;
                }
            } else {
                // If we switched tools while drawing, cancel
                self.current_box_start = None;
            }

            // 3. Render
            
            // Draw a faint grid to show movement
            let grid_size = 50.0;
            let scroll_offset = self.pan;
            let visible_rect = ui.clip_rect(); // Use clip_rect to know what's visible
            
            // Background grid: just iterate over screen coordinates and apply offset modulo
            // Start x: modulo of pan.x
            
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
            // World Rect -> Screen Rect: Rect.translate(Pan)
            let stroke = egui::Stroke::new(2.0, ui.visuals().text_color());
            
            for box_rect in &self.boxes {
                let screen_rect = box_rect.translate(self.pan);
                // Only draw if visible? Optimization optional for now.
                painter.rect_stroke(screen_rect, 0.0, stroke);
            }

            // Draw current box being dragged
            if let Some(start) = self.current_box_start {
                if let Some(mouse_pos) = ctx.pointer_latest_pos() {
                    // We use the raw mouse pos here for the 'end' so it feels responsive
                    // But we need to ensure consistency. 
                    // 'start' is World. 'mouse_pos' is Screen.
                    // Screen Start = Start + Pan
                    let screen_start = start + self.pan;
                    let screen_rect = egui::Rect::from_two_pos(screen_start, mouse_pos);
                    
                    painter.rect_stroke(screen_rect, 0.0, egui::Stroke::new(1.0, ui.visuals().warn_fg_color));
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
                ui.label(format!("Pan: {:.1}, {:.1}", self.pan.x, self.pan.y));
            });
    }
}
