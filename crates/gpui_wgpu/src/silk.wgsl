// 连续流面，柔焦由边缘宽度解析积分近似。位置与背景处在同一设备坐标系。
fn silk(uv:vec2<f32>, drift:vec2<f32>)->vec3<f32> {
    let x=uv.x+drift.x*0.032;
    let y=uv.y+drift.y*0.042+0.046;
    let cyan=vec3<f32>(0.37,0.90,1.0);
    let azure=vec3<f32>(0.16,0.42,0.98);
    let iris=vec3<f32>(0.44,0.30,0.96);
    let white=vec3<f32>(1.);
    let rose=vec3<f32>(1.0,0.79,0.91);
    var sky=mix(vec3<f32>(0.68,0.86,1.),vec3<f32>(0.92,0.87,1.),smoothstep(-0.52,0.47,x+0.16*y));
    sky=mix(sky,white,0.80*exp(-5.0*abs(y+0.31+x*0.26)));
    sky=mix(sky,rose,0.47*smoothstep(0.20,0.65,x-0.38*y));
    let top=y-0.13*sin(x*4.8-0.76)+0.39*x+0.205;
    sky=mix(sky,vec3<f32>(0.28,0.52,1.0),0.59*smoothstep(-0.03,0.55,-top));
    sky=mix(sky,white,exp(-abs(top)*12.0)*0.37);
    let v=y+0.28*x-0.14*sin(4.15*x+1.6)-0.06;
    let edge=0.001;
    let d=v+0.19+0.2*sin(3.1*x-0.6);
    let glow=mix(cyan,iris,smoothstep(-0.79,0.51,x));
    var c=mix(sky,mix(glow,white,0.46),smoothstep(-edge,edge,d)*exp(-max(d,0.)*3.0));
    c=mix(c,white,0.9*exp(-abs(d)*110.0));
    let t=v+0.075*sin(5.1*x-0.90)+0.29;
    let tint=mix(mix(cyan,azure,smoothstep(-0.6,0.1,x)),iris,smoothstep(0.03,0.68,x));
    let wave=mix(tint,white,0.06+0.82*smoothstep(-0.07,0.32,t));
    c=mix(c,wave,smoothstep(-edge,edge,t)*0.91);
    c=mix(c,white,0.88*exp(-abs(t)*84.));
    let l=v-0.025-0.12*sin(x*4.65+2.35);
    c=mix(c,vec3<f32>(0.04,0.28,0.93),0.34*exp(-abs(l+0.061)*16.0)*smoothstep(-0.4,0.6,-x));
    let edge2=mix(white,mix(azure,iris,smoothstep(-0.48,0.67,x)),smoothstep(-0.04,0.23,l));
    c=mix(c,edge2,smoothstep(-edge,edge,l)*0.76);
    c=mix(c,white,0.94*exp(-abs(l)*92.));
    let f=y+0.33*x+0.117*sin(x*5.2)-0.128;
    let ripple=mix(mix(azure,cyan,0.36),vec3<f32>(0.78,0.53,1.0),smoothstep(-0.22,0.45,x));
    let last=mix(ripple,white,0.08+0.82*smoothstep(-0.01,0.43,f));
    c=mix(c,last,smoothstep(-edge,edge,f));
    c=mix(c,white,0.92*exp(-abs(f)*135.));
    let g=y-0.09*x+0.085*sin(x*5.7+0.7)-0.37;
    c=mix(c,mix(white,cyan,0.27+0.22*sin(5.*x)),smoothstep(-edge*5.0,edge*5.0,g)*0.47);
    c=mix(c,white,0.86*exp(-abs(g)*120.));
    let line=f-0.043+0.035*cos(x*6.9+1.6);
    let spin=mix(vec3<f32>(0.22,0.64,1.0), vec3<f32>(0.28,0.17,0.9),smoothstep(-0.63,0.7,x));
    c=mix(c,spin,0.45*exp(-abs(line)*10.)*smoothstep(-0.08,0.03,line));
    c=mix(c,white,0.87*exp(-abs(line)*210.));
    let line2=l+0.058+0.049*sin(5.3*x+1.62);
    c=mix(c,white,0.84*exp(-abs(line2)*190.));
    c=mix(c,white,0.37*exp(-abs(line2+0.009)*290.));
    let fold=t+0.026+0.022*cos(8.*x-0.4);
    c=mix(c,vec3<f32>(1.),0.7*exp(-abs(fold)*122.));
    let alt=-0.195+0.39*x+0.096*sin(x*4.1+0.7);
    c=mix(c,white,0.22*exp(-abs(y-alt)*30.));
    return c;
}

// 以矩形为坐标原点，窗口缩放或滚动时高光随材质一起移动。
fn liquid_wallpaper(p: vec2<f32>, b: Bounds, mat: Hsla) -> vec3<f32> {
    let local = p-b.origin;
    if mat.h == 0.84375 {
        let uv = (local-b.size*0.5)/max(b.size.y,b.size.x*0.55);
        let tilt = (vec2<f32>(mat.s,mat.l)-vec2<f32>(0.5))*2.;
        return silk(uv,tilt);
    }
    let q = local/b.size;
    // 左侧保留安静的标题区，光带落在导航下和右侧。底部精确过渡到页底色。
    let swirls = silk(vec2<f32>((q.x-0.5)*1.32,(q.y-0.46)*0.87),vec2<f32>(0.));
    let paper = vec3<f32>(0.953,0.965,0.988);
    let calm = mix(vec3<f32>(0.849,0.927,1.),vec3<f32>(0.958,0.959,1.),q.x);
    let strength = (0.32+0.56*smoothstep(0.15,0.94,q.x))*(1.-0.45*smoothstep(0.08,0.45,q.y));
    return mix(mix(calm,swirls,strength),paper,smoothstep(0.37,1.0,q.y));
}
