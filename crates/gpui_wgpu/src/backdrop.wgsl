// 仅从同一帧的下层颜色附件采样，和前景绘制不共享可写附件。
struct Params {
    rect: vec4<f32>,
    style: vec4<f32>,
    clip: vec4<f32>,
    shadow: vec4<f32>,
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
    let rect = params.rect;
    let scale = max(params.style.x,0.25);
    let halfsize = rect.zw*0.5/scale;
    let x = (p-rect.xy)/scale-halfsize;
    if any(p < clip.xy) || any(p >= clip.xy+clip.zw) || any(abs(x)>halfsize+vec2<f32>(34.)) {
        return c;
    }

    // 圆角矩形的有符号距离和向外法线。在长边中部也能连续折射。
    let radius = min(params.style.y,min(halfsize.x,halfsize.y));
    let q = abs(x)-halfsize+vec2<f32>(radius);
    let v = max(q,vec2<f32>(0.));
    let d = radius-length(v)-min(max(q.x,q.y),0.);
    let axis = select(vec2<f32>(0.,1.),vec2<f32>(1.,0.),q.x>q.y);
    let n = sign(x)*select(axis,v/max(0.001,length(v)),length(v)>0.001);
    // 小控件的倒角和阴影随短边收窄，避免在相邻标签上出现整片暗影。
    let depth = smoothstep(18.,32.,min(halfsize.x,halfsize.y));
    let shade = params.shadow.x*mix(0.035,0.10,depth)*exp(-abs(d+mix(1.5,4.,depth))*mix(0.42,0.12,depth));
    let shadow = c.rgb*(1.-shade*smoothstep(-0.7,1.0,n.y)*(1.-smoothstep(20.,34.,-d)));
    if d < -0.65 { return vec4<f32>(shadow,c.a); }

    // 边缘折射更强，中心扩大散射半径，文字在最后一层保持清晰。
    let f = clamp(1.-d/mix(6.,12.,depth),0.,1.);
    let s = p-params.style.w*scale*n*(mix(5.8,13.2,depth)*f*f);
    let r = scale*(mix(4.5,10.6,depth)*(1.-0.88*f));
    let taps = select(48,16,depth < 0.45);
    let stride = r*1.157/sqrt(f32(taps));
    var fog = color(s)*0.04;
    // 黄金角递推，避免每个采样点重新计算两次三角函数。
    var axis_sample = vec2<f32>(1.,0.);
    let rotate = mat2x2<f32>(vec2<f32>(-0.7373689,0.6754903),vec2<f32>(-0.6754903,-0.7373689));
    for(var i=0;i<taps;i++){
        let delta = axis_sample*sqrt(f32(i)+0.5)*stride;
        fog += (0.96/f32(taps))*color(s+delta);
        axis_sample = rotate * axis_sample;
    }
    // 只在倒角处略微分离红蓝通道，保留面板内部的中性色。
    let fringe = params.style.w*scale*n*0.78*f*f;
    let separated = vec3<f32>(color(s+fringe).r, fog.g, color(s-fringe).b);
    fog = mix(fog,separated,0.23*f*f);
    let l = dot(fog,vec3<f32>(0.21,0.72,0.07));
    var tint = mix(vec3<f32>(l),fog,1.22);
    let frost = clamp(params.style.z*(1.-0.65*f)+0.13*(1.-smoothstep(0.48,0.87,l)),0.,1.);
    tint = mix(tint,vec3<f32>(0.964,0.984,1.0),frost);
    let dir = dot(n,vec2<f32>(-0.56,-0.828));
    tint *= 1.-(0.05+0.08*max(-dir,0.0))*exp(-abs(d-2.1)*0.7);
    tint = mix(tint,vec3<f32>(1.),(0.44+0.56*abs(dir))*exp(-abs(d-0.9)*0.93));
    tint += vec3<f32>(0.075)*f*max(dir,0.);
    return vec4<f32>(mix(shadow,tint,smoothstep(-0.6,0.6,d)),1.);
}
