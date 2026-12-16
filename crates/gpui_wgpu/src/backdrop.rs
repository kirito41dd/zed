// 材质只读当前帧在该面板之前已经绘制的内容，前景控件在合成后正常绘制。
// 一张持久颜色附件按尺寸复用。切回普通模式释放，重设窗口尺寸时仅重建采样资源。
pub(super) struct Backdrop {
    pub(super) pipeline: wgpu::RenderPipeline,
    pub(super) source: wgpu::TextureView,
    area: wgpu::Buffer,
    pub(super) bindings: wgpu::BindGroup,
    pub(super) extent: (u32, u32),
}
impl Backdrop {
    pub(super) fn update(&self, queue: &wgpu::Queue, quad: &gpui::Quad) {
        let bounds = quad.bounds;
        let clip = quad.content_mask.bounds;
        let mark = quad.border_color;
        queue.write_buffer(
            &self.area,
            0,
            bytemuck::cast_slice(&[
                bounds.origin.x.0,
                bounds.origin.y.0,
                bounds.size.width.0,
                bounds.size.height.0,
                mark.a * 8.,
                mark.s * 128.,
                mark.l,
                0.,
                clip.origin.x.0,
                clip.origin.y.0,
                clip.size.width.0,
                clip.size.height.0,
            ]),
        );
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
                source: wgpu::ShaderSource::Wgsl(include_str!("backdrop.wgsl").into()),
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
        let source = device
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
            .create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let area = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass_rect"),
            size: std::mem::size_of::<[[f32; 4]; 3]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass_textures"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: area.as_entire_binding(),
                },
            ],
        });
        Self {
            source,
            pipeline,
            area,
            bindings,
            extent,
        }
    }
}
