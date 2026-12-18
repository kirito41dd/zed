// 材质只读当前帧在该面板之前已经绘制的内容，前景控件在合成后正常绘制。
// 单层只分配一张颜色附件。多层在两张之间交替读写，最后一层直接写入窗口。
pub(super) struct Backdrop {
    pub(super) pipeline: wgpu::RenderPipeline,
    pub(super) source: wgpu::TextureView,
    scratch: Option<wgpu::TextureView>,
    sampler: wgpu::Sampler,
    pub(super) panels: Vec<Panel>,
    pub(super) extent: (u32, u32),
}

/// 一帧内先写全部参数再提交命令，复用同一缓冲区会使所有面板读到最后一组参数。
pub(super) struct Panel {
    pub(super) indices: std::ops::Range<usize>,
    area: wgpu::Buffer,
    pub(super) bindings: wgpu::BindGroup,
}

pub(super) const SHADER: &str = concat!(include_str!("lens.wgsl"), include_str!("backdrop.wgsl"));
const ROW_CAPACITY: usize = 4;
const PANEL: f32 = 0.8125;
const UNTINTED_PANEL: f32 = 0.78125;

pub(super) fn is_panel(quad: &gpui::Quad) -> bool {
    matches!(quad.border_style, gpui::BorderStyle::Dashed)
        && quad.border_widths == Default::default()
        && (quad.border_color.h == PANEL || quad.border_color.h == UNTINTED_PANEL)
}

type Uniforms = [[f32; 4]; ROW_CAPACITY + 3];

// 同一排序层的连续矩形由 GPUI 一次绘制。只合并同一行互不相交且同材质的
// 面板，让它们看见同一份背景。中间穿插其他图元或有叠放时必须保留合成边界。
fn same_row(first: &gpui::Quad, previous: &gpui::Quad, next: &gpui::Quad) -> bool {
    first.order == next.order
        && first.bounds.origin.y == next.bounds.origin.y
        && first.bounds.size.height == next.bounds.size.height
        && previous.bounds.right() <= next.bounds.left()
        && first.content_mask.bounds == next.content_mask.bounds
        && first.border_color == next.border_color
        && first.background.as_solid() == next.background.as_solid()
}

fn pack_row<'a>(
    index: usize,
    first: &gpui::Quad,
    remaining: &mut std::iter::Peekable<impl Iterator<Item = (usize, &'a gpui::Quad)>>,
) -> (std::ops::Range<usize>, Uniforms) {
    let mut uniforms: Uniforms = [[0.; 4]; ROW_CAPACITY + 3];
    let rect = |quad: &gpui::Quad| {
        let bounds = quad.bounds;
        [
            bounds.origin.x.0,
            bounds.origin.y.0,
            bounds.size.width.0,
            bounds.size.height.0,
        ]
    };
    uniforms[0] = rect(first);
    let mut indices = index..index + 1;
    let mut previous = first;
    for slot in uniforms.iter_mut().take(ROW_CAPACITY).skip(1) {
        let Some((_, next)) = remaining.next_if(|&(position, quad)| {
            position == indices.end && same_row(first, previous, quad)
        }) else {
            break;
        };
        *slot = rect(next);
        previous = next;
        indices.end += 1;
    }
    let clip = first.content_mask.bounds;
    let mark = first.border_color;
    let (refraction, shadow, dark) = first.background.as_solid().map_or((1., 1., 0.), |color| {
        (color.h * 2., color.s * 2., 1. - color.l)
    });
    uniforms[ROW_CAPACITY] = [mark.a * 8., mark.s * 128., mark.l, refraction];
    uniforms[ROW_CAPACITY + 1] = [
        clip.origin.x.0,
        clip.origin.y.0,
        clip.size.width.0,
        clip.size.height.0,
    ];
    let untinted = if mark.h == UNTINTED_PANEL { 1. } else { 0. };
    uniforms[ROW_CAPACITY + 2] = [shadow, indices.len() as f32, dark, untinted];
    (indices, uniforms)
}

