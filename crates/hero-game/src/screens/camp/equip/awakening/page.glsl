#version 100
#ifdef GL_ES
precision highp float;
#endif
varying lowp vec4 pigment;
varying mediump vec2 uv;
uniform sampler2D Texture;

// 墨痕的粗边由纸面纹理决定，细丝沿画笔前进方向分叉。
float hash(vec2 p) {
    vec3 h=fract(p.xyx*vec3(.1031,.1030,.0973));
    h+=dot(h,h.yzx+33.33);
    return fract((h.x+h.y)*h.z);
}
float paper(vec2 p) {
    vec2 q=floor(p),a=fract(p);
    a=a*a*(3.-2.*a);
    return mix(mix(hash(q),hash(q+vec2(1.,0.)),a.x),
               mix(hash(q+vec2(0.,1.)),hash(q+1.),a.x),a.y);
}
float ink(vec2 p) {
    return .56*paper(p)+.29*paper(p*2.07+9.)+.15*paper(p*4.81-2.);
}
vec3 light(float k){
    return k<.25 ? vec3(1.,.56,.15) : (k<.75 ? vec3(.08,.94,.77) : vec3(1.,.20,.038));
}
const vec3 gold=vec3(1.,.75,.33);
const vec3 ivory=vec3(1.,.965,.80);
const vec3 dark=vec3(.025,.028,.04);
void main(){
    float k=pigment.r;
    float q=pigment.g;
    float mode=pigment.b;
    vec2 p=uv;
    vec3 hue=light(k);
    float a=1.;
    vec3 c=dark;
    if(mode < .12){
        // 保留原景深，关羽为青山冷月，张飞保留江面火光。
        vec3 art=texture2D(Texture,p).rgb;
        float l=dot(art,vec3(.30,.56,.14));
        if(k>.25 && k<.75) art=mix(art,vec3(.014,.09,.13)+vec3(.64,1.18,1.08)*l, .94);
        if(k>.75) art=art*vec3(.94,.85,.80)+vec3(.002,.026,.06);
        float key=smoothstep(.15,.7,p.x)*(1.-smoothstep(.85,1.15,p.x));
        c=mix(dark,art,.34+key*.62);
        c*=.98-.28*length(p-.5);
        c=mix(c,dark,smoothstep(.57,.96,p.y)*.91);
        c*=.65+.35*q;
    } else if(mode < .38){
        // 将相原画从飞白中显影。沿头巾和甲胄轮廓留一层暖色亮边。
        vec4 art=texture2D(Texture,p);
        float n=ink(p*vec2(13.,8.));
        float s=paper(p*vec2(61.,223.));
        float reveal=q*1.65-.32-p.y*.78-p.x*.25+(n-.5)*.55+(s-.5)*.135;
        float feather=1.-smoothstep(.63,.95,p.y+.1*(.5-n));
        float rim=1.-smoothstep(.0,.144,abs(reveal));
        a=art.a*smoothstep(-.04,.03,reveal)*feather;
        float lum=dot(art.rgb,vec3(.32,.54,.14));
        c=mix(art.rgb,vec3(.04,.019,.023)+lum*(.50+hue*.54),.18);
        c+=hue*rim*.65+gold*rim*smoothstep(.64,.89,s);
        c*=.62+.38*smoothstep(.015,.29,p.x);
    } else if (mode < .62){
        // 收势落墨，刻意留下干笔和金箔的断口。
        float n=ink(p*vec2(7.,18.));
        float s=paper(p*vec2(55.,152.));
        float d=p.y-.18-.06*sin(5.*p.x)-.32*(n-.5)-.08*(s-.5);
        float edge=1.-smoothstep(.0,.039,abs(d));
        a=smoothstep(-.025,.06,d);
        c=dark*(.68+n*.53)+hue*.045*(1.-p.y);
        c+=gold*edge*smoothstep(.45,.81,s)*.73;
        a=max(a,edge*smoothstep(.39,.82,s));
    } else if(mode < .9){
        // 军帐与舞台都在整幅被墨覆盖后才切换，两侧共用同一条湿边。
        // 桃花自下而上，青龙弯刃侧掠，蛇矛由中央撕开两道火口。
        float side=sign(p.x-.5);
        if(k<.25) p=vec2(1.-p.y,p.x);
        if(k>.75) p.x=abs(2.*p.x-1.);
        if(mode>.76) p.x=1.-p.x;
        float y=p.y+.11*p.x;
        float n=ink(vec2(p.x*3.2,y*(k>.75 ? 13. : 5.)+side*step(.75,k)*3.));
        float s=paper(vec2(p.x*19.,y*146.));
        float v=p.y-.5;
        float bend=k<.25 ? .094*sin(6.28*p.y+.42) : (k<.75 ? .84*v*v-.39*v-.14 : .126*sin(11.*p.y));
        float d=q*2.-.5-p.x+bend+(k>.75 ? .44 : .28)*(n-.5)+.055*(s-.5);
        d=mix(d,1.,smoothstep(.95,1.,q));
        d=mix(-1.,d,smoothstep(.0,.05,q));
        float wet=1.-smoothstep(.0,.062,abs(d));
        a=smoothstep(-.028,.01,d);
        c=dark*(.45+n*.78)+hue*(.08*n+.09*wet);
        c+=wet*wet*(hue*1.08+ivory*smoothstep(.59,.90,s));
        a=max(a,wet*.82);
    } else {
        // 带状网格取样，行笔时细纹与主笔同向运动，前端聚亮，尾部散开。
        hue=light(pigment.g);
        float n=ink(vec2(6.*p.x-k*5.,3.6*p.y));
        float y=p.y+(n-.5)*.33;
        float silk=ink(vec2(11.*p.x-k*13.,y*22.+n*1.8));
        float dry=paper(vec2(32.*p.x-k*25.,y*117.));
        float r=abs(y)+.52*(silk-.5)+.16*(dry-.5);
        float core=1.-smoothstep(.0,.16,abs(y));
        float glow=1.-smoothstep(.02,.72,r);
        float tip=smoothstep(.0,.14,p.x)*(1.-smoothstep(.91,1.,p.x));
        float edge=1.-smoothstep(.56,.92,r+.4*(.5-n));
        a=edge*tip;
        c=hue*(glow*1.1+.14)+ivory*(core*.88+.36*smoothstep(.68,.82,silk));
        gl_FragColor=vec4(c*a,a*(.84-.55*glow))*pigment.a;
        return;
    }
    gl_FragColor=vec4(c*a,a)*pigment.a;
}
