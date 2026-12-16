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
    pub(super) index: usize,
    area: wgpu::Buffer,
    pub(super) bindings: wgpu::BindGroup,
}

impl Panel {
    fn update(&mut self, queue: &wgpu::Queue, index: usize, quad: &gpui::Quad) {
        self.index = index;
        let bounds = quad.bounds;
        let clip = quad.content_mask.bounds;
        let mark = quad.border_color;
        let (refraction, shadow) = quad
            .background
            .as_solid()
            .map_or((1., 1.), |color| (color.h * 2., color.s * 2.));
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
                refraction,
                clip.origin.x.0,
                clip.origin.y.0,
                clip.size.width.0,
                clip.size.height.0,
                shadow,
                0.,
                0.,
                0.,
            ]),
        );
    }

    fn new(
        device: &wgpu::Device,
        pipeline: &wgpu::RenderPipeline,
        source: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> Self {
        let area = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass_rect"),
            size: std::mem::size_of::<[[f32; 4]; 4]>() as u64,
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
            index: 0,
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
        for (position, (index, quad)) in quads.enumerate() {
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
                panel.update(queue, index, quad);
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