impl Panel {
    fn new(
        device: &wgpu::Device,
        pipeline: &wgpu::RenderPipeline,
        source: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> Self {
        let area = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass_rect"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass_textures"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: area.as_entire_binding(),
                },
            ],
        });
        Self {
            indices: 0..0,
            area,
            bindings,
        }
    }
}
impl Backdrop {
    fn texture(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        extent: (u32, u32),
    ) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("glass_backdrop"),
                size: wgpu::Extent3d {
                    width: extent.0,
                    height: extent.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                view_formats: &[],
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
            })
            .create_view(&Default::default())
    }

    /// 同一层序号总是读同一张纹理。场景收起后及时归还额外的整屏纹理。
    pub(super) fn prepare<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        quads: impl Iterator<Item = (usize, &'a gpui::Quad)>,
    ) {
        let mut count = 0;
        let mut quads = quads.peekable();
        while let Some((index, quad)) = quads.next() {
            let position = count;
            count += 1;
            if position == self.panels.len() {
                let source = if position % 2 == 0 {
                    &self.source
                } else {
                    self.scratch
                        .get_or_insert_with(|| Self::texture(device, format, self.extent))
                };
                self.panels
                    .push(Panel::new(device, &self.pipeline, source, &self.sampler));
            }
            if let Some(panel) = self.panels.get_mut(position) {
                let (indices, uniforms) = pack_row(index, quad, &mut quads);
                panel.indices = indices;
                queue.write_buffer(&panel.area, 0, bytemuck::cast_slice(&uniforms));
            }
        }
        self.panels.truncate(count);
        if count < 2 {
            self.scratch = None;
        }
    }

    /// 返回下一层将要读取的附件。最上层由调用方直接提交到窗口。
    pub(super) fn next_source(&self, position: usize) -> Option<&wgpu::TextureView> {
        if position % 2 == 0 {
            self.scratch.as_ref()
        } else {
            Some(&self.source)
        }
    }

    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        extent: (u32, u32),
        old: Option<Self>,
    ) -> Self {
        let pipeline = old.map(|layer| layer.pipeline).unwrap_or_else(|| {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("glass"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("glass_composite"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vert"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: super::DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("frag"),
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let source = Self::texture(device, format, extent);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            source,
            scratch: None,
            sampler,
            pipeline,
            panels: Vec::new(),
            extent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Quad, ScaledPixels};

    fn tile(x: f32) -> Quad {
        let mut quad = Quad::default();
        quad.bounds.origin.x = ScaledPixels(x);
        quad.bounds.size.width = ScaledPixels(90.);
        quad.bounds.size.height = ScaledPixels(60.);
        quad
    }

    #[test]
    fn untinted_glass_keeps_blur_but_cannot_merge_with_a_tinted_panel() {
        let mut clear = tile(0.);
        clear.border_color = gpui::hsla(UNTINTED_PANEL, 0.25, 0.225, 0.125);
        assert!(!is_panel(&clear));
        clear.border_style = gpui::BorderStyle::Dashed;
        assert!(is_panel(&clear));
        let mut tinted = tile(100.);
        tinted.border_style = clear.border_style;
        tinted.border_color = gpui::hsla(PANEL, 0.25, 0.225, 0.125);
        assert!(is_panel(&tinted));

        let mut rest = std::iter::once((1, &tinted)).peekable();
        let (range, uniforms) = pack_row(0, &clear, &mut rest);
        assert_eq!(range, 0..1);
        assert_eq!(uniforms[ROW_CAPACITY][2], 0.225);
        assert_eq!(uniforms[ROW_CAPACITY + 2][3], 1.);
        let (_, uniforms) = pack_row(1, &tinted, &mut std::iter::empty().peekable());
        assert_eq!(uniforms[ROW_CAPACITY + 2][3], 0.);
    }

    #[test]
    fn dark_surface_keeps_its_own_background_pass() {
        let mut dark = tile(0.);
        dark.background = gpui::hsla(0.5, 0.5, 0., 236. / 255.).into();
        let mut light = tile(100.);
        light.background = gpui::hsla(0.5, 0.5, 1., 236. / 255.).into();
        let mut remaining = std::iter::once((1, &light)).peekable();
        let (range, uniforms) = pack_row(0, &dark, &mut remaining);
        assert_eq!(range, 0..1);
        assert_eq!(uniforms[ROW_CAPACITY + 2][2], 1.);
        let (_, uniforms) = pack_row(1, &light, &mut std::iter::empty().peekable());
        assert_eq!(uniforms[ROW_CAPACITY + 2][2], 0.);
    }

    #[test]
    fn row_preserves_snapped_bounds_and_leaves_overflow_for_next_pass() {
        let mut second = tile(100.);
        second.bounds.size.width = ScaledPixels(91.);
        let other = [second, tile(201.), tile(301.), tile(401.)];
        let mut remaining = (9..).zip(&other).peekable();
        let (range, uniforms) = pack_row(8, &tile(0.), &mut remaining);
        assert_eq!(range, 8..12);
        assert_eq!(uniforms[1], [100., 0., 91., 60.]);
        assert_eq!(uniforms[ROW_CAPACITY + 2][1], 4.);
        assert_eq!(remaining.next().map(|(index, _)| index), Some(12));
    }

    #[test]
    fn keep_order_clip_material_and_overlap_boundaries() {
        let first = tile(0.);
        let mut changed_order = tile(100.);
        changed_order.order += 1;
        let mut clipped = tile(100.);
        clipped.content_mask.bounds.origin.y = ScaledPixels(1.);
        let mut tinted = tile(100.);
        tinted.border_color.l = 0.35;
        let mut shifted = tile(100.);
        shifted.bounds.origin.y = ScaledPixels(1.);
        for (index, next) in [
            (2, tile(100.)),
            (1, tile(89.)),
            (1, changed_order),
            (1, clipped),
            (1, tinted),
            (1, shifted),
        ] {
            let mut remaining = std::iter::once((index, &next)).peekable();
            let (range, _) = pack_row(0, &first, &mut remaining);
            assert_eq!(range, 0..1);
            assert!(remaining.next().is_some());
        }
    }
}
