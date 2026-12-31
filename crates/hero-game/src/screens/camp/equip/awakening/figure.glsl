#version 100
#ifdef GL_ES
precision highp float;
#endif
varying lowp vec4 pigment;
varying mediump vec2 uv;
uniform sampler2D Texture;

void main() {
    vec2 cells = max(vec2(1.),floor(pigment.rg*255.+.5));
    vec2 stepUV = 1./(cells*vec2(256.,208.));
    vec4 ink = texture2D(Texture,uv);
    vec4 nearby = .25*(texture2D(Texture,uv+vec2(stepUV.x,0.))
                     + texture2D(Texture,uv-vec2(stepUV.x,0.))
                     + texture2D(Texture,uv+vec2(0.,stepUV.y))
                     + texture2D(Texture,uv-vec2(0.,stepUV.y)));
    // 只提亮或压暗原有线条，保持透明边缘和披风的柔和过渡。
    float detail = dot(ink.rgb-nearby.rgb,vec3(.299,.587,.114));
    float gain = smoothstep(.48,.97,min(ink.a,nearby.a));
    vec3 rgb = clamp(ink.rgb+gain*clamp(.83*detail,-.09,.09),0.,1.);
    gl_FragColor = vec4(rgb*ink.a,ink.a);
}
