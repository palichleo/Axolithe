/**
 * Ce que la carte graphique dessine pour la caméra : le mannequin du Studio, et la peau de verre de la boule. L'unité est la
 * distance du sujet, placé en (0, 0, -1).
 */
export const PLEIN = `in vec3 p;void main(){gl_Position=vec4(p.xy,0.,1.);}`;
// Un grain très fin : sans lui, un dégradé sombre se voit par marches.
const GRAIN = 'float grain(){return (fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715))))-.5)/200.;}';
// Sa venue : des carrés de `cote` points qui grandissent depuis le milieu ; `venue` va de 0 (rien) à 1 (entier).
const VENUE = `uniform float venue,cote;bool absent(){if(venue>=1.)return false;vec2 g=gl_FragCoord.xy/cote,c=(floor(g)+.5)*cote/R*2.-1.,f=abs(fract(g)-.5);
float n=clamp(venue*1.7-.7*min(1.,length(c)*.8),0.,1.);return max(f.x,f.y)>.5*n;}`;
// Autour de lui, pour une vidéo (`monde`) : un sol quadrillé et des blocs au loin. Sans eux, tourner sur place et glisser de côté se
// ressemblent. `defile` : de combien ils ont filé derrière un sujet que la caméra suit.
const LIEU = `uniform float monde,defile;float hz(float n){return fract(sin(n*12.9898)*43758.5453);}
vec3 lieu(vec3 g,vec3 q){if(monde<=0.)return g;vec3 w=g;float x=2./(R.y*K.y);
vec2 c=o.xz-vec2(0,-1),h=q.xz;float A=dot(h,h),B=dot(c,h),t=(-B+sqrt(max(0.,B*B-A*(dot(c,c)-11.56))))/A;vec3 p=o+q*t;float N=26.,a=(atan(p.x,-p.z-1.)+defile/3.4)*N/6.28318,n=mod(floor(a),N),f=abs(fract(a)-.5),l=.15+.2*hz(n),H=sol+.45+1.15*hz(n+7.),e=x*t*N/21.;
w=mix(w,vec3(.052,.0512,.0485)*(.55+.75*hz(n+3.)),smoothstep(l+e,l-e,f)*smoothstep(H+x*t,H-x*t,p.y)*step(sol,p.y)*.85);
if(q.y<-.004){float T=(sol-o.y)/q.y;vec2 s=(o+q*T).xz+vec2(defile,1.),k=abs(fract(s/.4+.5)-.5)*.4,v=vec2(T*x,T*x/-q.y);vec2 L=(1.-smoothstep(vec2(0),v*1.4,k))*min(vec2(1),.05/v);w+=.034*max(L.x,L.y)*exp(-.34*length(s-vec2(defile,0.)));}
return mix(g,w,monde);}`;
// Un buste, éclairé d'en haut à gauche, un reflet de métal sur son bord ; `mon` : avec son fond et son sol ; `pas` : de combien il monte en marchant.
export const BUSTE = `out vec4 S;uniform vec3 o,r,u,d;uniform vec3 K;uniform vec2 R;uniform float mon,sol;
float sm(float a,float b,float k){float h=max(k-abs(a-b),0.)/k;return min(a,b)-h*h*k*.25;}float el(vec3 p,vec3 r){float a=length(p/r),b=length(p/(r*r));return a*(a-1.)/b;}float ca(vec3 p,vec3 a,vec3 b,float r){p-=a;b-=a;return length(p-b*clamp(dot(p,b)/dot(b,b),0.,1.))-r;}
uniform float pas;float m(vec3 p){p.z+=1.;p.y-=.012+pas;p.x=abs(p.x);float a=el(p-vec3(0,.112,-.010),vec3(.080,.098,.096));a=sm(a,el(p-vec3(0,.058,.022),vec3(.058,.072,.064)),.05);a=sm(a,ca(p,vec3(0,.108,.088),vec3(0,.066,.103),.0088),.026);a=sm(a,ca(p,vec3(.010,.132,.080),vec3(.042,.128,.066),.011),.026);a=-sm(-a,el(p-vec3(.031,.100,.096),vec3(.020,.012,.018)),.028);a=sm(a,el(p-vec3(.081,.088,-.012),vec3(.011,.026,.018)),.010);
a=sm(a,ca(p,vec3(0,.02,-.014),vec3(0,-.07,-.026),.047),.040);float t=el(p-vec3(.0,-.142,-.022),vec3(.196,.074,.084));t=sm(t,el(p-vec3(0,-.232,-.006),vec3(.148,.150,.094)),.08);t=sm(t,el(p-vec3(.150,-.186,-.022),vec3(.058,.086,.064)),.06);a=sm(a,t,.060);a=-sm(-a,-(-.312-p.y),.014);a=min(a,max(length(p.xz)-.012,max(p.y+.30,-.64-p.y)));return a;}
vec3 n(vec3 p){vec2 e=vec2(.0012,0);float a=m(p);return normalize(vec3(m(p+e.xyy)-a,m(p+e.yxy)-a,m(p+e.yyx)-a));}
${VENUE}${GRAIN}${LIEU}
void main(){if(absent())discard;vec2 v=(gl_FragCoord.xy/R*2.-1.);vec3 q=normalize(d+r*v.x/K.x+u*v.y/K.y);float t=.05,h=1.;bool ok=false;vec3 b0=vec3(0,-.06,-1.)-o;float mi=dot(b0,q),de=length(b0-q*mi);if(de<.62){t=max(.02,mi-.62);for(int i=0;i<90;i++){h=m(o+q*t);if(h<.0007*t){ok=true;break;}t+=h*.85;if(t>mi+.7)break;}}
vec3 c=vec3(0);float a=0.;
if(ok){vec3 p=o+q*t,N=n(p),l=normalize(vec3(-.55,.75,.65)),f=normalize(vec3(.8,.15,-.55));float s=1.,k=.02;for(int i=0;i<18;i++){float g=m(p+N*.004+l*k);s=min(s,9.*g/k);k+=clamp(g,.01,.06);if(g<.0008||k>.6)break;}s=clamp(s,0.,1.);float ao=clamp(m(p+N*.035)/.035,0.,1.)*.6+.4;
float df=max(dot(N,l),0.)*s,rf=pow(max(dot(reflect(q,N),l),0.),26.)*s,fr=pow(1.-max(-dot(N,q),0.),3.2);vec3 iri=mix(vec3(.30,.28,1.),vec3(.12,.80,.72),smoothstep(-.35,.75,N.y+N.x*.5));c=vec3(.046,.0452,.043)*(df*2.6+.30*ao*(.6+.4*N.y))+vec3(.95,.92,.86)*rf*.13+iri*fr*(.12+.62*max(dot(N,f),0.))*ao;a=1.;}
if(mon>.5){float y=q.y*.5+.5;vec3 g=mix(vec3(.010,.010,.0097),vec3(.034,.0335,.032),smoothstep(.10,.66,y));if(q.y<0.){float T=(sol-o.y)/q.y;vec3 p=o+q*T;float z=length(p.xz-vec2(0,-1.));g=mix(vec3(.022,.0217,.021),g,smoothstep(.4,3.,z));g*=1.-.55*exp(-z*z*9.);}c=mix(lieu(g,q),c,a);a=1.;}
S=vec4(pow(c,vec3(.4545))+grain()*a,a);}`;
// La peau de la boule : transparente, la couleur au bord et du côté de la lumière. `C` son centre, `A` son rayon, en points.
export const BULLE = `out vec4 S;uniform vec2 C;uniform float A,phase,vive;
void main(){vec2 q=(gl_FragCoord.xy-C)/A;float r=length(q);if(r>1.){S=vec4(0);return;}
float z=sqrt(max(0.,1.-r*r)),fr=pow(1.-z,2.3),cote=.5+.5*dot(normalize(q+1e-4),normalize(vec2(-.6,.8)));
float e=.62*q.y-.30*q.x+.10*sin(3.1*q.x+phase)+.08*sin(4.3*q.y-1.3*phase);
vec3 film=.5+.5*cos(6.2832*(e*.9+vec3(.02,.36,.60)));vec3 c=mix(vec3(.93,.91,.87),film,.62);
float a=fr*mix(.34,.80,cote)*(.78+.32*vive)+.035;
float l=smoothstep(.30,.0,length((q-vec2(-.46,.56))*mat2(.8,.6,-.6,.8)*vec2(.62,1.9)))*.34,l2=smoothstep(.16,.0,length((q-vec2(.50,-.60))*mat2(.8,-.6,.6,.8)*vec2(.7,2.)))*.14;
float b=smoothstep(1.,1.-1.6/A,r);S=vec4((c*a+vec3(1.,.985,.95)*(l+l2))*b,min(1.,a+(l+l2)*.8)*b);}`;
