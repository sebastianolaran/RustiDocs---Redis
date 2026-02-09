// ────────────────────────────────────────────────────────────────
//  MÓDULO: ui
//
//  • Maneja toda la parte visual (egui) + sincroniza Net ↔️ Estado.
//  • Incluye:
//      – creación de documento con nombre personalizado
//      – edición de nombre mientras el doc es “nuevo”
//      – botón 💾 Guardar que emite CrearDoc o los Edit* pendientes
//      – colas de cambios (texto y cálculo)
// ────────────────────────────────────────────────────────────────

use std::path::PathBuf;
use std::{collections::VecDeque, time::Duration};

use eframe::egui;
use rand::seq::IndexedRandom;
use shared::cluster_map::ClusterMap;
use shared::eventos::{LoginFail, LoginOk, SolicitarGeneracionIA, ValidarCredenciales};
use shared::{documentos::TipoDoc, protocolo_resp::ValorRESP};

const KEY_CATALOGO_DOCS: &str = "catalogo-docs";
const KEY_USUARIOS: &str = "usuarios";
const RUTA_USUARIOS: &str = "front/src/app/users.txt";
const RUTA_CONFIG: &str = "front/src/config/redis.conf";

//Estructura de datos del estado de la UI
use super::{estado::*, events::*, net::Net};

pub struct FrontApp {
    net: Net,
    st: FrontState,
    log: VecDeque<String>,
    tmp_new_name: String,
    cluster_map: ClusterMap,
    login_user: String,
    login_pass: String,
    last_was_connected: bool,
    // Campos para AI
    ai_prompt: String,
    selected_text: String,
    selected_range: (usize, usize, usize, usize),
    ai_mode: AiMode,
    respuesta_ia_pendiente: Option<String>,
}

#[derive(Clone, PartialEq)]
enum AiMode {
    Selection, // Modo texto seleccionado
    Document,  // Modo documento completo
}

impl FrontApp {
    pub fn new() -> Self {
        let mut cluster_map = ClusterMap::new("front".to_string());
        cluster_map.cargar_desde_configuracion(RUTA_CONFIG);

        let mut base_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        base_path.pop();
        let full_path = base_path.join(RUTA_USUARIOS);

        if !full_path.exists() {
            eprintln!(
                "El archivo de usuarios no existe en la ruta: {:?}",
                full_path
            );
        }

        Self {
            net: Net::new(),
            st: FrontState::new(),
            log: VecDeque::new(),
            tmp_new_name: String::new(),
            cluster_map,
            login_user: String::new(),
            login_pass: String::new(),
            last_was_connected: false,
            // Campos para AI
            ai_prompt: String::new(),
            selected_text: String::new(),
            selected_range: (0, 0, 0, 0),
            ai_mode: AiMode::Selection,
            respuesta_ia_pendiente: None,
        }
    }
}

//Helper para enviar eventos al servidor
impl FrontApp {
    fn send(&mut self, ev: EventOut) {
        let (chan, payload) = ev.into_publish();
        self.net.publish(&chan, &payload);
    }
}

//Bloques de la UI
impl FrontApp {
    fn header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("hdr").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let addrs = self.cluster_map.obtener_direcciones_nodos();
                let fallback = "127.0.0.1:7878".to_string();
                let random_addr = addrs.choose(&mut rand::rng()).unwrap_or(&fallback);

                if ui.button("Conectar").clicked() {
                    if self.net.connect(random_addr).is_ok() {
                        self.st.status = "Conectado".into();
                        self.last_was_connected = true;
                        self.net.send_array(&["SUBSCRIBE", KEY_USUARIOS]);
                    } else {
                        self.st.status = "Error TLS".into();
                    }
                }

                if ui.button("Desconectar").clicked() {
                    self.net.disconnect();
                    self.last_was_connected = false;
                    self.st.status = "Desconectado".into();
                }
                ui.label(&self.st.status);

