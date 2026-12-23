//! El buffer de mpv y las capas de libass, listos para el compositor de
//! `ui::video`. La geometría y la García de letterbox viven en `geometria`.

use std::fmt;
use std::sync::Arc;

use wgpu;

pub mod geometria;

/// Bytes por instancia de capa: 3 atributos `float32x4`.
const CAPA_BYTES: u64 = 3 * 16;

/// Frame del video más las capas de subtítulos ya rasterizadas.
pub struct Frame {
    pub(crate) pixels: Arc<Vec<u8>>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) capas: Arc<Vec<Capa>>,
}

/// Una capa de subtítulo lista para la GPU: la máscara de libass copiada y su
/// color. Se copia porque los punteros de libass solo valen hasta el siguiente
/// render.
#[derive(Debug, Clone)]
pub struct Capa {
    pub x: i32,
    pub y: i32,
    pub ancho: u32,
    pub alto: u32,
    pub stride: usize,
    pub color: [f32; 4],
    pub mascara: Vec<u8>,
}

impl Capa {
    pub fn desde(bitmap: &rod_subs::Bitmap) -> Self {
        let color = bitmap.color;
        Self {
            x: bitmap.x,
            y: bitmap.y,
            ancho: bitmap.ancho,
            alto: bitmap.alto,
            stride: bitmap.stride,
            color: [
                (color >> 24) as u8 as f32 / 255.0,
                ((color >> 16) & 0xFF) as u8 as f32 / 255.0,
                ((color >> 8) & 0xFF) as u8 as f32 / 255.0,
                (255 - (color & 0xFF)) as f32 / 255.0,
            ],
            mascara: bitmap.alpha().to_vec(),
        }
    }
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Frame")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("bytes", &self.pixels.len())
            .finish()
    }
}

pub struct Gpu {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    texture_format: wgpu::TextureFormat,
    texture: Option<wgpu::Texture>,
    bind_group: Option<wgpu::BindGroup>,
    size: (u32, u32),

    // Subtítulos: un atlas de máscaras y un buffer de instancias con el
    // rectángulo, la uv y el color de cada capa.
    capas_pipeline: wgpu::RenderPipeline,
    capas_layout: wgpu::BindGroupLayout,
    atlas: Option<wgpu::Texture>,
    capas_bind_group: Option<wgpu::BindGroup>,
    atlas_size: (u32, u32),
    /// Último contenido subido al atlas: si no cambia, no se vuelve a subir
    /// (en pausa el frame se repinta con las mismas capas).
    atlas_pixeles: Vec<u8>,
    instancias: wgpu::Buffer,
    instancias_bytes: u64,
    capas_dibujadas: u32,
    /// `max_texture_dimension_2d` del dispositivo: techo del atlas.
    limite_textura: u32,
}

impl Gpu {
    pub(crate) fn crear(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rod-app frame shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("frame.wgsl").into()),
        });

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rod-app frame layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rod-app frame pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rod-app frame pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // El frame llega opaco: sin blending, se escribe tal cual.
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rod-app frame sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rod-app frame escala"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // --- Subtítulos ---------------------------------------------------

        let subs_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rod-app subs shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("subs.wgsl").into()),
        });

        let capas_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rod-app subs layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let capas_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("rod-app subs pipeline layout"),
                bind_group_layouts: &[&capas_layout],
                push_constant_ranges: &[],
            });

        // Un vec4 por atributo: rect en clip space, uv en el atlas, color.
        let atributos = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

        let capas_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rod-app subs pipeline"),
            layout: Some(&capas_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &subs_shader,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: CAPA_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &atributos,
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &subs_shader,
                // Un target sRGB decodifica al mezclar y codifica al escribir:
                // el shader le entrega lineal. Un target sin sRGB escribe el
                // valor tal cual, así que el color del `.ass` va directo.
                entry_point: Some(if format.is_srgb() {
                    "fs_srgb"
                } else {
                    "fs_directo"
                }),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // Alfa normal: lo que la capa no tapa, deja ver el video.
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let instancias = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rod-app subs instancias"),
            size: CAPA_BYTES * 64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Si el target del frame es sRGB, la textura tiene que serlo también:
        // así la decodificación al muestrear y la codificación al escribir se
        // cancelan y los colores salen como los dio mpv.
        let texture_format = if format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

        Self {
            pipeline,
            layout,
            sampler,
            uniforms,
            texture_format,
            texture: None,
            bind_group: None,
            size: (0, 0),
            capas_pipeline,
            capas_layout,
            atlas: None,
            capas_bind_group: None,
            atlas_size: (0, 0),
            atlas_pixeles: Vec::new(),
            instancias,
            instancias_bytes: CAPA_BYTES * 64,
            capas_dibujadas: 0,
            limite_textura: device.limits().max_texture_dimension_2d,
        }
    }
}

