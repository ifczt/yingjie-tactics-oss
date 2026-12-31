#version 100
#ifdef GL_ES
precision highp float;
#endif
uniform sampler2D _ScreenTexture;
varying mediump vec2 uv;
varying mediump vec4 props;
varying highp vec2 screen;
void main() {
    float t = props.x;
    float r = length(uv);
    float f = smoothstep(0., 0.09, t) * (1.-smoothstep(0.47, 1., t));
    float front = (r - (0.08 + 0.85*t)) * 12.;
    vec2 delta = vec2(uv.x, -uv.y) * front * exp2(-front*front) * 0.026;
    if (props.y > 0.5) {
        float w = sin(uv.y*21.-t*26.+sin(uv.x*19.+t*6.));
        delta = vec2(0.0022*w, 0.0032*sin(uv.x*18.+w-t*15.));
        delta *= smoothstep(-0.06,0.66,-uv.y);
    }
    float a = f * (1. - smoothstep(0.66,0.98,r));
    gl_FragColor = texture2D(_ScreenTexture,screen+delta*f*props.zw) * a;
}