                if !self.st.user.is_empty() {
                    ui.separator();
                    ui.label(format!("Usuario: {}", self.st.user));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.st.user.is_empty() && ui.button("Salir").clicked() {
                        self.net.disconnect();
                        self.st.user = "anon".to_owned();
                        self.st.screen = Screen::Login;
                        self.st.status = "Desconectado".into();
                    }
                });
            });
        });
    }

    //Sidebar con categorías de documentos
    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("side")
            .min_width(120.0)
            .show(ctx, |ui| {
                ui.heading("Categoría");
                if ui
                    .selectable_label(self.st.filtro == Some(DocumentType::Text), "Texto")
                    .clicked()
                {
                    self.st.filtro = Some(DocumentType::Text);
                }
                if ui
                    .selectable_label(self.st.filtro == Some(DocumentType::Spreadsheet), "Cálculo")
                    .clicked()
                {
                    self.st.filtro = Some(DocumentType::Spreadsheet);
                }
            });
    }

    //Lista de documentos disponibles
    fn catalogo(&mut self, ctx: &egui::Context) {
        let docs = self.st.catalogo.clone();
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Documentos Disponibles");
            ui.add_space(10.0);

            for nombre in docs {
                let is_calc = nombre.ends_with(".calc");
                if let Some(f) = self.st.filtro {
                    if (f == DocumentType::Text && is_calc)
                        || (f == DocumentType::Spreadsheet && !is_calc)
                    {
                        continue;
                    }
                }
                if ui.button(format!("• {nombre}")).clicked() {
                    self.open_doc(nombre.clone(), is_calc);
                }
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label("Nuevo nombre:");
                ui.text_edit_singleline(&mut self.tmp_new_name);
                if ui.button("Crear Texto").clicked() && !self.tmp_new_name.is_empty() {
                    self.crear_doc(false);
                }
                if ui.button("Crear Cálculo").clicked() && !self.tmp_new_name.is_empty() {
                    self.crear_doc(true);
                }
            });
        });
    }

    //Editor de documentos
    fn editor(&mut self, ctx: &egui::Context, name: &str, kind: DocumentType) {
        egui::TopBottomPanel::top("bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("← Atrás").clicked() {
                    self.net.send_array(&["UNSUBSCRIBE", name]);
                    self.net.send_array(&["UNSUBSCRIBE", "ia"]);
                    self.send(EventOut::LeaveDoc {
                        user: self.st.user.clone(),
                        doc: name.into(),
                    });
                    self.st.screen = Screen::DocumentList;
                    self.st.doc_texto = None;
                    self.st.doc_calc = None;
                }

                if self.st.doc_nuevo {
                    let mut tmp = name.to_string();
                    if ui
                        .add(egui::TextEdit::singleline(&mut tmp).desired_width(180.0))
                        .lost_focus()
                        && !tmp.trim().is_empty()
                    {
                        self.st.screen = Screen::DocumentEditor {
                            name: tmp.clone(),
                            kind,
                        };
                    }
                } else {
                    ui.label(format!("Editando: {name}"));
                }

                ui.separator();
                ui.label(format!("Usuarios: {}", self.st.colaboradores.join(", ")));

                if ui.button("💾 Guardar").clicked() {
                    self.guardar(name, kind);
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| match kind {
            DocumentType::Text => {
                self.edit_text(ui);

                ui.separator();
                ui.heading("Asistente AI");

                if let Some(respuesta) = &self.respuesta_ia_pendiente {
                    let respuesta_clon = respuesta.clone();

                    ui.separator();
                    ui.heading("Respuesta de IA pendiente");
                    ui.label("Respuesta recibida:");

                    let mut texto_respuesta = respuesta_clon.clone();

                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut texto_respuesta)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(8)
                                    .font(egui::TextStyle::Monospace),
                            );
                        });

                    ui.horizontal(|ui| {
                        if ui.button("✅ Guardar").clicked() {
                            if let Some(doc) = self.st.doc_texto.as_mut() {
                                match self.ai_mode {
                                    AiMode::Selection => {
                                        let (fila_inicio, col_inicio, fila_fin, col_fin) =
                                            self.selected_range;
                                        let linea_vacia = "".to_string();
                                        let nuevas_lineas: Vec<String> =
                                            respuesta_clon.lines().map(|l| l.to_string()).collect();

                                        if fila_inicio == fila_fin {
                                            if let Some(linea) = doc.lineas.get_mut(fila_inicio) {
                                                let inicio = linea
                                                    .chars()
                                                    .take(col_inicio)
                                                    .collect::<String>();
                                                let fin =
                                                    linea.chars().skip(col_fin).collect::<String>();
                                                let reemplazo = nuevas_lineas.join("\n");
                                                *linea = format!("{}{}{}", inicio, reemplazo, fin);
                                                self.st.pendientes_texto.insert(fila_inicio);
                                            }
                                        } else {
                                            if let Some(linea) = doc.lineas.get_mut(fila_inicio) {
                                                let inicio = linea
                                                    .chars()
                                                    .take(col_inicio)
                                                    .collect::<String>();
                                                let reemplazo_primera =
                                                    nuevas_lineas.first().unwrap_or(&linea_vacia);
                                                *linea = format!("{}{}", inicio, reemplazo_primera);
                                                self.st.pendientes_texto.insert(fila_inicio);
                                            }
                                            if let Some(linea) = doc.lineas.get_mut(fila_fin) {
                                                let fin =
                                                    linea.chars().skip(col_fin).collect::<String>();
                                                let reemplazo_ultima =
                                                    nuevas_lineas.last().unwrap_or(&linea_vacia);
                                                *linea = format!("{}{}", reemplazo_ultima, fin);
                                                self.st.pendientes_texto.insert(fila_fin);
                                            }
                                            if fila_fin > fila_inicio + 1 {
                                                for _ in (fila_inicio + 1)..fila_fin {
                                                    doc.lineas.remove(fila_inicio + 1);
                                                    self.st
                                                        .pendientes_texto
                                                        .remove(&(fila_inicio + 1));
                                                }
                                            }
                                            if nuevas_lineas.len() > 2 {
                                                for (i, l) in nuevas_lineas
                                                    .iter()
                                                    .skip(1)
                                                    .take(nuevas_lineas.len() - 2)
                                                    .enumerate()
                                                {
                                                    doc.lineas
                                                        .insert(fila_inicio + 1 + i, l.clone());
                                                    self.st
                                                        .pendientes_texto
                                                        .insert(fila_inicio + 1 + i);
                                                }
                                            }
                                        }
                                    }
                                    AiMode::Document => {
                                        self.st.pendientes_texto.clear();

                                        let nuevas_lineas: Vec<String> =
                                            respuesta_clon.lines().map(|l| l.to_string()).collect();

                                        let old_len = doc.lineas.len();
                                        let new_len = nuevas_lineas.len();
                                        let final_len = old_len.max(new_len);

                                        let nuevas_final: Vec<String> = (0..final_len)
                                            .map(|i| {
                                                nuevas_lineas.get(i).cloned().unwrap_or_default()
                                            })
                                            .collect();

                                        doc.lineas = nuevas_final;

                                        for i in 0..doc.lineas.len() {
                                            self.st.pendientes_texto.insert(i);
                                        }

                                        self.log.push_back(
                                            "Documento completo reemplazado por respuesta de IA"
                                                .to_string(),
                                        );
                                    }
                                }
                            }
                            self.respuesta_ia_pendiente = None;
                        }
                        if ui.button("❌ Descartar").clicked() {
                            self.respuesta_ia_pendiente = None;
                            self.log.push_back("Respuesta de IA descartada".to_string());
                        }
                    });
                    ui.separator();
                }

                ui.horizontal(|ui| {
                    ui.label("Modo:");
                    ui.selectable_value(&mut self.ai_mode, AiMode::Selection, "Texto seleccionado");
                    ui.selectable_value(&mut self.ai_mode, AiMode::Document, "Documento completo");
                });

                match self.ai_mode {
                    AiMode::Selection => {
                        ui.horizontal(|ui| {
                            ui.label("Texto seleccionado:");
                        });
                        if !self.selected_text.is_empty() {
                            ui.label(format!("Texto a procesar: '{}'", self.selected_text));
                            ui.label("💡 Consejo: Selecciona texto en el editor");
                        } else {
                            ui.label("💡 Selecciona texto en el editor");
                        }
                    }
                    AiMode::Document => {
                        ui.label("Se aplicará al documento completo");
                    }
                }

                ui.add_space(8.0);
                ui.label("Prompt:");
                ui.add(
                    egui::TextEdit::multiline(&mut self.ai_prompt)
                        .desired_width(f32::INFINITY)
                        .desired_rows(3)
                        .font(egui::TextStyle::Monospace),
                );

                if ui.button("Solicitar AI").clicked() && !self.ai_prompt.trim().is_empty() {
                    let selected_text = match self.ai_mode {
                        AiMode::Selection => {
                            if !self.selected_text.trim().is_empty() {
                                self.selected_text.to_string()
                            } else {
                                String::from("")
                            }
                        }
                        AiMode::Document => self
                            .st
                            .doc_texto
                            .as_ref()
                            .map(|doc| doc.lineas.join("\n"))
                            .unwrap_or(String::from("")),
                    };

                    let evento = SolicitarGeneracionIA::new(
                        name.to_string(),
                        self.st.user.clone(),
                        self.ai_prompt.clone(),
                        selected_text,
                    );

                    self.net.publish("ia", &evento.serializar());
                    self.log.push_back("Solicitud AI enviada".to_string());
                    self.ai_prompt.clear();
                }
            }
            DocumentType::Spreadsheet => self.edit_calc(ui),
        });
    }

    fn login_screen(&mut self, ctx: &egui::Context) {
        use egui::{Frame, Rect, Vec2};

        egui::CentralPanel::default().show(ctx, |ui| {
            let panel_size = Vec2::new(420.0, 340.0);
            let screen_rect = ui.max_rect();
            let center = screen_rect.center();
            let panel_rect = Rect::from_center_size(center, panel_size);

            ui.allocate_ui_at_rect(panel_rect, |ui| {
                Frame::none()
                    .fill(egui::Color32::from_rgb(40, 40, 40))
                    .rounding(egui::Rounding::same(18.0))
                    .stroke(egui::Stroke::new(
                        2.0,
                        egui::Color32::from_rgb(80, 120, 200),
                    ))
                    .inner_margin(egui::Margin::symmetric(40.0, 32.0))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.heading(egui::RichText::new("Login").color(egui::Color32::WHITE));
                            ui.add_space(16.0);

                            ui.add_space(8.0);

                            ui.label(egui::RichText::new("Usuario:").color(egui::Color32::WHITE));
                            ui.add_sized(
                                [300.0, 32.0],
                                egui::TextEdit::singleline(&mut self.login_user),
                            );
                            ui.label(
                                egui::RichText::new("Contraseña:").color(egui::Color32::WHITE),
                            );
                            ui.add_sized(
                                [300.0, 32.0],
                                egui::TextEdit::singleline(&mut self.login_pass).password(true),
                            );
                            ui.add_space(12.0);

                            if ui
                                .add_sized([300.0, 36.0], egui::Button::new("Entrar"))
                                .clicked()
                            {
                                if self.net.is_connected() {
                                    let evento = ValidarCredenciales::new(
                                        self.login_user.clone(),
                                        self.login_pass.clone(),
                                    );
                                    self.net.publish(KEY_USUARIOS, &evento.serializar());
                                } else {
                                    self.log.push_back("Debes conectarte primero".to_string());
                                }
                            }
                        });
                    });
            });
        });
    }
}