impl Gpu {
    /// Construye el pipeline con el `device`/`queue` del renderer de egui.
    pub(crate) fn nuevo(device: &wgpu::Device, formato: wgpu::TextureFormat) -> Self {
        Self::crear(device, formato)
    }

    /// Sube el frame y las capas. Es la misma operación que hacía `prepare`
    /// del primitivo de iced; el callback de egui la llama en su `prepare`.
    pub(crate) fn subir(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &Frame,
        escala: (f32, f32),
    ) {
        // Un frame de 0x0 o con menos bytes de los que dice su tamaño haría
        // fallar la validación de wgpu (y con ella la app): se descarta.
        let Some(bytes_por_fila) = frame_a_subir(frame.width, frame.height, frame.pixels.len())
        else {
            return;
        };
        self.ensure_texture(device, frame.width, frame.height);
        // El quad se encoge con este uniform. Sin escribirlo el buffer queda a
        // ceros y el frame desaparece (subtítulos sobre negro).
        let mut uniforme = [0u8; 16];
        uniforme[..4].copy_from_slice(&escala.0.to_le_bytes());
        uniforme[4..8].copy_from_slice(&escala.1.to_le_bytes());
        queue.write_buffer(&self.uniforms, 0, &uniforme);
        let Some(texture) = self.texture.as_ref() else {
            return;
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &frame.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_por_fila),
                rows_per_image: Some(frame.height),
            },
            wgpu::Extent3d {
                width: frame.width,
                height: frame.height,
                depth_or_array_layers: 1,
            },
        );
        self.subir_capas(
            device,
            queue,
            &frame.capas,
            frame.width,
            frame.height,
            escala,
        );
    }

    /// Ejecuta los dos draw calls en el `RenderPass` de egui.
    pub(crate) fn dibujar<'a>(&self, render_pass: &mut wgpu::RenderPass<'a>) {
        if let Some(bind_group) = self.bind_group.as_ref() {
            render_pass.set_pipeline(&self.pipeline);
            render_pass.set_bind_group(0, bind_group, &[]);
            render_pass.draw(0..4, 0..1);
        }
        if self.capas_dibujadas > 0
            && let Some(capas) = self.capas_bind_group.as_ref()
        {
            render_pass.set_pipeline(&self.capas_pipeline);
            render_pass.set_bind_group(0, capas, &[]);
            render_pass.set_vertex_buffer(0, self.instancias.slice(..));
            render_pass.draw(0..6, 0..self.capas_dibujadas);
        }
    }

    /// Crea la textura y su bind group la primera vez, y los rehace solo si el
    /// tamaño del frame cambia. `write_texture` reescribe el contenido.
    fn ensure_texture(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        // wgpu rechaza texturas con una dimensión en cero.
        if width == 0 || height == 0 {
            return;
        }
        if self.size == (width, height) && self.texture.is_some() {
            return;
        }

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rod-app frame texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.texture_format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rod-app frame bind group"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(
                        self.uniforms.as_entire_buffer_binding(),
                    ),
                },
            ],
        });

        self.texture = Some(texture);
        self.bind_group = Some(bind_group);
        self.size = (width, height);
    }

    /// Empaqueta las máscaras en un atlas 2D y arma una instancia por capa con
    /// su rectángulo en clip space (ya con el letterbox) y su uv.
    ///
    /// Rehace la textura solo si cambia el tamaño del atlas y se salta la
    /// subida si el contenido es el mismo: en pausa se repinta lo idéntico.
    fn subir_capas(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        capas: &[Capa],
        video_w: u32,
        video_h: u32,
        (escala_x, escala_y): (f32, f32),
    ) {
        self.capas_dibujadas = 0;
        if capas.is_empty() || video_w == 0 || video_h == 0 {
            return;
        }

        let empaquetado = empaquetar(capas, self.limite_textura);
        let (ancho, alto) = (empaquetado.ancho, empaquetado.alto);
        if ancho == 0 || alto == 0 {
            return;
        }

        let rehacer = self.atlas_size != (ancho, alto) || self.atlas.is_none();
        if rehacer {
            let textura = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("rod-app subs atlas"),
                size: wgpu::Extent3d {
                    width: ancho,
                    height: alto,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                // Solo cobertura: un canal. El color va por instancia, así que
                // dos capas del mismo texto con distinto color comparten máscara.
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let vista = textura.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rod-app subs bind group"),
                layout: &self.capas_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&vista),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });

            self.atlas = Some(textura);
            self.capas_bind_group = Some(bind_group);
            self.atlas_size = (ancho, alto);
            // La textura nueva arranca vacía: el contenido anterior ya no vale.
            self.atlas_pixeles.clear();
        }

        let Some(pixeles_len) = (ancho as usize).checked_mul(alto as usize) else {
            return;
        };
        let mut pixeles = vec![0u8; pixeles_len];
        let mut instancias = Vec::with_capacity(capas.len() * CAPA_BYTES as usize);
        let mut dibujadas = 0u32;

        for (capa, posicion) in capas.iter().zip(&empaquetado.posiciones) {
            let Some((x, y)) = *posicion else {
                continue;
            };

            copiar_mascara(&mut pixeles, ancho, x, y, capa);

            // El pixel del video va de 0..video a 0..frame, y de ahí a clip
            // space (con la y invertida y el letterbox ya aplicado).
            let [x0, y0, x1, y1] = geometria::rect_de_capa(
                capa.x,
                capa.y,
                capa.ancho,
                capa.alto,
                (video_w, video_h),
                (escala_x, escala_y),
            );

            let u0 = x as f32 / ancho as f32;
            let u1 = (x + capa.ancho) as f32 / ancho as f32;
            let v0 = y as f32 / alto as f32;
            let v1 = (y + capa.alto) as f32 / alto as f32;

            for valor in [
                x0,
                y0,
                x1,
                y1,
                u0,
                v0,
                u1,
                v1,
                capa.color[0],
                capa.color[1],
                capa.color[2],
                capa.color[3],
            ] {
                instancias.extend_from_slice(&valor.to_le_bytes());
            }
            dibujadas += 1;
        }

        if let Some(textura) = self.atlas.as_ref()
            && (rehacer || self.atlas_pixeles != pixeles)
        {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: textura,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &pixeles,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(ancho),
                    rows_per_image: Some(alto),
                },
                wgpu::Extent3d {
                    width: ancho,
                    height: alto,
                    depth_or_array_layers: 1,
                },
            );
            self.atlas_pixeles = pixeles;
        }

        if dibujadas > 0 {
            let bytes = instancias.len() as u64;
            if bytes > self.instancias_bytes {
                let nuevo = bytes.next_power_of_two();
                self.instancias = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("rod-app subs instancias"),
                    size: nuevo,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.instancias_bytes = nuevo;
            }

            queue.write_buffer(&self.instancias, 0, &instancias);
        }
        self.capas_dibujadas = dibujadas;
    }
}

