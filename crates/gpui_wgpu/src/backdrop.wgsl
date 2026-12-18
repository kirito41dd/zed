// 仅从同一帧的下层颜色附件采样，和前景绘制不共享可写附件。
struct Params {
    rects: array<vec4<f32>, 4>,
    style: vec4<f32>,
    clip: vec4<f32>,
    composite: vec4<f32>, // 阴影强度、同层面板数、深色玻璃、无底色
}
@group(0) @binding(0) var under: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;
@group(0) @binding(2) var<uniform> params: Params;

@vertex fn vert(@builtin(vertex_index) i:u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u)*4.-1., f32(i & 2u)*2.-1., 0., 1.);
}

fn color(p:vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(under, filtering, p/vec2<f32>(textureDimensions(under)), 0.).rgb;
}

@fragment fn frag(@builtin(position) pos:vec4<f32>) -> @location(0) vec4<f32> {
    let p = pos.xy;
    let c = textureLoad(under,vec2<i32>(p),0);
    let clip = params.clip;
    var rect = params.rects[0];
    // 直接使用布局吸附到设备像素后的边界，不用平均列宽推算，避免高分屏出现接缝。
    for (var i = 1u; i < u32(params.composite.y); i++) {
        let next = params.rects[i];
        if p.x < (rect.x + rect.z + next.x) * 0.5 { break; }
        rect = next;
    }
    let scale = max(params.style.x,0.25);
    let halfsize = rect.zw*0.5/scale;
    let x = (p-rect.xy)/scale-halfsize;
    if any(p < clip.xy) || any(p >= clip.xy+clip.zw) || any(abs(x)>halfsize+vec2<f32>(34.)) {
        return c;
    }

    let surface = lens_surface(x, halfsize, params.style.y);
    let d = surface.inside;
    let n = surface.normal;
    let depth = smoothstep(16., 38., min(halfsize.x, halfsize.y));
    let aa = 0.65 / scale;
    // 漫射投影与近边的接触阴影分离。两者随短边一起收窄。
    var shadow = c.rgb;
    if d < aa {
        let sky = smoothstep(-1., 0.85, n.y);
        let lift = mix(1.4, 3.7, depth);
        let gap = max(0., -d);
        let ambient = lens_band(gap - lift, mix(4.,12.,depth)) * (0.015 + 0.023 * depth);
        let contact = exp2(-gap / mix(0.64,1.30,depth)) * (0.088 + 0.040 * depth);
        let shade = (0.22 + 0.78 * sky) * ambient + (0.62 + 0.38 * sky) * contact;
        // 投影中的透光只落在背光侧，靠近接触面和远离物体时自然消失。
        let caustic = lens_band(gap - lift * 1.22, 0.77 * lift)
            * smoothstep(0., 1.2, gap) * max(0., dot(n, vec2<f32>(0.48,0.877)))
            * lens_band(surface.uv.x - 0.36, 0.68);
        let support = params.composite.x * (1. - smoothstep(22.,34.,gap));
        shadow = shadow * (1. - support * shade) + support * caustic * vec3<f32>(0.026,0.042,0.052);
        if d < -aa { return vec4<f32>(shadow,c.a); }
    }

    let f = surface.slope;
    // 平面与倒角共用同一条柔焦曲线。
    let t = max(0., d) / surface.width;
    let interior = 1. - exp2(-2.5 * t * t);
    let magnify = surface.uv * min(2.2, 0.034 * min(halfsize.x,halfsize.y)) * interior;
    let ray = lens_ray(surface, 1.49);
    let travel = params.style.w * scale;
    // 掠射时侧壁将面板内侧的颜色带回边缘。限制取景跨度，避免
    // 小圆角把另一侧的内容折进来。与主折射共用散射核，保留单个焦点。
    let rim = f * mix(exp2(-4.6 * t), ray.reflection, 0.14);
    let limit = min(1.06 * min(halfsize.x, halfsize.y), 1.35 * params.style.y);
    let shift = rim * min(2.75 * surface.width * params.style.w, limit);
    let s = p - travel * (magnify + n * ray.offset) - scale * n * shift;
    // 低雾度保留壁纸上的细线。菜单、工具栏等覆盖文字的表面需要更宽的散射范围。
    let strength = params.style.z;
    let radius = mix(2.4, 6.6, depth) + 8.8 * smoothstep(0.09, 0.46, strength);
    // 表面越陡，散射核覆盖的背景越宽，避免文字在边缘缩成亮点。
    let r = scale * (radius * mix(0.3, 1., interior) + 0.39 * shift);
    let taps = select(48,16,depth < 0.45);
    let stride = r*1.4/sqrt(f32(taps));
    let weights = vec3<f32>(0.2126, 0.7152, 0.0722);
    let center = color(s);
    let center_luma = dot(center, weights);
    var fog = center * 0.04;
    var square = center_luma * center_luma * 0.04;
    // 黄金角递推，避免每个采样点重新计算两次三角函数。
    var axis_sample = vec2<f32>(1.,0.);
    let rotate = mat2x2<f32>(vec2<f32>(-0.7373689,0.6754903),vec2<f32>(-0.6754903,-0.7373689));
    for(var i=0;i<taps;i++){
        let delta = axis_sample*sqrt(f32(i)+0.5)*stride;
        let sample_color = color(s + delta);
        let luminance = dot(sample_color, weights);
        // 外圈权重渐弱，避免均匀圆盘的边界在细线上形成重影。半步取样保证权重和为 0.96。
        let weight = 1.92 / f32(taps) * (1. - (f32(i) + 0.5) / f32(taps));
        fog += weight * sample_color;
        square += weight * luminance * luminance;
        axis_sample = rotate * axis_sample;
    }
    // 复用散射样本的亮度方差。正文滚入导航时抑制细碎笔画，纯色区域保留原色。
    let mean = dot(fog, weights);
    let busy = smoothstep(0.004, 0.044, square - mean * mean);
    // 用当前字色所需的明暗差反推最低混合量，避免中间亮度被压成同一片灰。
    let dark = params.composite.z > 0.5;
    let base = select(vec3<f32>(1.), vec3<f32>(0.025, 0.055, 0.12), dark);
    let luma = dot(fog, weights);
    let tint = clamp(mix(vec3<f32>(luma), fog, 1.09), vec3<f32>(0.), vec3<f32>(1.));
    let value = dot(tint, weights);
    // 浅底导航只需托住深色标签。让滚动文字略微变暗，避免笔画周围反向泛白。
    let threshold = select(0.64 + 0.018 * busy, 0.405 - 0.10 * busy, dark);
    let required = select(threshold - value, value - threshold, dark) / max(abs(dot(base, weights) - value), 0.001);
    let amount = max(strength, saturate(required) * smoothstep(0., 0.09, strength));
    // 清透面只柔化下层纹理，明暗对比留给随后绘制的字形。
    let body = select(mix(tint, base, amount * mix(0.16, 1., interior)), fog, params.composite.w > 0.5);
    let light = lens_finish(surface, scale, mean);
    let glass = body * (1. - light.a) + light.rgb;
    return mix(vec4<f32>(shadow,c.a), vec4<f32>(glass,1.), smoothstep(-aa,aa,d));
}
