use crate::{
    AResult,
    config::Config,
    service::users::{AvatarImage, UserId},
};
use anyhow::anyhow;
use log::error;
use qrcode::{Color, QrCode};
use skia_safe::{
    Data, EncodedImageFormat, FilterMode, Font, FontMgr, Image, MipmapMode, Paint, Rect,
    SamplingOptions, TileMode, Typeface, images, paint::Style, shaders, surfaces,
    utils::text_utils::Align,
};
use std::{
    path::{Path, PathBuf},
    thread,
};
use tokio::sync::{mpsc, oneshot};

pub struct CardImage {
    /// bytes of image encoded in JPEG
    pub inner: Vec<u8>,
}

struct GenerationRequest {
    id: UserId,
    name: String,
    reputation: i32,
    respect: i32,
    submits_count: u32,
    avatar_image: Option<AvatarImage>,
    resp_sender: oneshot::Sender<CardImage>,
}

pub struct CardGenerationRequester {
    sender: mpsc::Sender<GenerationRequest>,
}

impl CardGenerationRequester {
    pub async fn request_image(
        &self,
        id: UserId,
        name: String,
        reputation: i32,
        respect: i32,
        submits_count: u32,
        avatar_image: Option<AvatarImage>,
    ) -> AResult<CardImage> {
        let (resp_sender, resp_receiver) = oneshot::channel();
        self.sender
            .send(GenerationRequest {
                id,
                name,
                resp_sender,
                reputation,
                respect,
                submits_count,
                avatar_image,
            })
            .await
            .map_err(|_| anyhow!("worker died before request sent"))?;
        resp_receiver
            .await
            .map_err(|_| anyhow!("failed to generate image"))
    }
}

struct Resources {
    bg: Image,
    submit_icon: Image,
    default_avatar: Image,
    text_paint: Paint,
    frame_paint: Paint,
    avatar_paint: Paint,
    main_font: Font,
    id_font: Font,
}

fn load_file(path: &Path) -> Option<Data> {
    let data = Data::from_filename(path);
    if data.is_none() {
        error!("failed to load file {}", path.display());
    }

    data
}

fn load_image(path: &Path) -> Option<Image> {
    let data = load_file(path)?;
    let res = images::deferred_from_encoded_data(data, None);
    if res.is_none() {
        error!("failed to decode image {}", path.display());
    }
    res
}

fn load_typeface(font_mgr: &mut FontMgr, path: &Path) -> Option<Typeface> {
    let data = load_file(path)?;
    let res = font_mgr.new_from_data(data, None);
    if res.is_none() {
        error!("failed to decode font {}", path.display());
    }
    res
}

impl Resources {
    fn load(path: PathBuf) -> Option<Resources> {
        let mut font_mgr = FontMgr::new();
        let typeface = load_typeface(&mut font_mgr, &path.join("font.ttf"))?;

        let text_texture = load_image(&path.join("text_texture.png"))?;
        let text_shader = shaders::image(
            text_texture,
            (TileMode::Decal, TileMode::Decal),
            &SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear),
            None,
        )?;

        let mut text_paint = Paint::default();
        text_paint.set_shader(text_shader);
        text_paint.set_anti_alias(true);

        let mut main_font = Font::new(typeface.clone(), Some(120.0));
        main_font.set_embolden(true);
        let mut id_font = Font::new(typeface, Some(80.0));
        id_font.set_embolden(true);

        let mut frame_paint = text_paint.clone();
        frame_paint.set_style(Style::Stroke);
        frame_paint.set_stroke_width(4.);

        Some(Resources {
            bg: load_image(&path.join("oknoid_bg.png"))?,
            submit_icon: load_image(&path.join("oknoid_submit_icon.png"))?,
            default_avatar: load_image(&path.join("default_avatar.png"))?,
            text_paint,
            frame_paint,
            avatar_paint: Paint::default(),
            main_font,
            id_font,
        })
    }
}

pub fn start_cards_generation_worker(config: &Config) -> CardGenerationRequester {
    let (request_sender, mut request_receiver) = mpsc::channel::<GenerationRequest>(1);
    let assets_path = config.assets_path.clone();
    thread::spawn(move || {
        let Some(resources) = Resources::load(assets_path) else {
            return;
        };

        let mut surface = surfaces::raster(resources.bg.image_info(), None, None)
            .expect("failed to make surface from background");

        while let Some(request) = request_receiver.blocking_recv() {
            let canvas = surface.canvas();

            canvas.draw_image(&resources.bg, (0., 0.), None);
            canvas.draw_text_align(
                format!("OKNO ID #{}", request.id),
                (600., 98.),
                &resources.id_font,
                &resources.text_paint,
                Align::Center,
            );

            canvas.draw_text_align(
                request.name,
                (600., 246.),
                &resources.main_font,
                &resources.text_paint,
                Align::Center,
            );

            let reputation = request.reputation.clamp(-99, 999);
            canvas.draw_text_align(
                format!("{reputation}"),
                (612., 429.),
                &resources.main_font,
                &resources.text_paint,
                Align::Left,
            );

            let respect = request.respect.clamp(-99, 999);
            canvas.draw_text_align(
                format!("{respect}"),
                (612., 581.),
                &resources.main_font,
                &resources.text_paint,
                Align::Left,
            );

            if request.submits_count != 0 {
                canvas.draw_image(&resources.submit_icon, (492., 619.), None);
                canvas.draw_text_align(
                    format!("{}", request.submits_count.min(999)),
                    (612., 722.),
                    &resources.main_font,
                    &resources.text_paint,
                    Align::Left,
                );
            }

            let avatar_image = request
                .avatar_image
                .and_then(|image| Image::from_encoded(Data::new_copy(&image.inner)));

            let avatar_image = avatar_image.as_ref().unwrap_or(&resources.default_avatar);

            let avatar_rect = Rect::new(54., 326., 465., 737.);
            canvas.draw_image_rect(avatar_image, None, avatar_rect, &resources.avatar_paint);
            canvas.draw_round_rect(avatar_rect, 4., 4., &resources.frame_paint);

            let url = format!("https://oknoweb.ru/users/{}", request.id);
            let Ok(code) = QrCode::new(url.as_bytes()) else {
                continue;
            };

            let width = code.width();
            let colors = code.to_colors();

            const QRCODE_X: f32 = 810.0;
            const QRCODE_Y: f32 = 362.0;
            let pixel_size: f32 = 348.0 / width as f32;

            for y in 0..(colors.len() / width) {
                let fy = QRCODE_Y + pixel_size * y as f32;
                for x in 0..width {
                    let fx = QRCODE_X + pixel_size * x as f32;
                    if colors[x + y * width] == Color::Dark {
                        canvas.draw_rect(
                            Rect::new(fx, fy, fx + pixel_size, fy + pixel_size),
                            &resources.text_paint,
                        );
                    }
                }
            }

            if let Some(data) =
                surface
                    .image_snapshot()
                    .encode(None, EncodedImageFormat::JPEG, None)
            {
                let _ = request.resp_sender.send(CardImage {
                    inner: data.to_vec(),
                });
            }
        }
    });

    CardGenerationRequester {
        sender: request_sender,
    }
}
