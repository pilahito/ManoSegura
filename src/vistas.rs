//! Vistas del panel sin ventana (offscreen): se ejecuta el dibujo de egui
//! sobre un contexto sin pantalla y se rasterizan los triángulos a JPG.
//! Lo que se ve es el panel real con el estado real de este equipo; sin
//! escritorio dirá «Sin lectura», no se simula hardware.
//!
//! El panel se puede generar en cualquier idioma con
//! [`guardar_vista_panel_idioma`] (p. ej. zh-CN y ja para verificar que
//! «简体中文» y «日本語» se renderizan con la fuente CJK del sistema);
//! forzar el idioma de la vista no toca la config del dueño.

use eframe::egui::{
    self,
    epaint::{ClippedPrimitive, Primitive, Vertex},
    ImageData, TextureId,
};
use std::collections::HashMap;
use std::path::Path;

use crate::idiomas::Idioma;
use crate::interfaz::Panel;

pub const ANCHO: u32 = 1440;
pub const ALTO: u32 = 960;

struct Textura {
    ancho: usize,
    alto: usize,
    pixeles: Vec<[u8; 4]>,
}

fn borde(a: egui::Pos2, b: egui::Pos2, x: f32, y: f32) -> f32 {
    (x - a.x) * (b.y - a.y) - (y - a.y) * (b.x - a.x)
}