impl FrontApp {
    fn crear_doc(&mut self, es_calc: bool) {
        if es_calc && !self.tmp_new_name.ends_with(".calc") {
            self.tmp_new_name.push_str(".calc");
        }
        if !es_calc && !self.tmp_new_name.ends_with(".txt") {
            self.tmp_new_name.push_str(".txt");
        }

        let name = self.tmp_new_name.trim().to_string();
        self.tmp_new_name.clear();

        self.st.doc_nuevo = true;
        self.st.pendientes_texto.clear();
        self.st.pendientes_calc.clear();

        self.send(EventOut::NewDoc {
            user: self.st.user.clone(),
            name,
            typ: if es_calc {
                TipoDoc::Calculo
            } else {
                TipoDoc::Texto
            },
        });
        self.st.doc_nuevo = false;
    }

    fn open_doc(&mut self, nombre: String, es_calc: bool) {
        self.net.send_array(&["SUBSCRIBE", &nombre]);
        self.net.send_array(&["SUBSCRIBE", "ia"]);
        self.st.doc_calc = None;
        self.st.doc_texto = None;
        self.st.colaboradores.clear();

        self.send(EventOut::JoinDoc {
            user: self.st.user.clone(),
            doc: nombre.clone(),
        });

        self.st.screen = Screen::DocumentEditor {
            name: nombre,
            kind: if es_calc {
                DocumentType::Spreadsheet
            } else {
                DocumentType::Text
            },
        };
    }
}