/// Un píxel de margen alrededor de cada máscara en el atlas: con muestreo
/// lineal, el texel vecino se colaría en el borde del quad.
const MARGEN_ATLAS: u32 = 1;

/// Reparto de las máscaras en el atlas: tamaño total y esquina superior
/// izquierda de la máscara de cada capa (`None` si no cabe en el límite).
#[derive(Debug, PartialEq, Eq)]
struct Empaquetado {
    ancho: u32,
    alto: u32,
    posiciones: Vec<Option<(u32, u32)>>,
}

/// Empaqueta por estantes (shelf packing): las capas se ordenan de más altas a
/// más bajas y se llenan filas de ancho fijo. Si el alto necesario pasa del
/// límite del dispositivo, se ensancha el atlas y se reintenta; una capa que no
/// cabe se queda fuera antes que pedir una textura inválida.
fn empaquetar(capas: &[Capa], limite: u32) -> Empaquetado {
    let mut resultado = Empaquetado {
        ancho: 0,
        alto: 0,
        posiciones: vec![None; capas.len()],
    };
    if limite == 0 {
        return resultado;
    }

    // (ancho con margen, alto con margen, índice original), solo las que caben.
    let mut items: Vec<(u32, u32, usize)> = Vec::new();
    for (indice, capa) in capas.iter().enumerate() {
        let Some(ancho) = capa.ancho.checked_add(2 * MARGEN_ATLAS) else {
            continue;
        };
        let Some(alto) = capa.alto.checked_add(2 * MARGEN_ATLAS) else {
            continue;
        };
        if capa.ancho == 0 || capa.alto == 0 || ancho > limite || alto > limite {
            continue;
        }
        items.push((ancho, alto, indice));
    }
    if items.is_empty() {
        return resultado;
    }

    // Más altas primero: los estantes quedan parejos y se desperdicia menos.
    items.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));

    let area = items.iter().fold(0u64, |total, &(ancho, alto, _)| {
        total.saturating_add(u64::from(ancho).saturating_mul(u64::from(alto)))
    });
    let cuadrado = u32::try_from((area as f64).sqrt().ceil() as u64).unwrap_or(u32::MAX);
    let max_ancho = items.iter().map(|&(ancho, ..)| ancho).max().unwrap_or(1);
    let mut ancho = max_ancho.max(cuadrado).min(limite);

    loop {
        resultado.posiciones.fill(None);
        let (alto, colocadas) = apilar(&items, ancho, limite, &mut resultado.posiciones);
        if colocadas == items.len() || ancho >= limite {
            resultado.ancho = ancho;
            resultado.alto = alto;
            return resultado;
        }
        ancho = ancho.saturating_mul(2).min(limite);
    }
}

