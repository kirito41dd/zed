// 表面几何统一使用逻辑像素。正距离在轮廓内，法线在四条直边和圆角处连续。
const MAX_LENS_BEVEL: f32 = 16.0;

struct LensSurface {
    inside: f32,
    normal: vec2<f32>,
    uv: vec2<f32>,
    width: f32,
    slope: f32,
}

fn lens_surface(point: vec2<f32>, half_extent: vec2<f32>, corner: f32) -> LensSurface {
    let short = min(half_extent.x, half_extent.y);
    let radius = clamp(corner, 0., short);
    let offset = abs(point) - half_extent + vec2<f32>(radius);
    let outside = max(offset, vec2<f32>(0.));
    let extent = length(outside);
    let inside = radius - extent - min(max(offset.x, offset.y), 0.);
    let axis = select(vec2<f32>(0.,1.), vec2<f32>(1.,0.), offset.x > offset.y);
    let normal = sign(point) * select(axis, outside / max(extent, 0.0001), extent > 0.0001);
    // 倒角在靠近平台时平滑收束，中心不会随距边缘最近的方向翻转。
    let bevel = mix(3.5, MAX_LENS_BEVEL, smoothstep(6., 52., short));
    let width = max(0.01, min(min(0.68 * short, max(radius, 3.)), bevel));
    let t = saturate(1. - inside / width);
    let slope = 0.998 * t * t * (3. - 2. * t);
    return LensSurface(inside, normal, point / max(half_extent, vec2<f32>(0.01)), width, slope);
}

// 截面近似为弧形入射面和平底，光线从屏幕法向射入。按折射率分别求
// 玻璃内的横移和离开平底后到背景的横移。只需一维标量，不用逐像素步进。
struct LensRay {
    offset: f32,
    reflection: f32,
}

fn lens_ray(surface: LensSurface, ior: f32) -> LensRay {
    let sine = surface.slope;
    let cosine = sqrt(1. - sine * sine);
    let exit_sine = sine * (sqrt(ior * ior - sine * sine) - cosine);
    let glass_tangent = exit_sine * inverseSqrt(ior * ior - exit_sine * exit_sine);
    // 掠射时将出射方向限制在有限的屏幕范围内，全反射区连续转为侧壁反光。
    let critical = smoothstep(0.91, 1.04, exit_sine);
    let air_tangent = min(1., exit_sine) * inverseSqrt(max(0., 1. - exit_sine * exit_sine) + 0.14);
    let height = 0.52 + 0.59 * cosine;
    let offset = surface.width * (height * glass_tangent + 0.18 * air_tangent);
    // 在接触线平滑收住主折射，侧壁反光另按掠射角计算。
    let travel = max(0., surface.inside) / surface.width;
    let bend = offset / (1. + 1.05 * offset / surface.width);
    return LensRay(bend * (1. - exp2(-3. * travel)), critical);
}

fn lens_band(distance: f32, width: f32) -> f32 {
    let x = distance / width;
    return exp2(-x * x);
}

// 同时供真实折射面与静止小控件使用。返回预乘的反射光和被遮挡的透射比例。
// 光带随表面方向和位置移动，避免正对光源的整段长边被刷成纯白色。
fn lens_finish(surface: LensSurface, scale: f32, brightness: f32) -> vec4<f32> {
    let d = max(surface.inside, 0.);
    if d > surface.width { return vec4<f32>(0.); }
    let n = surface.normal;
    let uv = surface.uv;
    let large = smoothstep(4., 16., surface.width);
    let unit = mix(0.66, 1.02, large);
    let antialias = 0.44 / scale;
    let sun = dot(n, vec2<f32>(-0.48,-0.877));
    let glint = abs(dot(n, normalize(vec2<f32>(0.40 + uv.x * uv.y * 0.44, 1.))));
    let light = smoothstep(0.12, 1., glint);
    let lateral = 1. - abs(n.y);
    let strip = lens_band(uv.x - 0.44 * n.y, 0.62);
    let edge = lens_band(d - 0.32 * unit, max(antialias, 0.36 * unit));
    let specular = lens_band(d - 1.05 * unit, max(antialias, 0.58 * unit));
    let depth = d / surface.width;
    let wall = lens_band(depth - 0.25, 0.19);
    let inner = lens_band(depth - 0.51, 0.20);
    let lens = 1. - smoothstep(0.56, 1., depth);
    let fresnel = surface.slope * surface.slope;
    let key = max(0., sun);
    let fill = max(0., -sun);
    // 亮背景靠接触线显出厚度，暗背景留一线反光。光带随法线收窄，
    // 避免在长直边铺出等亮的白线。
    let bright = smoothstep(0.18, 0.88, brightness);
    let glancing = 0.28 + 0.72 * strip;
    let dark = saturate(edge * (0.09 + 0.24 * bright + 0.16 * lateral + 0.12 * fill)
        + wall * (0.014 + 0.049 * lateral + 0.042 * fill) + 0.012 * fresnel);
    let highlight = 0.10 + light * (0.20 + 0.65 * strip) + 0.18 * lateral * abs(sun);
    let shine = saturate(specular * highlight * (0.94 + 0.06 * bright)
        + fresnel * (0.018 + 0.047 * key) + wall * 0.046 * key * glancing
        + inner * (0.012 + 0.07 * fill) * glancing);
    let reflection = mix(vec3<f32>(0.84, 0.94, 1.), vec3<f32>(1.), max(strip, key));
    let attenuation = dark * (1. - shine);
    return lens * vec4<f32>(reflection * shine + vec3<f32>(0.028,0.057,0.118) * attenuation, shine + attenuation);
}