impl FrontApp {
    fn edit_text(&mut self, ui: &mut egui::Ui) {
        if let Some(doc) = &mut self.st.doc_texto {
            let mut texto_plano = doc.lineas.join("\n");

            let respuesta = ui.add(
                egui::TextEdit::multiline(&mut texto_plano)
                    .desired_width(f32::INFINITY)
                    .desired_rows(20),
            );

            if let Some(state) = egui::TextEdit::load_state(ui.ctx(), respuesta.id) {
                if let Some(range) = state.cursor.char_range() {
                    let start = range.primary.index.min(range.secondary.index);

                    let end = range.primary.index.max(range.secondary.index);

                    if start != end {
                        let selected: String =
                            texto_plano.chars().skip(start).take(end - start).collect();

                        let (start_line, start_col) = char_index_to_line_col(&texto_plano, start);

                        let (end_line, end_col) = char_index_to_line_col(&texto_plano, end);

                        if self.ai_mode == AiMode::Selection {
                            self.selected_text = selected;
                            self.selected_range = (start_line, start_col, end_line, end_col);
                        }
                    }
                }
            }

            if respuesta.changed() {
                let nuevas_lineas: Vec<String> =
                    texto_plano.split('\n').map(|s| s.to_string()).collect();

                let empty = String::new();
                for i in 0..nuevas_lineas.len().max(doc.lineas.len()) {
                    let antes = doc.lineas.get(i).unwrap_or(&empty);
                    let despues = nuevas_lineas.get(i).unwrap_or(&empty);
                    if antes != despues {
                        self.st.pendientes_texto.insert(i);
                    }
                }

                doc.lineas = nuevas_lineas;
            }
        } else {
            println!("[DEBUG] No hay documento de texto cargado");
            ui.label("Cargando documento...");

            if ui.button("Cargar documento de prueba").clicked() {
                self.st.doc_texto = Some(shared::documentos::DocumentoTexto {
                    lineas: vec![
                        "Este es un documento de prueba".to_string(),
                        "Línea 2 del documento".to_string(),
                        "Línea 3 del documento".to_string(),
                    ],
                });
            }
        }
    }