fn triangulo(lienzo: &mut [[u8; 3]], vertices: [Vertex; 3], textura: &Textura, recorte: egui::Rect) {
    let [a, b, c] = vertices;
    let area = borde(b.pos, c.pos, a.pos.x, a.pos.y);
    if area.abs() < 0.00001 {
        return;
    }
    let min_x = a.pos.x.min(b.pos.x).min(c.pos.x).max(0.0).max(recorte.min.x).floor() as u32;
    let min_y = a.pos.y.min(b.pos.y).min(c.pos.y).max(0.0).max(recorte.min.y).floor() as u32;
    let max_x = (a.pos.x.max(b.pos.x).max(c.pos.x).min(ANCHO as f32).min(recorte.max.x).ceil() as u32).min(ANCHO);
    let max_y = (a.pos.y.max(b.pos.y).max(c.pos.y).min(ALTO as f32).min(recorte.max.y).ceil() as u32).min(ALTO);
    let ca = a.color.to_array();
    let cb = b.color.to_array();
    let cc = c.color.to_array();
    for y in min_y..max_y {
        for x in min_x..max_x {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            if px < recorte.min.x || py < recorte.min.y || px >= recorte.max.x || py >= recorte.max.y {
                continue;
            }
            let u = borde(b.pos, c.pos, px, py) / area;
            let v = borde(c.pos, a.pos, px, py) / area;
            let w = 1.0 - u - v;
            if u < 0.0 || v < 0.0 || w < 0.0 {
                continue;
            }
            let tx = (((u * a.uv.x + v * b.uv.x + w * c.uv.x) * textura.ancho as f32) as usize)
                .min(textura.ancho - 1);
            let ty = (((u * a.uv.y + v * b.uv.y + w * c.uv.y) * textura.alto as f32) as usize)
                .min(textura.alto - 1);
            let t = textura.pixeles[ty * textura.ancho + tx];
            let alfa = (u * ca[3] as f32 + v * cb[3] as f32 + w * cc[3] as f32) * t[3] as f32
                / (255.0 * 255.0);
            if alfa <= 0.0 {
                continue;
            }
            let indice = (y * ANCHO + x) as usize;
            let fondo = lienzo[indice];
            for canal in 0..3 {
                let vertice = u * ca[canal] as f32 + v * cb[canal] as f32 + w * cc[canal] as f32;
                let frente = vertice * t[canal] as f32 / 255.0;
                let mezclado = frente + fondo[canal] as f32 * (1.0 - alfa);
                lienzo[indice][canal] = mezclado.clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Rasterizador con memoria de texturas entre vistas.
#[derive(Default)]
pub struct Rasterizador {
    texturas: HashMap<TextureId, Textura>,
}

impl Rasterizador {
    /// Dibuja tres fotogramas (los dos primeros asientan diseño y
    /// animaciones) y guarda el resultado como JPG en `ruta`.
    pub fn guardar_vista(
        &mut self,
        ctx: &egui::Context,
        ruta: &Path,
        mut dibujar: impl FnMut(&egui::Context),
    ) -> Result<(), String> {
        let texturas = &mut self.texturas;
        let mut lienzo = vec![[13u8, 18, 25]; (ANCHO * ALTO) as usize];
        for fotograma in 0..3 {
            let entrada = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(ANCHO as f32, ALTO as f32),
                )),
                time: Some(1.25 + fotograma as f64 * 0.5),
                ..Default::default()
            };
            let salida = ctx.run(entrada, |ctx| dibujar(ctx));
            for (id, delta) in &salida.textures_delta.set {
                let [ancho, alto] = delta.image.size();
                let pixeles: Vec<[u8; 4]> = match &delta.image {
                    ImageData::Color(imagen) => imagen.pixels.iter().map(|p| p.to_array()).collect(),
                    ImageData::Font(fuente) => fuente.srgba_pixels(None).map(|p| p.to_array()).collect(),
                };
                match delta.pos {
                    None => {
                        texturas.insert(*id, Textura { ancho, alto, pixeles });
                    }
                    Some([ox, oy]) => {
                        if let Some(textura) = texturas.get_mut(id) {
                            for fila in 0..alto {
                                for columna in 0..ancho {
                                    let destino = (oy + fila) * textura.ancho + (ox + columna);
                                    if destino < textura.pixeles.len() {
                                        textura.pixeles[destino] = pixeles[fila * ancho + columna];
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for id in &salida.textures_delta.free {
                texturas.remove(id);
            }
            if fotograma < 2 {
                continue;
            }
            let primitivas: Vec<ClippedPrimitive> =
                ctx.tessellate(salida.shapes, salida.pixels_per_point);
            for primitiva in &primitivas {
                if let Primitive::Mesh(malla) = &primitiva.primitive {
                    let Some(textura) = texturas.get(&malla.texture_id) else {
                        continue;
                    };
                    for indices in malla.indices.chunks_exact(3) {
                        let vertices = [
                            malla.vertices[indices[0] as usize],
                            malla.vertices[indices[1] as usize],
                            malla.vertices[indices[2] as usize],
                        ];
                        triangulo(&mut lienzo, vertices, textura, primitiva.clip_rect);
                    }
                }
            }
        }
        let mut rgb = Vec::with_capacity((ANCHO * ALTO * 3) as usize);
        for pixel in &lienzo {
            rgb.extend_from_slice(pixel);
        }
        let imagen = image::RgbImage::from_raw(ANCHO, ALTO, rgb)
            .ok_or_else(|| "No se pudo crear la imagen de la vista".to_string())?;
        if let Some(padre) = ruta.parent() {
            std::fs::create_dir_all(padre).map_err(|e| format!("No se pudo crear la carpeta de vistas: {e}"))?;
        }
        imagen
            .save_with_format(ruta, image::ImageFormat::Jpeg)
            .map_err(|e| format!("No se pudo guardar la vista: {e}"))
    }
}

/// Genera la vista JPG del panel forzado a `idioma` (Español, English,
/// 简体中文 o 日本語), con el estado real de este equipo y sin tocar la
/// config guardada. Es el mecanismo para verificar el renderizado CJK:
/// `guardar_vista_panel_idioma(.., Idioma::Zh)` y `.. Idioma::Ja`.
pub fn guardar_vista_panel_idioma(
    raster: &mut Rasterizador,
    ctx: &egui::Context,
    ruta: &Path,
    idioma: Idioma,
) -> Result<(), String> {
    let mut panel = Panel::nuevo().con_idioma(idioma);
    raster.guardar_vista(ctx, ruta, |c| panel.dibujar(c))
}
