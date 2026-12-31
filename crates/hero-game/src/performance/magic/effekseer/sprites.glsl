#version 100
#ifdef GL_ES
precision highp float;
#endif
varying mediump vec2 uv;
varying mediump vec4 props;
varying lowp vec4 ink;

// Stable lattice, advected in the sprite's local frame.
float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * vec3(.1031,.1030,.0973));
    q += dot(q, q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
float grain(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f *= f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),
               mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);
}
float folds(vec2 p) {
    mat2 m = mat2(1.66,1.22,-1.22,1.66);
    float n = 0.54*grain(p);
    p = m*p;
    n += 0.26*grain(p);
    p = m*p;
    return n + 0.14*grain(p) + 0.06*grain(m*p);
}
float sq(float x) { return x*x; }
float line(float x) { return exp2(-x*x); }

void main() {
    float style = props.x;
    float seed = props.y;
    float t = props.z;
    vec2 p = uv;
    float r = length(p);
    float alpha = ink.a*props.w*(1.-smoothstep(.56,1.,t));
    float birth = smoothstep(0.,.13,t);
    vec3 c = ink.rgb;
    vec3 hot = mix(c,vec3(1.,.98,.85),.77);
    vec3 light = vec3(0.);
    float cover = 0.;
    float edge = 1.-smoothstep(.74,.99,r);
    if (style < .5) {
        // Turbulent billows. Occluding ink interior, firelight on the lower rim.
        vec2 q = p*2.34+seed*51.+vec2(t*.48,1.46*t);
        float flow = folds(q);
        float n = folds(q*1.73 + 2.8*flow);
        float d = .54-r*.86+.84*(flow-.5)+.64*(n-.45);
        cover = smoothstep(-.18,.22,d)*birth*edge*.91;
        float rim = line((d-.08)*6.) * (.33+.54*max(p.y,0.));
        light = (vec3(.036,.023,.044) + c*(.07+.23*n+rim)*(1.-.66*t))*cover;
    } else if (style < 1.5) {
        // Ripples travel from the hot root to forks at the top of the plume.
        float h = .5-.5*p.y;
        vec2 scroll = vec2(p.x*2.76, p.y*1.77+4.2*t)+seed*16.;
        float n = folds(scroll);
        float x = p.x + h*(.21*sin(p.y*5.+t*9.+seed*12.)+.63*(n-.5));
        float f = folds(scroll*1.61+vec2(n*2.14,t*.94));
        float tongue = .67 - abs(x)*.88 - h*.72 + .83*(f-.48)+.4*(n-.48);
        float root = smoothstep(.01,.22,h)*(1.-smoothstep(.76,1.,h));
        float heat = smoothstep(-.05,.44,tongue);
        float flame = root*smoothstep(-.11,.075,tongue)*(1.-smoothstep(.7,.97,abs(p.x)));
        vec3 core = c.b>c.r ? vec3(.99,.47,1.) : vec3(1.,.83,.26);
        light = (mix(c*.72,core,heat*heat*heat)+.19*hot*line((tongue-.08)*14.))*flame;
        light += c*edge*.054*(1.-h);
        light *= birth;
        cover = flame*birth*.84;
    } else if (style < 2.5) {
        // Split basalt facets, backlit edges.
        float facet = max(dot(p,vec2(.8,.47)),dot(p,vec2(-.86,-.56)));
        float cut = max(facet,max(abs(p.x-.5*p.y)*.84,abs(p.y*.76+p.x*.13)));
        float d = .62+seed*.08-cut;
        cover = smoothstep(-.04,.025,d);
        float face = step(p.y,-.34*p.x-.18)*.32+step(p.x,.61*p.y)*.10;
        light = cover*(vec3(.064,.027,.047)+c*(face+.85*line(d*13.))*(1.-.73*t));
    } else if (style < 3.5) {
        float flash = .64+.36*sq(sin(seed*17.+t*8.));
        float streak = (1.-p.x*p.x)*line(p.y*1.8)*edge;
        light = (c*streak + hot*line(p.y*4.)*line(p.x*1.9))*flash;
    } else if (style < 4.5) {
        float a = atan(p.y,p.x+.00001);
        float orbit = r-.69;
        float flare = pow(.5+.5*cos(a*3.-t*5.),6.);
        float sparks = smoothstep(.65,.92,cos(a*18.+t*4.));
        light = c*(line(orbit*13.)*.37 + line((r-.54)*102.)*.67
                  + line((r-.8)*56.)*sparks);
        light += hot*line(orbit*79.)*(.42+flare)+c*line(orbit*5.)*flare;
        light *= birth;
    } else if (style < 5.5) {
        // Crescent at the front of a spinning wave. Split the inner edge into streaks.
        float s = smoothstep(-.69,.69,p.x);
        float outer = .81-r-.145*p.x;
        float arc = smoothstep(.13,.63,p.y)*(1.-smoothstep(.35,.68,abs(p.x)))*edge;
        float curl = grain(vec2(p.x*3.+t*6.,(r+.145*p.x)*54.+seed));
        float width = .016+.31*(1.-s)*(.24+.76*curl);
        float blade = line((outer-width*.4)/width);
        light = c*(blade + .36*line(outer*7.) + .64*line((outer-.18)*93.)*curl)
              + hot*line(outer*115.);
        light *= arc * birth;
        cover = blade*arc*birth*.44;
    } else if (style < 6.5) {
        float offset = seed*72.+floor(4.*t)*4.;
        float arc = folds(vec2(p.x*6.8,offset))-.5;
        float d = p.y-arc*1.54;
        float fork = d+.22*sin(p.x*7.+offset)+.44*(grain(vec2(offset,p.x*23.))-.5);
        float strength = (1.-smoothstep(.47,.98,abs(p.x)))*edge;
        light = (hot*line(d*82.)+c*(line(d*34.)+.32*line(d*6.)+.53*line(fork*96.)))*strength;
    } else if (style < 7.5) {
        float n = folds(p*7.+seed+vec2(t*1.3,0.));
        float d = r-.84+.093*(n-.5);
        light = c*(line(d*11.)*(.44+n*.46)+line((d+.11)*63.)*n)
              + hot*line(d*66.);
        light *= birth*edge;
    } else if (style < 8.5) {
        light = c*line(r*1.86)*birth*edge;
    } else if (style < 9.5) {
        // Ground spikes expand from the contact point and settle back into the soil.
        float h = -p.y;
        float k = smoothstep(0.,.27,t)*(1.-smoothstep(.34,.97,t));
        float d = (k-h)*.77-abs(p.x+.25*h)+.08*(grain(p*17.)-.5);
        cover = smoothstep(0.,.08,d)*smoothstep(-.04,.07,h);
        light = (vec3(.04,.018,.027)+c*(.04+.17*step(p.x,-h*.24)
                 +line((d-.06)*21.) + .68*line((p.x+h*.24)*24.)))*cover;
    } else if (style < 10.5) {
        // A dry-brush sweep behind Guan Yu. Track the accelerating point of contact.
        float head = min(1.,t*2.25);
        float arc = p.y + .34*(1.-p.x*p.x);
        float warp = folds(vec2(p.x*3.-t*5., arc*4.));
        vec2 paper = vec2(2.9*p.x-4.*t, arc*13.+2.1*warp);
        float n = folds(paper);
        float lead = 1.-smoothstep(1.76*head*head-1.33,1.76*head*head-.85,p.x+.35*(n-.38));
        float fade = lead * (1.-smoothstep(.54,.985,abs(p.x))) * birth
                   * (1.-smoothstep(.3,.8,t+.33*(n-.5))) * (1.-smoothstep(.81,.99,abs(p.y)));
        float thread = grain(paper*vec2(1.7,4.));
        float d = (.43 + .06*p.x + .75*(n-.51))*(1.-p.x*p.x)-abs(arc+.23*(warp-.44));
        float heat = line((d+.02)*6.) * smoothstep(.18,.72,thread);
        cover = smoothstep(-.12,.02,d)*fade*.94;
        light = vec3(.064,.012,.019)*cover
              + (c*(heat+line(d*3.)*.11)+hot*heat*heat*.64)*fade;
    } else if (style < 12.5) {
        // Curved, folded peach petals and pointed leaves. The phase follows the individual
        // Effekseer instance when several emitters release on the same action frame.
        float leaf = step(11.5,style);
        float roll = sin(seed*26.+t*6.7);
        float x = p.x;
        float y = (p.y+.15*(1.-x*x)*roll)/(.68+.32*abs(roll));
        float shape = max(0.,1.-x*x);
        float side = mix(sqrt(shape)*(.64+.29*x),shape*.81,leaf);
        float notch = (1.-leaf)*.16*line(y*7.)*smoothstep(.48,.94,x);
        float d = min(side-abs(y),.965-x-notch);
        float fill = smoothstep(-.05,.075,d)*birth;
        float vein = line((abs(y)-.35*fract(x*4.))*31.)*leaf*.18;
        float lip = line((d-.05)*10.)*.29;
        float mid = line(y*13.)*mix(.13,.28,leaf);
        vec3 tint = mix(c*vec3(.8,.39,.41), c*.46,leaf);
        light = mix(tint,c,.42+.41*smoothstep(-.1,.16,y*roll)+x*.12);
        light += hot*(lip+mid+vein+.14*shape);
        cover = fill*.95;
        light *= fill;
    } else if (style < 13.5) {
        // Hammered foil catches a short highlight as it tumbles past the new armour.
        float x=p.x/(.24+.76*abs(sin(seed*14.+t*8.)));
        float d=.78-abs(x+p.y*.27)-abs(p.y)*.84;
        float glint=pow(max(0.,cos(t*10.+seed*44.)),12.);
        cover=smoothstep(-.1,.07,d)*birth*.89;
        light=(c*(.67+step(.0,x)*.3)+hot*(glint+line(d*15.)*.62))*cover;
        light+=c*edge*.18*birth;
    } else if (style < 14.5) {
        // Refracted blue edge, white caustic and a thinner tail on thrown spray.
        vec2 q = vec2(p.x*(1.22-.48*p.y),p.y+.07);
        float d = .81-length(q);
        float rim = line((d-.07)*12.);
        float shine = line(length((q+vec2(.24,.37))*vec2(6.,4.)));
        cover = smoothstep(-.09,.05,d)*birth;
        light = (c*(.35+.27*p.y+rim*.56)+hot*(shine+rim*.68))*cover;
        cover *= .71;
    } else if (style < 15.5) {
        // Folded paper talisman, ink border and broken central strokes.
        float x = p.x/(.57+.27*sin(seed*12.+t*7.));
        vec2 q = vec2(x,p.y+.14*sin(3.*x+seed*8.+t*9.));
        float d = .82-max(abs(q.x),abs(q.y));
        float bars = line((abs(fract(q.y*4.+seed)-.5))*9.)*step(abs(x),.48);
        float script = max(bars,line((x-.18*sin(q.y*17.))*8.))*step(abs(q.y),.57);
        cover = smoothstep(-.07,.05,d)*birth;
        light = (mix(c,vec3(.15,.04,.09),script*.84)+hot*line((d-.12)*23.)*.64)*cover;
    } else if (style < 17.5) {
        // Continuous weapon trails. X runs from the torn tail to the moving edge.
        // Their opacity is driven by the attack clock, independent of particle lifetime.
        float x = p.x;
        float taper = sqrt(max(0.,4.*x*(1.-x)));
        float y = p.y/max(.08,taper);
        float fade = smoothstep(0.,.19,x)*(1.-smoothstep(.96,1.,x));
        float n = folds(vec2(x*4.8-t*5.,y*6.+seed));
        float grainy = grain(vec2(x*9.-t*8.,y*41.+n*2.));
        vec3 gold = vec3(1.,.63,.17);
        if (style < 16.5) {
            // Hard white cutting edge, overlapping jade scales and a split gold spine.
            float w = taper*(.48+.36*x);
            float d = y-w*(.57+.26*(n-.5));
            float body = smoothstep(-.09,.09,y+.025)
                       * (1.-smoothstep(-.14,.07,d+.27*(grainy-.5)));
            float scales = fract(8.*x-1.8*t+.56*sq(1.-y*2.2));
            float ridge = line((scales-.54)*16.)*body*smoothstep(.03,.2,y);
            float seam = line((y-w*.83)*53.)*(.36+grainy);
            float glint = line((x-.74)*7.);
            cover = min(.99,.91*body+.44*line(y*9.))*fade;
            light = c*(body*(.10+.27*n)+.47*ridge+.39*line(y*6.))
                  + hot*(line(y*24.)+.28*line((y+.14*taper)*64.))
                  + gold*(seam+.86*line((y+.22*taper)*56.))*taper
                  + c*line(y*2.8)*(.15+.51*glint);
        } else {
            // Two twisting jets close around the straight, barbed spearhead.
            float tail = 1.-x;
            float spin = 10.*x-t*9.;
            float coil = sin(spin)*tail*.72 + (n-.5)*tail*.36;
            float ribbon = line((y-coil)*17.)*(.75+.25*cos(spin))
                         + line((y+coil)*23.)*(.75-.25*cos(spin));
            float wake = line((y+tail*(n-.5)*.73)*4.)*(.26+grainy)*taper;
            float barb = min(1.38*tail,.08+1.36*abs(x-.72));
            float blade = smoothstep(.59,.77,x)*(1.-smoothstep(-.032,.025,abs(y)-barb));
            float spine = line(y*24.)*smoothstep(.08,.79,x);
            cover = (.66*blade+.42*wake+.46*ribbon)*fade;
            light = c*(wake+.74*ribbon+.68*blade+.44*line(y*3.3))
                  + hot*(.77*spine+.66*ribbon*grainy+.45*blade*step(0.,y))
                  + mix(gold,hot,step(c.r,c.b))*line((abs(y)-barb)*51.)*smoothstep(.68,.8,x);
        }
        light *= fade*(1.-smoothstep(.78,.99,abs(y)));
        alpha = ink.a*props.w;
    } else {
        // Staggered, scalloped scales and a ribbed ivory belly, wrapped around the spine.
        float v = p.y-.13*sin(13.*p.x+t*9.);
        float x = 34.*p.x;
        float row = (v+1.)*2.7;
        float y = fract(row)-.5;
        float scale = fract(x+.5*floor(row)-1.68*y*y);
        float edgeLight = line((scale-.11)*13.);
        float pearl = line((v+.42)*4.);
        float glint = line((p.x-.66-.17*sin(11.*t))*12.);
        vec3 body = mix(vec3(.012,.13,.15),vec3(.035,.69,.45),
                        (.55-.38*v)*(.66+.34*scale));
        body *= .26+.74*smoothstep(.0,.18,scale);
        body += (edgeLight*(.08+.51*pearl)+.14*pearl)*vec3(.33,1.,.8);
        body += vec3(.6,1.,.81)*glint*pearl*(.29+.56*edgeLight);
        float plate = fract(x*1.18+.32*v*v);
        vec3 belly = mix(vec3(.28,.17,.045),vec3(.88,.78,.44),
                         smoothstep(0.,.21,plate)*(.91-.64*(v-.44)));
        body = mix(body,belly,smoothstep(.51,.57,v));
        body += vec3(.8,.65,.23)*line((v-.52)*28.);
        body *= 1.-.79*smoothstep(.85,.975,abs(p.y));
        body += vec3(.16,.79,.62)*line((p.y+.89)*20.);
        cover = (1.-smoothstep(.945,1.,abs(p.y)))*smoothstep(.0,.07,seed);
        light = body*cover;
        alpha = props.w;
    }
    gl_FragColor = vec4(light,cover)*alpha;
}