    fn edit_calc(&mut self, ui: &mut egui::Ui) {
        if let Some(tab) = &mut self.st.doc_calc {
            let num_cols = tab.filas.first().map_or(0, |row| row.len());
            let available_width = ui.available_width();
            let cell_width = if num_cols > 0 {
                available_width / num_cols as f32 - 10.0
            } else {
                80.0
            };

            for r in 0..tab.filas.len() {
                ui.horizontal(|ui| {
                    for c in 0..tab.filas[r].len() {
                        let changed = ui
                            .add_sized(
                                [cell_width, 28.0],
                                egui::TextEdit::singleline(&mut tab.filas[r][c]),
                            )
                            .changed();
                        if changed {
                            let val = tab.filas[r][c].clone();
                            self.st.pendientes_calc.insert((r, c), val);
                        }
                    }
                });
            }
        }
    }
}

//Guardar cambios en documentos
impl FrontApp {
    fn guardar(&mut self, doc: &str, kind: DocumentType) {
        let eventos = match kind {
            DocumentType::Text => {
                if let Some(doc_texto) = self.st.doc_texto.as_mut() {
                    let mut ediciones: Vec<(usize, String)> = self
                        .st
                        .pendientes_texto
                        .iter()
                        .map(|&i| (i, doc_texto.lineas.get(i).cloned().unwrap_or_default()))
                        .collect();
                    ediciones.sort_by_key(|(i, _)| *i);

                    let eventos = vec![EventOut::EditText {
                        user: self.st.user.clone(),
                        doc: doc.to_string(),
                        ediciones,
                    }];
                    eventos
                } else {
                    vec![]
                }
            }
            DocumentType::Spreadsheet => {
                if let Some(tab) = self.st.doc_calc.as_mut() {
                    for r in 0..tab.filas.len() {
                        for c in 0..tab.filas[r].len() {
                            let cell = &mut tab.filas[r][c];
                            let trimmed = cell.trim_end();
                            if let Some(eq_idx) = trimmed.find('=') {
                                let expr = trimmed[..eq_idx].trim();
                                if !expr.is_empty() {
                                    if let Some(res) = eval_math_expr(expr) {
                                        *cell = format!("{}={}", expr, res);
                                        self.st.pendientes_calc.insert((r, c), cell.clone());
                                    }
                                }
                            } else if trimmed.ends_with('=') {
                                let expr = trimmed.trim_end_matches('=').trim();
                                if let Some(res) = eval_math_expr(expr) {
                                    *cell = format!("{}={}", expr, res);
                                    self.st.pendientes_calc.insert((r, c), cell.clone());
                                }
                            }
                        }
                    }
                }
                EventOut::edits_calc(&self.st.user, doc, &self.st.pendientes_calc)
            }
        };

        for ev in eventos {
            self.send(ev);
        }

        self.st.pendientes_texto.clear();
        self.st.pendientes_calc.clear();
    }
}

