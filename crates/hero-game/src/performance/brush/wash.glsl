#version 100
// 武圣断岳：纸纹随笔锋走，按动作进度取样。预乘透明度，亮刃保留额外光能。
#ifdef GL_ES
precision highp float;
#endif
varying lowp vec4 pigment;
varying mediump vec2 uv;
uniform sampler2D Texture;

float grain(vec2 p) {
    vec3 h = fract(p.xyx*vec3(.1031,.1030,.0973));
    h += dot(h,h.yzx+33.33);
    return fract((h.x+h.y)*h.z);
}
float pulp(vec2 p) {
    vec2 a=floor(p), f=fract(p);
    f=f*f*(3.-2.*f);
    return mix(mix(grain(a),grain(a+vec2(1.,0.)),f.x),
               mix(grain(a+vec2(0.,1.)),grain(a+1.),f.x),f.y);
}
float fibres(vec2 p) {
    return pulp(p)*.55 + pulp(p*2.11+12.)*.28 + pulp(p*4.62-3.)*.17;
}

// 立绘只在两条飞白之间显影。眉眼始终朝向目标，不拉伸头像。
vec4 portrait(vec2 v, float open, float burn) {
    float x=v.x, y=v.y + (v.x-.5)*.46;
    vec2 st=vec2(x*5., y*24.+.7*sin(x*9.));
    float n=fibres(st);
    float hair=pulp(st*vec2(3.,5.));
    float rip=(n-.5)*.33 + (hair-.5)*.10;
    float ends=abs(x-.5)*2.;
    float edge=.73-abs(y) - .46*ends*ends -rip - (1.-open)*.52;
    float dist=min(edge, 1.26*open-.08-x+(.5-n)*.48);
    dist=min(dist,x-.035-burn*1.15+(.5-n)*.51);
    float cover=smoothstep(-.06,.025,dist)*(1.-smoothstep(.7,.98,ends));
    float fleck=smoothstep(.69,.82,hair);
    float gold=(1.-smoothstep(.004,.038,abs(edge-.02)))*(.18+.82*fleck);
    float smoke=fibres(vec2(x*12.,y*4.));
    vec3 bg=mix(vec3(.025,.006,.033), vec3(.85,.015,.025), smoothstep(.26,.87,n+smoke*.22));
    vec2 tc=vec2(.41-(x-.5)*1.68, .355 + v.y*.26);
    // 0 保留三阶的原笔触。1–6 依次为关、张、刘两条终阶路线。
    float style=floor(pigment.b*32.+.5);
    if(style>.5) {
        vec2 pivot=style<2.5 ? vec2(.30,.35) : (style<4.5 ? vec2(.69,.404) : vec2(.59,.385));
        tc=pivot+vec2((x-.5)*(style<2.5 ? -1.66 : 1.66),v.y*.226);
    }
    vec3 art=texture2D(Texture,clamp(tc,.001,.999)).rgb;
    float light=dot(art,vec3(.38,.48,.14));
    vec3 ink=mix(vec3(.024,.005,.035),vec3(.85,.022,.028),smoothstep(.1,.62,light));
    ink=mix(ink,vec3(1.,.72,.32),smoothstep(.42,.83,light));
    vec3 face=mix(ink,art, .42);
    float show=smoothstep(.005,.16,min(tc.x,1.-tc.x)+rip*.25);
    float rim=smoothstep(.11,.66,abs(y));
    vec3 c=mix(bg,face,show);
    c=mix(c,vec3(.12,.005,.014),rim*.35);
    c+=vec3(1.,.39,.042)*(gold+fleck*rim*.33+smoothstep(.56,.87,smoke)*ends*.6);
    c+=vec3(1.,.4,.035)*max(0.,1.-abs(dist-.05)*11.)*(1.-open+burn);
    if(style>.5){
        vec3 hue=style<1.5 ? vec3(.94,.08,.015) :
                 style<2.5 ? vec3(.12,.27,.95) :
                 style<3.5 ? vec3(.97,.22,.015) :
                 style<4.5 ? vec3(.05,.59,.90) :
                 style<5.5 ? vec3(.018,.70,.49) : vec3(.55,.13,.90);
        vec3 shade=vec3(.012,.005,.035)+hue*.027;
        vec3 foil=vec3(1.,.73,.26);
        vec3 wash=mix(shade,hue,smoothstep(.27,.94,n+smoke*.18));
        vec3 tint=mix(shade,hue,smoothstep(.10,.59,light));
        tint=mix(tint,vec3(1.,.83,.51),smoothstep(.38,.83,light));
        c=mix(wash,mix(tint,art,.44),show);
        c=mix(c,shade,rim*.44);
        float gild=smoothstep(.58,.86,smoke)*ends;
        c+=foil*(gold+fleck*rim*.44+gild*.72);
        c+=(hue+foil)*max(0.,1.-abs(dist-.04)*14.)*(1.-open+burn);
    }
    return vec4(c*cover,cover);
}

vec4 cloud(vec2 v,float phase,float heat) {
    vec2 p=vec2(v.x*2.-1.,v.y);
    vec2 s=p*2.7+phase*31.;
    float r=dot(p,p);
    float n=fibres(s+fibres(s*1.2)*2.4);
    float density=(1.-smoothstep(.05,.96,r)) * smoothstep(.23,.67,n);
    vec3 soot=mix(vec3(.021,.009,.039),vec3(.31,.017,.035),n*n);
    float edge=smoothstep(.45,.77,n)*smoothstep(.0,.23,r);
    vec3 c=soot+heat*(vec3(.91,.085,.008)*edge + vec3(.36,.014,.006));
    return vec4(c*density,density);
}

vec4 slash(vec2 v,float phase,float heat) {
    float x=v.x;
    float y=v.y;
    vec2 st=vec2(x*8.-phase*10.,y*5.);
    float n=fibres(st+vec2(0.,1.85*pulp(st*.87)));
    float k=y+(.52-n)*(.051+.55*abs(y));
    float streak=fibres(vec2(x*13.-phase*18.,k*41.+n*2.7));
    float dry=pulp(vec2(x*24.-phase*23.,k*122.));
    float r=abs(k) + (streak-.49)*.41 + (dry-.5)*.13;
    float env=smoothstep(0.,.07,x)*(1.-smoothstep(.89,1.,x));
    float base=(1.-smoothstep(.45,.87,r+(.55-n)*.85)) * env;
    float glow=1.-smoothstep(.02,.70,r);
    float fire=1.-smoothstep(.012,.29,r);
    float core=1.-smoothstep(.022,.106,abs(k)+.026*(dry-.5));
    vec3 coat=mix(vec3(.025,.004,.026),vec3(.41,.005,.018),glow);
    vec3 lit=vec3(.98,.035,.006)*glow + vec3(.98,.56,.06)*fire + vec3(1.,.96,.86)*core;
    lit+= vec3(1.,.33,.017)*smoothstep(.67,.86,streak)*glow;
    return vec4((coat+lit*heat)*base, base*(.93-.44*heat*glow));
}
void main(){
    vec4 c;
    if (pigment.b<.25) c=portrait(uv,pigment.r,pigment.g);
    else if(pigment.b<.75) c=cloud(uv,pigment.r,pigment.g);
    else c=slash(uv,pigment.r,pigment.g);
    gl_FragColor=c*pigment.a;
}