/// Coloca `items` en estantes de ancho `ancho` sin pasar de `alto_max`.
/// Devuelve el alto usado y cuántas capas entraron.
fn apilar(
    items: &[(u32, u32, usize)],
    ancho: u32,
    alto_max: u32,
    posiciones: &mut [Option<(u32, u32)>],
) -> (u32, usize) {
    let mut x = 0u32;
    let mut y = 0u32;
    let mut alto_estante = 0u32;
    let mut colocadas = 0;

    for &(w, h, indice) in items {
        if x > 0 && x.saturating_add(w) > ancho {
            // El estante no da para más: se abre uno nuevo debajo.
            y = y.saturating_add(alto_estante);
            x = 0;
            alto_estante = 0;
        }
        // Si no cabe a lo alto se salta: las siguientes son más bajas (van
        // ordenadas) y sí podrían entrar en el alto que queda.
        if w > ancho || y.saturating_add(h) > alto_max {
            continue;
        }
        posiciones[indice] = Some((x + MARGEN_ATLAS, y + MARGEN_ATLAS));
        x += w;
        alto_estante = alto_estante.max(h);
        colocadas += 1;
    }

    (y.saturating_add(alto_estante), colocadas)
}

/// Copia la máscara de `capa` al atlas en `(x, y)` (esquina de la máscara) y
/// replica el borde en el margen: con muestreo lineal, un texel de fuera a cero
/// oscurecería el borde del quad.
fn copiar_mascara(atlas: &mut [u8], ancho_atlas: u32, x: u32, y: u32, capa: &Capa) {
    let ancho = capa.ancho as usize;
    let alto = capa.alto as usize;
    if ancho == 0 || alto == 0 {
        return;
    }
    let stride = ancho_atlas as usize;

    // Una fila de la máscara mide `stride`, pero la última puede venir más
    // corta: se copia lo que hay, sin pasarse del buffer.
    for fila in 0..alto {
        let origen = fila * capa.stride;
        let disponibles = capa.mascara.len().saturating_sub(origen);
        let bytes = ancho.min(disponibles);
        let destino = (y as usize + fila) * stride + x as usize;
        atlas[destino..destino + bytes].copy_from_slice(&capa.mascara[origen..origen + bytes]);
    }

    // Columnas laterales: replican el primer/último píxel de cada fila.
    for fila in 0..alto {
        let base = (y as usize + fila) * stride + x as usize;
        atlas[base - 1] = atlas[base];
        atlas[base + ancho] = atlas[base + ancho - 1];
    }

    // Filas superior e inferior: replican la primera/última fila ya completa
    // (incluidas las esquinas).
    let inicio = y as usize * stride + x as usize - 1;
    for columna in 0..ancho + 2 {
        atlas[inicio + columna - stride] = atlas[inicio + columna];
        atlas[inicio + columna + alto * stride] = atlas[inicio + columna + (alto - 1) * stride];
    }
}