// Implementación de la aplicación eframe
impl eframe::App for FrontApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        for resp in self.net.drain() {
            match resp {
                ValorRESP::Integer(0) => {
                    continue;
                }
                ValorRESP::Integer(_) => {}
                ValorRESP::Array(items) => {
                    let primer_elemento: Option<&ValorRESP> = items.first();
                    if let Some(valor) = primer_elemento {
                        match valor {
                            ValorRESP::Array(_) => {
                                for respuesta in items {
                                    if let ValorRESP::Array(elementos) = respuesta {
                                        if let [
                                            ValorRESP::BulkString(prefijo_mensaje),
                                            ValorRESP::BulkString(nombre_canal),
                                            ValorRESP::Integer(_),
                                        ] = &elementos[..]
                                        {
                                            match prefijo_mensaje.as_str() {
                                                "subscribe" => {
                                                    if nombre_canal == KEY_CATALOGO_DOCS {
                                                        self.send(EventOut::Login {
                                                            user: self.st.user.clone(),
                                                        });
                                                    } else if nombre_canal != KEY_USUARIOS {
                                                        self.send(EventOut::JoinDoc {
                                                            user: self.st.user.clone(),
                                                            doc: nombre_canal.to_string(),
                                                        });
                                                    }
                                                }
                                                "unsubscribe" => {}
                                                _ => {}
                                            }
                                        }
                                    }
                                }
                            }
                            ValorRESP::BulkString(primer_valor_bulk_string) => {
                                if primer_valor_bulk_string == "message" && items.len() == 3 {
                                    if let ValorRESP::BulkString(mensaje_canal) = &items[2] {
                                        self.handle_payload(mensaje_canal)
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => self.log.push_back(format!("RESP raro: {resp:?}")),
            }
        }

        let current = self.st.screen.clone();
        self.header(ctx);
        match current {
            Screen::Login => self.login_screen(ctx),
            Screen::DocumentList => {
                self.sidebar(ctx);
                self.catalogo(ctx);
            }
            Screen::DocumentEditor { name, kind } => self.editor(ctx, &name, kind),
        }

        let is_connected = self.net.is_connected();

        if self.last_was_connected && !is_connected {
            self.st.status = " Conexión caída. Reintentando...".into();
            self.try_reconnect();
        }

        self.last_was_connected = is_connected;

        ctx.request_repaint_after(Duration::from_millis(50));
    }
}

impl FrontApp {
    fn try_reconnect(&mut self) -> bool {
        if let Some(ip_actual) = self.net.current_addr().cloned() {
            self.cluster_map
                .actualizar_estado_nodo(ip_actual.to_string(), false);
            self.log
                .push_back(format!("Nodo caído marcado como inactivo: {}", ip_actual));
        }

        if let Some(nodo) = self.cluster_map.obtener_nodo_aleatorio_del_cluster() {
            if self.net.connect(&nodo).is_ok() {
                self.st.status = "Conectado".into();
                self.net.send_array(&["SUBSCRIBE", KEY_CATALOGO_DOCS]);
                self.send(EventOut::Login {
                    user: self.st.user.clone(),
                });
                println!("Se reconecto a nodo : ${:}", nodo);
                return true;
            } else {
                self.cluster_map.actualizar_estado_nodo(nodo.clone(), false);
                self.st.status = format!("Falló reconexión con {}", nodo);
                self.log.push_back(format!("Nodo también falló: {}", nodo));
            }
        } else {
            self.st.status = "No hay nodos activos disponibles".into();
        }

        false
    }
}

//Parsear el payload recibido
impl FrontApp {
    fn handle_payload(&mut self, payload: &str) {
        println!("[DEBUG] Procesando payload: {}", payload);

        if let Some(tipo_evento) = shared::eventos::obtener_tipo_evento(payload) {
            println!("[DEBUG] Tipo de evento detectado: {}", tipo_evento);
            if tipo_evento == "RESPUESTA_IA" {
                println!("[DEBUG] Procesando respuesta de IA");
                println!("[DEBUG] Payload completo: {}", payload);

                if let Some(resp) = shared::eventos::RespuestaGeneracionIA::deserializar(payload) {
                    println!("[DEBUG] Respuesta de IA deserializada correctamente");
                    println!("[DEBUG] Usuario: {}", resp.usuario);
                    println!("[DEBUG] Prompt: {}", resp.prompt);
                    println!("[DEBUG] Texto respuesta: {}", resp.texto_respuesta);

                    if resp.usuario == self.st.user {
                        self.respuesta_ia_pendiente = Some(resp.texto_respuesta);
                        self.log.push_back(
                            "Respuesta de IA recibida - Revisa las opciones de guardar/descartar"
                                .to_string(),
                        );
                        println!("[DEBUG] Respuesta de IA guardada como pendiente");
                    }
                } else {
                    println!("[DEBUG] No se pudo deserializar la respuesta de IA");
                    println!("[DEBUG] Intentando parsear línea por línea:");
                    for (i, line) in payload.lines().enumerate() {
                        println!("[DEBUG] Línea {}: '{}'", i, line);
                    }
                }
                return;
            }
        }

        if let Some(login_ok) = LoginOk::deserializar(payload) {
            let mut credenciales_login_evento = login_ok.usuario.splitn(2, ':');
            let usuario = credenciales_login_evento.next().unwrap_or("").to_string();
            let password = credenciales_login_evento.next().unwrap_or("").to_string();

            if self.st.user == "anon" && usuario == self.login_user && password == self.login_pass {
                self.st.user = usuario.clone();
                self.net
                    .send_array(&["SUBSCRIBE", KEY_CATALOGO_DOCS, &usuario]);
                self.st.screen = Screen::DocumentList;
                self.login_user.clear();
                self.login_pass.clear();
                self.log.push_back("Login exitoso".to_string());
                return;
            } else {
                self.log.push_back(
                    "Credenciales del evento no coinciden con las ingresadas".to_string(),
                );
            }
        }
        if let Some(login_fail) = LoginFail::deserializar(payload) {
            self.log.push_back(format!(
                "Login fallido para usuario '{}'",
                login_fail.usuario
            ));
            return;
        }

        if let Some(evento) = parse_payload(payload) {
            println!("[DEBUG] Evento parseado: {:?}", evento);
            match evento {
                EventIn::DocYColabs {
                    texto,
                    calc,
                    colabs,
                } => {
                    println!(
                        "[DEBUG] Recibido DocYColabs - texto: {:?}, calc: {:?}",
                        texto.is_some(),
                        calc.is_some()
                    );
                    self.st.colaboradores = colabs;
                    let recien_entro = self.st.doc_texto.is_none() && self.st.doc_calc.is_none();
                    if recien_entro {
                        if let Some(doc) = texto {
                            self.st.doc_texto = Some(doc);
                            self.st.doc_calc = None;
                        }
                        if let Some(doc) = calc {
                            println!("[DEBUG] Cargando documento de cálculo");
                            self.st.doc_calc = Some(doc);
                            self.st.doc_texto = None;
                        }
                    }
                }
                EventIn::Catalog(cat) => {
                    println!("[DEBUG] Recibido catálogo con {} documentos", cat.len());
                    self.st.catalogo = cat;
                }
                EventIn::DocTexto(doc) => {
                    println!(
                        "[DEBUG] Recibido documento de texto con {} líneas",
                        doc.lineas.len()
                    );
                    self.st.doc_texto = Some(doc);
                    self.st.doc_calc = None;
                }
                EventIn::DocCalc(doc) => {
                    println!("[DEBUG] Recibido documento de cálculo");
                    self.st.doc_calc = Some(doc);
                    self.st.doc_texto = None;
                }
                EventIn::Colabs(colabs) => {
                    println!("[DEBUG] Recibidos colaboradores: {:?}", colabs);
                    self.st.colaboradores = colabs;
                }
            }
        } else {
            println!("[DEBUG] No se pudo parsear el payload: {}", payload);
        }
    }
}

fn eval_math_expr(expr: &str) -> Option<f64> {
    let expr = expr.replace(" ", "");
    eval_add_sub(&expr)
}

fn eval_add_sub(expr: &str) -> Option<f64> {
    let mut idx = 0;
    let mut acc = eval_mul_div(expr, &mut idx)?;
    while idx < expr.len() {
        let op = expr.chars().nth(idx)?;
        idx += 1;
        let rhs = eval_mul_div(&expr[idx..], &mut 0)?;
        if op == '+' {
            acc += rhs;
        } else if op == '-' {
            acc -= rhs;
        } else {
            return None;
        }
        idx += expr[idx..].find(['+', '-']).unwrap_or(expr.len() - idx);
    }
    Some(acc)
}

fn eval_mul_div(expr: &str, idx: &mut usize) -> Option<f64> {
    let mut acc = parse_number(expr, idx)?;
    while *idx < expr.len() {
        let op = expr.chars().nth(*idx)?;
        if op != '*' && op != '/' {
            break;
        }
        *idx += 1;
        let rhs = parse_number(expr, idx)?;
        if op == '*' {
            acc *= rhs;
        } else if op == '/' {
            acc /= rhs;
        }
    }
    Some(acc)
}

fn parse_number(expr: &str, idx: &mut usize) -> Option<f64> {
    let start = *idx;
    while *idx < expr.len()
        && (expr.chars().nth(*idx)?.is_ascii_digit() || expr.chars().nth(*idx)? == '.')
    {
        *idx += 1;
    }
    expr[start..*idx].parse().ok()
}

fn char_index_to_line_col(text: &str, char_index: usize) -> (usize, usize) {
    let mut line = 0;

    let col;

    let mut count = 0;

    for l in text.lines() {
        let line_len = l.chars().count() + 1;

        if count + line_len > char_index {
            col = char_index - count;

            return (line, col);
        }

        count += line_len;

        line += 1;
    }

    (line, 0)
}
