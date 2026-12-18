// --- subpixel sprites --- //

// Subpixel sprites share the monochrome sprite layout and vertex shader.

struct SubpixelSpriteFragmentOutput {
    @location(0) @blend_src(0) foreground: vec4<f32>,
    @location(0) @blend_src(1) alpha: vec4<f32>,
}

@fragment
fn fs_subpixel_sprite(input: MonoSpriteVarying) -> SubpixelSpriteFragmentOutput {
    var sample = textureSample(t_sprite, s_sprite, input.tile_position).rgb;
    // 与灰度绘制共享扩展后的顶点。亚像素覆盖率须逐通道限制在字形内。
    let extent = vec2<f32>(textureDimensions(t_sprite, 0));
    let point = input.tile_position * extent;
    if input.shadow_scale > 0. {
        sample = glyph_mask(point,input.glyph_bounds,1. / extent);
    }
    if (gamma_params.is_bgr != 0u) {
        sample = sample.bgr;
    }
    let alpha_corrected = apply_contrast_and_gamma_correction3(sample, input.color.rgb, gamma_params.subpixel_enhanced_contrast, gamma_params.gamma_ratios);

    // Alpha clip after using the derivatives.
    if (any(input.clip_distances < vec4<f32>(0.0))) {
        return SubpixelSpriteFragmentOutput(vec4<f32>(0.0), vec4<f32>(0.0));
    }

    var out = SubpixelSpriteFragmentOutput();
    if input.shadow_scale > 0. {
        let shade = glyph_shade(point,input.glyph_bounds,1. / extent,input.shadow_scale,input.compact_shadow != 0u);
        let shadow = shade * (1. - alpha_corrected);
        let alpha = alpha_corrected + shadow;
        let color = (alpha_corrected * input.color.rgb + shadow * GLYPH_SHADE_COLOR) / max(alpha,vec3<f32>(0.0001));
        out.foreground = vec4<f32>(color,1.);
        out.alpha = vec4<f32>(input.color.a * alpha, 1.);
        return out;
    }
    out.foreground = vec4<f32>(input.color.rgb, 1.0);
    out.alpha = vec4<f32>(input.color.a * alpha_corrected, 1.0);
    return out;
}