/// Comprueba el frame antes de tocar la GPU: sin ancho/alto no hay textura
/// válida y con menos bytes de los prometidos `write_texture` falla. Devuelve
/// `bytes_per_row` o `None` si el frame no se puede subir.
fn frame_a_subir(width: u32, height: u32, len: usize) -> Option<u32> {
    if width == 0 || height == 0 {
        return None;
    }
    let bytes_fila = width.checked_mul(4)?;
    let esperado = u64::from(bytes_fila).checked_mul(u64::from(height))?;
    if u64::try_from(len).ok()? < esperado {
        return None;
    }
    Some(bytes_fila)
}

#[cfg(test)]
mod tests {
    use super::{Capa, MARGEN_ATLAS, copiar_mascara, empaquetar, frame_a_subir};

    fn capa(ancho: u32, alto: u32) -> Capa {
        Capa {
            x: 0,
            y: 0,
            ancho,
            alto,
            stride: ancho as usize,
            color: [1.0; 4],
            mascara: vec![255; ancho as usize * alto as usize],
        }
    }

    #[test]
    fn una_capa_ocupa_su_tamano_mas_el_margen() {
        let paquete = empaquetar(&[capa(10, 5)], 1024);
        assert_eq!(paquete.ancho, 10 + 2 * MARGEN_ATLAS);
        assert_eq!(paquete.alto, 5 + 2 * MARGEN_ATLAS);
        assert_eq!(paquete.posiciones, vec![Some((MARGEN_ATLAS, MARGEN_ATLAS))]);
    }

    #[test]
    fn las_capas_no_se_solapan_y_caben_en_el_atlas() {
        let capas: Vec<Capa> = (0..60).map(|i| capa(10 + i % 7, 5 + i % 11)).collect();
        let paquete = empaquetar(&capas, 256);
        assert!(paquete.ancho <= 256 && paquete.alto <= 256);
        let mut ocupados = vec![false; (paquete.ancho * paquete.alto) as usize];
        for (capa, posicion) in capas.iter().zip(&paquete.posiciones) {
            let (x, y) = posicion.expect("con este tamaño todas caben");
            // Con margen incluido: dos máscaras nunca comparten ni el padding.
            for fila in y - MARGEN_ATLAS..y + capa.alto + MARGEN_ATLAS {
                for columna in x - MARGEN_ATLAS..x + capa.ancho + MARGEN_ATLAS {
                    let indice = (fila * paquete.ancho + columna) as usize;
                    assert!(!ocupados[indice], "se solapan en ({columna}, {fila})");
                    ocupados[indice] = true;
                }
            }
        }
    }

    #[test]
    fn el_atlas_respeta_el_limite_del_dispositivo() {
        // 400 capas de 40x20 no caben en 128x128: entran algunas, no todas,
        // pero el atlas nunca pasa del límite.
        let capas: Vec<Capa> = (0..400).map(|_| capa(40, 20)).collect();
        let paquete = empaquetar(&capas, 128);
        assert!(paquete.ancho <= 128 && paquete.alto <= 128);
        let colocadas = paquete.posiciones.iter().filter(|p| p.is_some()).count();
        assert!(colocadas > 0 && colocadas < 400);
    }

    #[test]
    fn si_no_cabe_a_lo_alto_ensancha_el_atlas() {
        // Con 32 de ancho entran 6 de 7; el reintento a 40 las mete todas.
        let capas: Vec<Capa> = (0..7).map(|_| capa(10, 10)).collect();
        let paquete = empaquetar(&capas, 40);
        assert_eq!(
            paquete.posiciones.iter().filter(|p| p.is_some()).count(),
            capas.len()
        );
        assert!(paquete.ancho <= 40 && paquete.alto <= 40);
    }

    #[test]
    fn una_capa_mas_grande_que_el_limite_se_descarta() {
        let paquete = empaquetar(&[capa(200, 10), capa(10, 10)], 128);
        assert_eq!(paquete.posiciones[0], None);
        assert!(paquete.posiciones[1].is_some());
    }

    #[test]
    fn una_capa_vacia_no_se_dibuja() {
        let paquete = empaquetar(&[capa(0, 10), capa(10, 0)], 128);
        assert!(paquete.posiciones.iter().all(Option::is_none));
        assert_eq!((paquete.ancho, paquete.alto), (0, 0));
    }

    #[test]
    fn sin_capas_o_sin_limite_no_hay_atlas() {
        assert_eq!(empaquetar(&[], 128).ancho, 0);
        let paquete = empaquetar(&[capa(10, 10)], 0);
        assert_eq!(paquete.ancho, 0);
        assert_eq!(paquete.posiciones, vec![None]);
    }

    #[test]
    fn una_capa_enorme_no_desborda() {
        // ancho + 2*margen desborda u32: se descarta, no entra en pánico.
        let enorme = Capa {
            x: 0,
            y: 0,
            ancho: u32::MAX,
            alto: 1,
            stride: 0,
            color: [0.0; 4],
            mascara: Vec::new(),
        };
        let paquete = empaquetar(&[enorme], u32::MAX);
        assert_eq!((paquete.ancho, paquete.alto), (0, 0));
        assert_eq!(paquete.posiciones, vec![None]);
    }

    #[test]
    fn la_mascara_replica_el_borde_en_el_margen() {
        // Máscara 2x2 en un atlas 5x5, en (2, 2): ocupa las filas y columnas 2 y 3.
        let capa = Capa {
            ancho: 2,
            alto: 2,
            stride: 2,
            mascara: vec![10, 20, 30, 40],
            ..capa(0, 0)
        };
        let mut atlas = vec![0u8; 5 * 5];
        copiar_mascara(&mut atlas, 5, 2, 2, &capa);
        let pixel = |x: usize, y: usize| atlas[y * 5 + x];
        assert_eq!(pixel(2, 2), 10);
        assert_eq!(pixel(3, 3), 40);
        // Esquinas del margen: replican la esquina de la máscara.
        assert_eq!(pixel(1, 1), 10);
        assert_eq!(pixel(4, 4), 40);
        // Lados: el borde del cuadro no se mezcla con fuera de la máscara.
        assert_eq!(pixel(1, 3), 30);
        assert_eq!(pixel(4, 2), 20);
    }

    #[test]
    fn un_frame_vacio_o_corto_no_se_sube() {
        assert_eq!(frame_a_subir(0, 10, 400), None);
        assert_eq!(frame_a_subir(10, 0, 400), None);
        assert_eq!(frame_a_subir(10, 10, 399), None, "faltan bytes");
        assert_eq!(frame_a_subir(10, 10, 400), Some(40));
        // width * 4 desborda u32.
        assert_eq!(frame_a_subir(u32::MAX, 1, usize::MAX), None);
    }
}
