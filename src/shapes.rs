//! Outlines of the standard Office shapes. Names and adjustment values are those of
//! DrawingML, so a shape saved here is the same shape in other office programs.
#[derive(Clone,Copy,Debug,PartialEq)]pub enum D{M(f32,f32),L(f32,f32),C(f32,f32,f32,f32,f32,f32),Z}
/// `shade` lightens (positive) or darkens (negative) the fill, in percent.
#[derive(Clone,Debug)]pub struct Path{pub d:Vec<D>,pub fill:bool,pub stroke:bool,pub shade:i8}

pub struct Group{pub name:&'static str,pub shapes:&'static [(&'static str,&'static str)]}
pub const GROUPS:&[Group]=&[
    Group{name:"Lines",shapes:&[("line","Line"),("arrow","Arrow"),("doubleArrow","Double arrow"),("bentConnector3","Elbow connector"),("bentArrowConnector","Elbow arrow"),("curvedConnector3","Curved connector"),("curvedArrowConnector","Curved arrow"),("freehand","Draw by hand")]},
    Group{name:"Rectangles",shapes:&[("rect","Rectangle"),("roundRect","Rounded rectangle"),("snip1Rect","Snipped corner"),("snip2SameRect","Snipped top corners"),("snip2DiagRect","Snipped diagonal corners"),("snipRoundRect","Snipped and rounded corner"),("round1Rect","One rounded corner"),("round2SameRect","Rounded top corners"),("round2DiagRect","Rounded diagonal corners")]},
    Group{name:"Basic shapes",shapes:&[("textBox","Text box"),("ellipse","Oval"),("triangle","Triangle"),("rtTriangle","Right triangle"),("parallelogram","Parallelogram"),("trapezoid","Trapezoid"),("diamond","Diamond"),("pentagon","Pentagon"),("hexagon","Hexagon"),("heptagon","Heptagon"),("octagon","Octagon"),("decagon","Decagon"),("dodecagon","Dodecagon"),("pie","Pie"),("chord","Chord"),("teardrop","Teardrop"),("frame","Frame"),("halfFrame","Half frame"),("corner","L shape"),("diagStripe","Diagonal stripe"),("plus","Cross"),("plaque","Plaque"),("can","Cylinder"),("cube","Cube"),("bevel","Bevel"),("donut","Ring"),("pieWedge","Quarter circle"),("gear6","Gear"),("gear9","Gear with nine teeth"),("noSmoking","No symbol"),("blockArc","Block arc"),("foldedCorner","Folded corner"),("smileyFace","Smiley face"),("heart","Heart"),("lightningBolt","Lightning bolt"),("sun","Sun"),("moon","Moon"),("cloud","Cloud"),("arc","Arc"),("bracketPair","Double bracket"),("bracePair","Double brace"),("leftBracket","Left bracket"),("rightBracket","Right bracket"),("leftBrace","Left brace"),("rightBrace","Right brace")]},
    Group{name:"Block arrows",shapes:&[("rightArrow","Right arrow"),("leftArrow","Left arrow"),("upArrow","Up arrow"),("downArrow","Down arrow"),("leftRightArrow","Left-right arrow"),("upDownArrow","Up-down arrow"),("quadArrow","Four-way arrow"),("leftRightUpArrow","Three-way arrow"),("bentArrow","Bent arrow"),("uturnArrow","U-turn arrow"),("leftUpArrow","Left-up arrow"),("bentUpArrow","Bent-up arrow"),("stripedRightArrow","Striped arrow"),("notchedRightArrow","Notched arrow"),("homePlate","Pentagon arrow"),("chevron","Chevron"),("rightArrowCallout","Right arrow callout"),("downArrowCallout","Down arrow callout"),("circularArrow","Circular arrow"),("leftCircularArrow","Circular arrow to the left")]},
    Group{name:"Equation shapes",shapes:&[("mathPlus","Plus"),("mathMinus","Minus"),("mathMultiply","Multiply"),("mathDivide","Divide"),("mathEqual","Equal")]},
    Group{name:"Flowchart",shapes:&[("flowChartProcess","Process"),("flowChartAlternateProcess","Alternate process"),("flowChartDecision","Decision"),("flowChartInputOutput","Data"),("flowChartPredefinedProcess","Predefined process"),("flowChartInternalStorage","Internal storage"),("flowChartDocument","Document"),("flowChartMultidocument","Multiple documents"),("flowChartTerminator","Start or end"),("flowChartPreparation","Preparation"),("flowChartManualInput","Manual input"),("flowChartManualOperation","Manual operation"),("flowChartConnector","Connector"),("flowChartOffpageConnector","Off-page connector"),("flowChartPunchedCard","Card"),("flowChartPunchedTape","Punched tape"),("flowChartSummingJunction","Summing junction"),("flowChartOr","Or"),("flowChartCollate","Collate"),("flowChartSort","Sort"),("flowChartExtract","Extract"),("flowChartMerge","Merge"),("flowChartOnlineStorage","Stored data"),("flowChartDelay","Delay"),("flowChartMagneticDisk","Database"),("flowChartMagneticDrum","Direct access storage"),("flowChartDisplay","Display")]},
    Group{name:"Stars and banners",shapes:&[("irregularSeal1","Explosion"),("star4","4-point star"),("star5","5-point star"),("star6","6-point star"),("star7","7-point star"),("star8","8-point star"),("star10","10-point star"),("star12","12-point star"),("star16","16-point star"),("star24","24-point star"),("star32","32-point star"),("ribbon2","Ribbon up"),("ribbon","Ribbon down"),("verticalScroll","Vertical scroll"),("horizontalScroll","Horizontal scroll"),("wave","Wave"),("doubleWave","Double wave")]},
    Group{name:"Callouts",shapes:&[("wedgeRectCallout","Speech box"),("wedgeRoundRectCallout","Rounded speech box"),("wedgeEllipseCallout","Oval speech bubble"),("cloudCallout","Thought bubble"),("borderCallout1","Line callout")]},
    Group{name:"Buttons",shapes:&[("actionButtonBlank","Blank button"),("actionButtonBackPrevious","Back button"),("actionButtonForwardNext","Next button"),("actionButtonBeginning","First button"),("actionButtonEnd","Last button"),("actionButtonHome","Home button"),("actionButtonInformation","Information button"),("actionButtonReturn","Return button"),("actionButtonMovie","Video button"),("actionButtonDocument","Document button"),("actionButtonSound","Sound button"),("actionButtonHelp","Help button")]},
];
pub fn name(preset:&str)->&'static str{GROUPS.iter().flat_map(|g|g.shapes).find(|s|s.0==preset).map_or("Shape",|s|s.1)}
pub fn known(preset:&str)->bool{matches!(preset,"straightConnector1"|"bentConnector2"|"curvedConnector2"|"bentConnector4"|"bentConnector5"|"curvedConnector4"|"curvedConnector5")||GROUPS.iter().flat_map(|g|g.shapes).any(|s|s.0==preset)}
/// Shapes without an inside.
pub fn open(p:&str)->bool{matches!(p,"line"|"straightConnector1"|"bentConnector2"|"bentConnector3"|"curvedConnector2"|"curvedConnector3"|"bentConnector4"|"bentConnector5"|"curvedConnector4"|"curvedConnector5"|"arc"|"leftBracket"|"rightBracket"|"leftBrace"|"rightBrace"|"bracketPair"|"bracePair")}
pub fn connector(p:&str)->bool{matches!(p,"line"|"straightConnector1"|"bentConnector2"|"bentConnector3"|"curvedConnector2"|"curvedConnector3"|"bentConnector4"|"bentConnector5"|"curvedConnector4"|"curvedConnector5")}
pub fn defaults(p:&str)->&'static [i32]{match p{
    "roundRect"|"snip1Rect"|"round1Rect"|"plaque"|"foldedCorner"|"bracketPair"=>&[16667],"snip2SameRect"|"round2SameRect"|"round2DiagRect"=>&[16667,0],"snip2DiagRect"=>&[0,16667],"snipRoundRect"=>&[16667,16667],
    "triangle"|"diagStripe"|"moon"|"bentConnector3"|"curvedConnector3"|"homePlate"|"chevron"=>&[50000],"parallelogram"|"trapezoid"|"hexagon"|"plus"|"can"|"cube"|"donut"|"sun"=>&[25000],"octagon"=>&[29289],"bentConnector4"|"curvedConnector4"=>&[50000,50000],"bentConnector5"|"curvedConnector5"=>&[50000,50000,50000],"circularArrow"=>&[12500,1142319,20457681,10800000,12500],"leftCircularArrow"=>&[12500,-1142319,1142319,10800000,12500],"gear6"=>&[15000,3526],"gear9"=>&[10000,1763],
    "pie"=>&[0,16200000],"chord"=>&[2700000,16200000],"arc"=>&[16200000,0],"blockArc"=>&[10800000,0,25000],"teardrop"=>&[100000],"frame"|"bevel"=>&[12500],"halfFrame"=>&[33333,33333],"corner"=>&[50000,50000],"noSmoking"=>&[18750],"smileyFace"=>&[4653],
    "leftBracket"|"rightBracket"|"bracePair"=>&[8333],"leftBrace"|"rightBrace"=>&[8333,50000],
    "rightArrow"|"leftArrow"|"upArrow"|"downArrow"|"leftRightArrow"|"upDownArrow"|"stripedRightArrow"|"notchedRightArrow"=>&[50000,50000],"quadArrow"=>&[22500,22500,22500],"leftRightUpArrow"|"leftUpArrow"|"bentUpArrow"=>&[25000,25000,25000],
    "bentArrow"=>&[25000,25000,25000,43750],"uturnArrow"=>&[25000,25000,25000,43750,75000],"rightArrowCallout"|"downArrowCallout"=>&[25000,25000,25000,64977],
    "mathPlus"|"mathMinus"|"mathMultiply"=>&[23520],"mathDivide"=>&[23520,5880,11760],"mathEqual"=>&[23520,11760],
    "star4"=>&[12500],"star5"=>&[19098],"star6"=>&[28868],"star7"=>&[34601],"star8"|"star12"|"star16"|"star24"|"star32"=>&[37500],"star10"=>&[42533],
    "ribbon"|"ribbon2"=>&[16667,50000],"verticalScroll"|"horizontalScroll"=>&[12500],"wave"=>&[12500,0],"doubleWave"=>&[6250,0],
    "wedgeRectCallout"|"wedgeEllipseCallout"|"cloudCallout"=>&[-20833,62500],"wedgeRoundRectCallout"=>&[-20833,62500,16667],"borderCallout1"=>&[18750,-8333,112500,-38333],_=>&[]
}}
/// Where text goes, as fractions of the box: left, top, right, bottom.
pub fn text_box(p:&str)->(f32,f32,f32,f32){match p{
    "ellipse"|"flowChartConnector"|"wedgeEllipseCallout"|"donut"|"cloud"|"cloudCallout"|"flowChartOr"|"flowChartSummingJunction"|"octagon"|"decagon"|"dodecagon"|"heptagon"|"teardrop"|"noSmoking"|"smileyFace"=>(0.146,0.146,0.854,0.854),
    "diamond"|"flowChartDecision"|"pentagon"=>(0.2,0.25,0.8,0.8),"triangle"|"flowChartExtract"=>(0.25,0.5,0.75,1.0),"flowChartMerge"=>(0.25,0.0,0.75,0.5),"rtTriangle"=>(0.08,0.55,0.6,0.92),
    "hexagon"|"parallelogram"|"trapezoid"|"flowChartInputOutput"|"flowChartPreparation"|"flowChartManualOperation"=>(0.18,0.1,0.82,0.95),
    "star4"|"star5"|"star6"|"star7"|"irregularSeal1"|"heart"|"sun"=>(0.28,0.3,0.72,0.72),"star8"|"star10"|"star12"|"star16"|"star24"|"star32"=>(0.18,0.2,0.82,0.8),
    "rightArrow"|"notchedRightArrow"|"stripedRightArrow"|"homePlate"=>(0.05,0.2,0.85,0.8),"leftArrow"=>(0.15,0.2,0.95,0.8),"leftRightArrow"|"chevron"=>(0.2,0.2,0.8,0.8),"upArrow"=>(0.25,0.2,0.75,1.0),"downArrow"=>(0.25,0.0,0.75,0.8),"upDownArrow"=>(0.25,0.15,0.75,0.85),
    "can"|"flowChartMagneticDisk"=>(0.0,0.25,1.0,0.95),"cube"=>(0.0,0.25,0.8,1.0),"frame"|"bevel"=>(0.13,0.13,0.87,0.87),"flowChartDocument"|"flowChartMultidocument"=>(0.0,0.1,0.9,0.8),"flowChartPredefinedProcess"|"flowChartInternalStorage"=>(0.13,0.13,0.87,1.0),
    "ribbon2"=>(0.25,0.0,0.75,0.83),"ribbon"=>(0.25,0.17,0.75,1.0),"horizontalScroll"|"verticalScroll"|"wave"|"doubleWave"|"flowChartPunchedTape"=>(0.08,0.2,0.92,0.8),"rightArrowCallout"=>(0.0,0.0,0.65,1.0),"downArrowCallout"=>(0.0,0.0,1.0,0.65),
    "foldedCorner"=>(0.0,0.0,1.0,0.83),"flowChartOffpageConnector"=>(0.0,0.0,1.0,0.8),"flowChartManualInput"=>(0.0,0.2,1.0,1.0),"flowChartDisplay"|"flowChartDelay"|"flowChartOnlineStorage"|"flowChartMagneticDrum"=>(0.15,0.05,0.85,0.95),"plus"=>(0.1,0.25,0.9,0.75),_=>(0.0,0.0,1.0,1.0)
}}

#[derive(Default)]struct P(Vec<D>);
impl P{
    fn m(mut self,x:f32,y:f32)->Self{self.0.push(D::M(x,y));self}
    fn l(mut self,x:f32,y:f32)->Self{self.0.push(D::L(x,y));self}
    fn c(mut self,a:f32,b:f32,c:f32,d:f32,e:f32,f:f32)->Self{self.0.push(D::C(a,b,c,d,e,f));self}
    fn at(&self)->(f32,f32){match self.0.last(){Some(D::M(x,y)|D::L(x,y)|D::C(_,_,_,_,x,y))=>(*x,*y),_=>(0.0,0.0)}}
    fn q(self,a:f32,b:f32,x:f32,y:f32)->Self{let (u,v)=self.at();self.c(u+(a-u)*2.0/3.0,v+(b-v)*2.0/3.0,x+(a-x)*2.0/3.0,y+(b-y)*2.0/3.0,x,y)}
    fn z(mut self)->Self{self.0.push(D::Z);self}
    fn poly(mut self,p:&[(f32,f32)])->Self{for (i,(x,y)) in p.iter().enumerate(){self.0.push(if i==0{D::M(*x,*y)}else{D::L(*x,*y)});}self.z()}
    /// Elliptical arc around a centre; angles in degrees, clockwise on screen.
    fn arc(mut self,cx:f32,cy:f32,rx:f32,ry:f32,start:f32,sweep:f32,join:bool)->Self{
        let n=(sweep.abs()/90.0).ceil().max(1.0) as i32;let step=(sweep/n as f32).to_radians();let k=4.0/3.0*(step/4.0).tan();let mut a=start.to_radians();
        let p=|a:f32|(cx+rx*a.cos(),cy+ry*a.sin());let (x,y)=p(a);self.0.push(if join{D::L(x,y)}else{D::M(x,y)});
        for _ in 0..n{let b=a+step;let ((x0,y0),(x3,y3))=(p(a),p(b));self.0.push(D::C(x0-k*rx*a.sin(),y0+k*ry*a.cos(),x3+k*rx*b.sin(),y3-k*ry*b.cos(),x3,y3));a=b;}self
    }
    /// The arcTo of DrawingML: continues from the current point.
    fn on(self,rx:f32,ry:f32,start:f32,sweep:f32)->Self{let (x,y)=self.at();let a=start.to_radians();self.arc(x-rx*a.cos(),y-ry*a.sin(),rx,ry,start,sweep,true)}
    fn oval(self,cx:f32,cy:f32,rx:f32,ry:f32)->Self{self.arc(cx,cy,rx,ry,0.0,360.0,false).z()}
    fn hole(self,cx:f32,cy:f32,rx:f32,ry:f32)->Self{self.arc(cx,cy,rx,ry,0.0,-360.0,false).z()}
    fn full(self)->Path{Path{d:self.0,fill:true,stroke:true,shade:0}}
    fn shaded(self,s:i8)->Path{Path{d:self.0,fill:true,stroke:true,shade:s}}
    fn line(self)->Path{Path{d:self.0,fill:false,stroke:true,shade:0}}
}
fn turn(d:&[D],f:impl Fn(f32,f32)->(f32,f32))->Vec<D>{d.iter().map(|d|match *d{D::M(x,y)=>{let p=f(x,y);D::M(p.0,p.1)},D::L(x,y)=>{let p=f(x,y);D::L(p.0,p.1)},D::C(a,b,c,d,e,g)=>{let (p,q,r)=(f(a,b),f(c,d),f(e,g));D::C(p.0,p.1,q.0,q.1,r.0,r.1)},D::Z=>D::Z}).collect()}
fn remap(v:Vec<Path>,f:impl Fn(f32,f32)->(f32,f32))->Vec<Path>{v.into_iter().map(|p|Path{d:turn(&p.d,&f),..p}).collect()}
/// Corners from the top left, clockwise: negative values are cut, positive ones rounded.
fn corners(w:f32,h:f32,c:[f32;4])->P{
    let mut p=P::default();let pts=[(0.0,0.0,180.0),(w,0.0,270.0),(w,h,0.0),(0.0,h,90.0)];let dir=[(1.0,0.0),(0.0,1.0),(-1.0,0.0),(0.0,-1.0)];
    for i in 0..4{let (x,y,a)=pts[i];let r=c[i].abs();let (inx,iny)=dir[(i+3)%4];let (ox,oy)=dir[i];let from=(x-inx*r,y-iny*r);let to=(x+ox*r,y+oy*r);p=if i==0{p.m(from.0,from.1)}else{p.l(from.0,from.1)};
        if r>0.0{p=if c[i]<0.0{p.l(to.0,to.1)}else{p.on(r,r,a,90.0)};}}p.z()
}
fn star(w:f32,h:f32,n:usize,inner:f32,fx:f32,fy:f32)->P{let v:Vec<_>=(0..2*n).map(|i|{let a=(-90.0+180.0/n as f32*i as f32).to_radians();let r=if i%2==0{1.0}else{inner};(w/2.0+w/2.0*fx*r*a.cos(),h/2.0*fy+h/2.0*fy*r*a.sin())}).collect();P::default().poly(&v)}
fn regular(w:f32,h:f32,n:usize,start:f32)->P{let v:Vec<_>=(0..n).map(|i|{let a=(start+360.0/n as f32*i as f32).to_radians();(a.cos(),a.sin())}).collect();let lo=|f:fn(&(f32,f32))->f32|v.iter().map(f).fold(f32::MAX,f32::min);let hi=|f:fn(&(f32,f32))->f32|v.iter().map(f).fold(f32::MIN,f32::max);let (a,b,c,d)=(lo(|p|p.0),hi(|p|p.0),lo(|p|p.1),hi(|p|p.1));P::default().poly(&v.iter().map(|p|((p.0-a)/(b-a)*w,(p.1-c)/(d-c)*h)).collect::<Vec<_>>())}
fn cloud(w:f32,h:f32)->P{let (x,y)=(w/43200.0,h/43200.0);let mut p=P::default().m(3900.0*x,14370.0*y);
    for (a,b,s,t) in [(6753,9190,-11429249i32,7426832i32),(5333,7267,-8646143,5396714),(4365,5945,-8748475,5983381),(4857,6595,-7859164,7034504),(5333,7273,-4722533,6541615),(6775,9220,-2776035,7816140),(5785,7867,37501,6842000),(6752,9215,1347096,6910353),(7720,10543,3974558,4542661),(4360,5918,-16496525,8804134),(4345,5945,-14809710,9151131)]{p=p.on(a as f32*x,b as f32*y,s as f32/60000.0,t as f32/60000.0);}p.z()}
/// `adj` may be shorter than needed; missing values take their defaults.
pub fn geometry(preset:&str,w:f32,h:f32,adj:&[i32])->Vec<Path>{
    let d=defaults(preset);let v=|i:usize|adj.get(i).or(d.get(i)).copied().unwrap_or(0) as f32;let a=|i:usize|v(i)/100000.0;let ss=w.min(h);let (hc,vc)=(w/2.0,h/2.0);let p=P::default;
    let deg=|i:usize|v(i)/60000.0;
    // Visual angles become ellipse parameters.
    let par=|t:f32|{let r=t.to_radians();(w*r.sin()).atan2(h*r.cos()).to_degrees()};let sweep=|s:f32,e:f32|{let x=(par(e)-par(s)).rem_euclid(360.0);if x==0.0{360.0}else{x}};
    let one=|p:P|vec![p.full()];
    match preset{
        "bentConnector4"|"bentConnector5"|"curvedConnector4"|"curvedConnector5"=>{
            let (x,y)=(w*a(0),h*a(1));let v=if preset.ends_with('4'){vec![(0.0,0.0),(x,0.0),(x,y),(w,y),(w,h)]}else{let z=w*a(2);vec![(0.0,0.0),(x,0.0),(x,y),(z,y),(z,h),(w,h)]};let mut q=p().m(0.0,0.0);
            if preset.starts_with('b'){for i in &v[1..]{q=q.l(i.0,i.1);}}else{for i in 1..v.len()-1{let (a,b)=(v[i],v[i+1]);let e=if i+2==v.len(){b}else{((a.0+b.0)/2.0,(a.1+b.1)/2.0)};q=q.q(a.0,a.1,e.0,e.1);}}vec![q.line()]},
        "pieWedge"=>one(p().m(0.0,h).on(w,h,180.0,90.0).l(w,h).z()),
        "gear6"|"gear9"=>{let n=if preset=="gear6"{6}else{9};let deep=ss*a(0);let step=360.0/n as f32;let start=if n==6{-30.0}else{-90.0+step/2.0};let mut q=p();let (rx,ry)=(hc-deep,vc-deep);let at=|t:f32,o:f32|{let r=t.to_radians();(hc+(rx+o)*r.cos(),vc+(ry+o)*r.sin())};
            for i in 0..n{let m=start+step*i as f32;let (wide,top)=(step*0.29,step*0.17);let s=at(m-wide,0.0);q=if i==0{q.m(s.0,s.1)}else{q.l(s.0,s.1)};for (t,o) in [(m-top,deep),(m+top,deep),(m+wide,0.0)]{let e=at(t,o);q=q.l(e.0,e.1);}q=q.arc(hc,vc,rx,ry,m+wide,step-2.0*wide,true);}one(q.z())},
        "circularArrow"|"leftCircularArrow"=>{let (th,wide)=(ss*a(0).clamp(0.0,0.5),ss*a(4).clamp(0.0,0.25));let (rx,ry)=((hc-wide).max(1.0),(vc-wide).max(1.0));let (s,e,tip)=(deg(3),deg(2),deg(2)+deg(1));let left=preset.starts_with('l');let mut turn=(e-s).rem_euclid(360.0);if left{turn-=360.0;}if turn==0.0{turn=360.0;}
            let at=|t:f32,o:f32|{let r=t.to_radians();(hc+(rx+o)*r.cos(),vc+(ry+o)*r.sin())};let (a1,b1,c1)=(at(e,wide),at(tip,0.0),at(e,-wide));one(p().arc(hc,vc,rx+th/2.0,ry+th/2.0,s,turn,false).l(a1.0,a1.1).l(b1.0,b1.1).l(c1.0,c1.1).arc(hc,vc,(rx-th/2.0).max(0.5),(ry-th/2.0).max(0.5),s+turn,-turn,true).z())},
        n if n.starts_with("actionButton")=>{let mut v=one(p().poly(&[(0.0,0.0),(w,0.0),(w,h),(0.0,h)]));let r=ss*0.375;let x=|k:f32|hc+r*k;let y=|k:f32|vc+r*k;let poly=|l:&[(f32,f32)]|p().poly(&l.iter().map(|q|(x(q.0),y(q.1))).collect::<Vec<_>>());
            match &n[12..]{"BackPrevious"=>v.push(poly(&[(-1.0,0.0),(1.0,-1.0),(1.0,1.0)]).shaded(-40)),"ForwardNext"=>v.push(poly(&[(1.0,0.0),(-1.0,-1.0),(-1.0,1.0)]).shaded(-40)),
                "Beginning"=>{v.push(poly(&[(-0.5,0.0),(1.0,-1.0),(1.0,1.0)]).shaded(-40));v.push(poly(&[(-1.0,-1.0),(-0.75,-1.0),(-0.75,1.0),(-1.0,1.0)]).shaded(-40));},"End"=>{v.push(poly(&[(0.5,0.0),(-1.0,-1.0),(-1.0,1.0)]).shaded(-40));v.push(poly(&[(1.0,-1.0),(0.75,-1.0),(0.75,1.0),(1.0,1.0)]).shaded(-40));},
                "Home"=>{v.push(poly(&[(-0.75,0.0),(0.75,0.0),(0.75,1.0),(0.18,1.0),(0.18,0.4),(-0.18,0.4),(-0.18,1.0),(-0.75,1.0)]).shaded(-20));v.push(poly(&[(0.0,-1.0),(1.0,0.0),(-1.0,0.0)]).shaded(-40));},
                "Information"=>{v.push(p().oval(hc,vc,r,r).shaded(-40));v.push(p().oval(hc,y(-0.55),r*0.15,r*0.15).shaded(40));v.push(poly(&[(-0.25,-0.25),(0.15,-0.25),(0.15,0.5),(0.3,0.5),(0.3,0.65),(-0.3,0.65),(-0.3,0.5),(-0.15,0.5),(-0.15,-0.1),(-0.25,-0.1)]).shaded(40));},
                "Return"=>v.push(poly(&[(1.0,-0.5),(0.5,-1.0),(0.0,-0.5),(0.25,-0.5),(0.25,0.35),(0.0,0.6),(-0.4,0.6),(-0.6,0.35),(-0.6,-0.5),(-1.0,-0.5),(-1.0,0.5),(-0.6,1.0),(0.35,1.0),(0.75,0.5),(0.75,-0.5)]).shaded(-40)),
                "Movie"=>v.push(poly(&[(-1.0,-0.45),(-0.85,-0.6),(0.45,-0.6),(0.55,-0.45),(0.55,-0.2),(0.85,-0.45),(1.0,-0.45),(1.0,0.45),(0.85,0.45),(0.55,0.2),(0.55,0.6),(-0.65,0.6),(-0.65,-0.15),(-1.0,-0.15)]).shaded(-40)),
                "Document"=>{v.push(poly(&[(-0.75,-1.0),(0.25,-1.0),(0.75,-0.5),(0.75,1.0),(-0.75,1.0)]).shaded(20));v.push(poly(&[(0.25,-1.0),(0.75,-0.5),(0.25,-0.5)]).shaded(-40));},
                "Sound"=>{v.push(poly(&[(-1.0,-0.35),(-0.45,-0.35),(0.15,-1.0),(0.15,1.0),(-0.45,0.35),(-1.0,0.35)]).shaded(-40));for k in [-1.0f32,0.0,1.0]{v.push(p().m(x(0.4),y(k*0.35)).l(x(1.0),y(k*0.75)).line());}},
                "Help"=>{v.push(p().arc(hc,y(-0.5),r*0.45,r*0.45,180.0,250.0,false).l(x(0.12),y(0.3)).l(x(0.12),y(0.5)).l(x(-0.12),y(0.5)).l(x(-0.12),y(0.15)).arc(hc,y(-0.5),r*0.2,r*0.2,70.0,-250.0,true).z().shaded(-40));v.push(p().oval(hc,y(0.8),r*0.16,r*0.16).shaded(-40));},_=>{}}v},
        "rect"|"textBox"|"flowChartProcess"=>one(p().poly(&[(0.0,0.0),(w,0.0),(w,h),(0.0,h)])),
        "line"|"straightConnector1"=>vec![p().m(0.0,0.0).l(w,h).line()],
        "bentConnector2"=>vec![p().m(0.0,0.0).l(w,0.0).l(w,h).line()],"bentConnector3"=>{let x=w*a(0);vec![p().m(0.0,0.0).l(x,0.0).l(x,h).l(w,h).line()]},
        "curvedConnector2"=>vec![p().m(0.0,0.0).c(hc,0.0,w,vc,w,h).line()],"curvedConnector3"=>{let x=w*a(0);vec![p().m(0.0,0.0).c(x/2.0,0.0,x,h/4.0,x,vc).c(x,h*0.75,(x+w)/2.0,h,w,h).line()]},
        "roundRect"=>{let r=ss*a(0).clamp(0.0,0.5);one(corners(w,h,[r;4]))},"flowChartAlternateProcess"=>one(corners(w,h,[ss/6.0;4])),"flowChartTerminator"=>one(corners(w,h,[ss/2.0;4])),
        "snip1Rect"=>one(corners(w,h,[0.0,-ss*a(0),0.0,0.0])),"snip2SameRect"=>{let (x,y)=(-ss*a(0),-ss*a(1));one(corners(w,h,[x,x,y,y]))},"snip2DiagRect"=>{let (x,y)=(-ss*a(0),-ss*a(1));one(corners(w,h,[x,y,x,y]))},"snipRoundRect"=>one(corners(w,h,[ss*a(0),-ss*a(1),0.0,0.0])),
        "round1Rect"=>one(corners(w,h,[0.0,ss*a(0),0.0,0.0])),"round2SameRect"=>{let (x,y)=(ss*a(0),ss*a(1));one(corners(w,h,[x,x,y,y]))},"round2DiagRect"=>{let (x,y)=(ss*a(0),ss*a(1));one(corners(w,h,[x,y,x,y]))},
        "ellipse"|"flowChartConnector"=>one(p().oval(hc,vc,hc,vc)),"triangle"=>one(p().poly(&[(w*a(0),0.0),(w,h),(0.0,h)])),"flowChartExtract"=>one(p().poly(&[(hc,0.0),(w,h),(0.0,h)])),"flowChartMerge"=>one(p().poly(&[(0.0,0.0),(w,0.0),(hc,h)])),
        "rtTriangle"=>one(p().poly(&[(0.0,h),(0.0,0.0),(w,h)])),"parallelogram"=>{let x=(ss*a(0)).min(w);one(p().poly(&[(0.0,h),(x,0.0),(w,0.0),(w-x,h)]))},"trapezoid"=>{let x=(ss*a(0)).min(hc);one(p().poly(&[(0.0,h),(x,0.0),(w-x,0.0),(w,h)]))},
        "diamond"|"flowChartDecision"=>one(p().poly(&[(hc,0.0),(w,vc),(hc,h),(0.0,vc)])),"pentagon"=>one(regular(w,h,5,-90.0)),"heptagon"=>one(regular(w,h,7,-90.0)),"decagon"=>one(regular(w,h,10,0.0)),"dodecagon"=>one(regular(w,h,12,15.0)),
        "hexagon"=>{let x=(ss*a(0)).min(hc);one(p().poly(&[(0.0,vc),(x,0.0),(w-x,0.0),(w,vc),(w-x,h),(x,h)]))},"octagon"=>one(corners(w,h,[-ss*a(0).min(0.5);4])),
        "pie"=>{let (s,e)=(deg(0),deg(1));one(p().arc(hc,vc,hc,vc,par(s),sweep(s,e),false).l(hc,vc).z())},"chord"=>{let (s,e)=(deg(0),deg(1));one(p().arc(hc,vc,hc,vc,par(s),sweep(s,e),false).z())},
        "arc"=>{let (s,e)=(deg(0),deg(1));vec![p().arc(hc,vc,hc,vc,par(s),sweep(s,e),false).line()]},
        "blockArc"=>{let (s,e)=(deg(0),deg(1));let t=ss*a(2).clamp(0.0,0.5);let sw=sweep(s,e);one(p().arc(hc,vc,hc,vc,par(s),sw,false).arc(hc,vc,hc-t,vc-t,par(s)+sw,-sw,true).z())},
        "teardrop"=>{let k=a(0);let (x1,y1)=(hc+hc*k,vc-vc*k);one(p().arc(hc,vc,hc,vc,180.0,90.0,false).q((hc+x1)/2.0,0.0,x1,y1).q(w,(vc+y1)/2.0,w,vc).arc(hc,vc,hc,vc,0.0,180.0,true).z())},
        "frame"=>{let t=ss*a(0);one(p().poly(&[(0.0,0.0),(w,0.0),(w,h),(0.0,h)]).poly(&[(t,t),(t,h-t),(w-t,h-t),(w-t,t)]))},
        "halfFrame"=>{let (x,y)=(ss*a(1),ss*a(0));one(p().poly(&[(0.0,0.0),(w,0.0),(w-y*w/h,y),(x,y),(x,h-x*h/w),(0.0,h)]))},"corner"=>{let (x,y)=(ss*a(1),h-ss*a(0));one(p().poly(&[(0.0,0.0),(x,0.0),(x,y),(w,y),(w,h),(0.0,h)]))},
        "diagStripe"=>one(p().poly(&[(0.0,h*a(0)),(w*a(0),0.0),(w,0.0),(0.0,h)])),"plus"=>{let x=ss*a(0);one(p().poly(&[(0.0,x),(x,x),(x,0.0),(w-x,0.0),(w-x,x),(w,x),(w,h-x),(w-x,h-x),(w-x,h),(x,h),(x,h-x),(0.0,h-x)]))},
        "plaque"=>{let r=ss*a(0);one(p().m(0.0,r).on(r,r,90.0,-90.0).l(w-r,0.0).on(r,r,180.0,-90.0).l(w,h-r).on(r,r,270.0,-90.0).l(r,h).on(r,r,0.0,-90.0).z())},
        "can"|"flowChartMagneticDisk"=>{let r=if preset=="can"{ss*a(0)/2.0}else{h/6.0};vec![p().m(0.0,r).arc(hc,r,hc,r,180.0,-180.0,false).l(w,h-r).arc(hc,h-r,hc,r,0.0,180.0,true).z().full(),p().oval(hc,r,hc,r).shaded(25)]},
        "flowChartMagneticDrum"=>{let r=w/6.0;vec![p().arc(w-r,vc,r,vc,90.0,-180.0,false).l(r,0.0).arc(r,vc,r,vc,270.0,-180.0,true).z().full(),p().oval(w-r,vc,r,vc).shaded(25)]},
        "cube"=>{let y=ss*a(0);let x=w-y;vec![p().poly(&[(0.0,y),(x,y),(x,h),(0.0,h)]).full(),p().poly(&[(0.0,y),(y,0.0),(w,0.0),(x,y)]).shaded(20),p().poly(&[(x,y),(w,0.0),(w,h-y),(x,h)]).shaded(-20)]},
        "bevel"=>{let t=ss*a(0);let q=[(0.0,0.0),(w,0.0),(w,h),(0.0,h)];let i=[(t,t),(w-t,t),(w-t,h-t),(t,h-t)];let mut r=vec![p().poly(&i).full()];for (k,s) in [(0,20),(1,-20),(2,-40),(3,10)]{let n=(k+1)%4;r.push(p().poly(&[q[k],q[n],i[n],i[k]]).shaded(s));}r},
        "donut"=>{let t=ss*a(0).min(0.5);one(p().oval(hc,vc,hc,vc).hole(hc,vc,hc-t,vc-t))},
        "noSmoking"=>{let t=ss*a(0).min(0.45);let (rx,ry)=(hc-t,vc-t);let k=(t/2.0/((rx+ry)/2.0)).min(0.95).asin().to_degrees();let s=180.0-2.0*k;one(p().oval(hc,vc,hc,vc).arc(hc,vc,rx,ry,45.0-k,-s,false).z().arc(hc,vc,rx,ry,225.0-k,-s,false).z())},
        "foldedCorner"=>{let y=ss*a(0);let k=y/5.0;vec![p().poly(&[(0.0,0.0),(w,0.0),(w,h-y),(w-y,h),(0.0,h)]).full(),p().poly(&[(w-y,h),(w-y+k,h-y+k),(w,h-y)]).shaded(-20)]},
        "smileyFace"=>{let (ex,ey)=(w*0.052,h*0.052);let y=h*0.7646;let k=h*a(0);vec![p().oval(hc,vc,hc,vc).full(),p().oval(w*0.34,h*0.35,ex,ey).oval(w*0.66,h*0.35,ex,ey).shaded(-20),p().m(w*0.23,y-k).q(hc,y+3.0*k,w*0.77,y-k).line()]},
        "heart"=>{let (x1,x2)=(w*49.0/48.0,w*10.0/48.0);one(p().m(hc,h/4.0).c(hc+x2,-h/3.0,hc+x1,h/4.0,hc,h).c(hc-x1,h/4.0,hc-x2,-h/3.0,hc,h/4.0).z())},
        "lightningBolt"=>one(p().poly(&[(8472,0),(12860,6080),(11050,6797),(16577,12007),(14767,12877),(21600,21600),(10012,14915),(12222,13987),(5022,9705),(7602,8382),(0,3890)].map(|(x,y)|(x as f32*w/21600.0,y as f32*h/21600.0)))),
        "irregularSeal1"=>one(p().poly(&[(10800,5800),(14522,0),(14155,5325),(18380,4457),(16702,7315),(21097,8137),(17607,10475),(21600,13290),(16837,12942),(18145,18095),(14020,14457),(13247,19737),(10532,14935),(8485,21600),(7715,15627),(4762,17617),(5667,13937),(135,14587),(3722,11775),(0,8615),(4627,7617),(370,2295),(7312,6320),(8352,2295)].map(|(x,y)|(x as f32*w/21600.0,y as f32*h/21600.0)))),
        "sun"=>{let r=0.5-a(0);let mut q=p().oval(hc,vc,w*r,h*r);for i in 0..8{let t=45.0*i as f32;let at=|r:f32,t:f32|(hc+w*r*t.to_radians().cos(),vc+h*r*t.to_radians().sin());let b=r+0.045;q=q.poly(&[at(0.5,t),at(b,t+18.0),at(b,t-18.0)]);}one(q)},
        "moon"=>{let x=ss*a(0).min(0.875);one(p().arc(w,vc,w,vc,90.0,180.0,false).arc(w,vc,w-x,vc,270.0,-180.0,true).z())},
        "cloud"=>one(cloud(w,h)),
        "leftBracket"=>{let y=ss*a(0);vec![p().arc(w,h-y,w,y,90.0,90.0,false).arc(w,y,w,y,180.0,90.0,true).line()]},"rightBracket"=>{let v=geometry("leftBracket",w,h,adj_or(adj,d));remap(v,|x,y|(w-x,y))},
        "leftBrace"=>{let y=ss*a(0);let m=h*a(1);vec![p().arc(w,h-y,hc,y,90.0,90.0,false).l(hc,m+y).arc(0.0,m+y,hc,y,0.0,-90.0,true).arc(0.0,m-y,hc,y,90.0,-90.0,true).l(hc,y).arc(w,y,hc,y,180.0,90.0,true).line()]},"rightBrace"=>{let v=geometry("leftBrace",w,h,adj_or(adj,d));remap(v,|x,y|(w-x,y))},
        "bracketPair"=>{let r=ss*a(0);vec![p().arc(r,h-r,r,r,90.0,90.0,false).arc(r,r,r,r,180.0,90.0,true).arc(w-r,r,r,r,270.0,90.0,false).arc(w-r,h-r,r,r,0.0,90.0,true).line()]},
        "bracePair"=>{let r=ss*a(0);let half=|q:P|q.arc(2.0*r,h-r,r,r,90.0,90.0,false).l(r,vc+r).arc(0.0,vc+r,r,r,0.0,-90.0,true).arc(0.0,vc-r,r,r,90.0,-90.0,true).l(r,r).arc(2.0*r,r,r,r,180.0,90.0,true).0;let one=half(p());let mut all=one.clone();all.extend(turn(&one,|x,y|(w-x,y)));vec![P(all).line()]},
        "rightArrow"=>{let (x,y)=(w-(ss*a(1)).min(w),h*a(0)/2.0);one(p().poly(&[(0.0,vc-y),(x,vc-y),(x,0.0),(w,vc),(x,h),(x,vc+y),(0.0,vc+y)]))},
        "leftArrow"=>remap(geometry("rightArrow",w,h,adj_or(adj,d)),|x,y|(w-x,y)),"downArrow"=>remap(geometry("rightArrow",h,w,adj_or(adj,d)),|x,y|(w-y,x)),"upArrow"=>remap(geometry("rightArrow",h,w,adj_or(adj,d)),|x,y|(y,h-x)),
        "leftRightArrow"=>{let (x,y)=((ss*a(1)).min(hc),h*a(0)/2.0);one(p().poly(&[(0.0,vc),(x,0.0),(x,vc-y),(w-x,vc-y),(w-x,0.0),(w,vc),(w-x,h),(w-x,vc+y),(x,vc+y),(x,h)]))},"upDownArrow"=>remap(geometry("leftRightArrow",h,w,adj_or(adj,d)),|x,y|(y,h-x)),
        "quadArrow"=>{let (l,e,s)=(ss*a(2),ss*a(1),ss*a(0)/2.0);one(p().poly(&[(0.0,vc),(l,vc-e),(l,vc-s),(hc-s,vc-s),(hc-s,l),(hc-e,l),(hc,0.0),(hc+e,l),(hc+s,l),(hc+s,vc-s),(w-l,vc-s),(w-l,vc-e),(w,vc),(w-l,vc+e),(w-l,vc+s),(hc+s,vc+s),(hc+s,h-l),(hc+e,h-l),(hc,h),(hc-e,h-l),(hc-s,h-l),(hc-s,vc+s),(l,vc+s),(l,vc+e)]))},
        "leftRightUpArrow"=>{let (l,e,s)=(ss*a(2),ss*a(1),ss*a(0)/2.0);let y=h-e;one(p().poly(&[(0.0,y),(l,y-e),(l,y-s),(hc-s,y-s),(hc-s,l),(hc-e,l),(hc,0.0),(hc+e,l),(hc+s,l),(hc+s,y-s),(w-l,y-s),(w-l,y-e),(w,y),(w-l,h),(w-l,y+s),(l,y+s),(l,h)]))},
        "leftUpArrow"=>{let (l,e,s)=(ss*a(2),ss*a(1),ss*a(0)/2.0);let (x,y)=(w-e,h-e);one(p().poly(&[(0.0,y),(l,y-e),(l,y-s),(x-s,y-s),(x-s,l),(x-e,l),(x,0.0),(w,l),(x+s,l),(x+s,y+s),(l,y+s),(l,h)]))},
        "bentUpArrow"=>{let (l,e,s)=(ss*a(2),ss*a(1),ss*a(0)/2.0);let x=w-e;one(p().poly(&[(0.0,h-2.0*s),(x-s,h-2.0*s),(x-s,l),(x-e,l),(x,0.0),(w,l),(x+s,l),(x+s,h),(0.0,h)]))},
        "bentArrow"=>{let (th,e,l)=(ss*a(0),ss*a(1),ss*a(2));let x=w-l;let y=e-th/2.0;let r=(ss*a(3)).min(x).min(h-y);let r2=(r-th).max(0.0);one(p().m(0.0,h).l(0.0,y+r).on(r,r,180.0,90.0).l(x,y).l(x,0.0).l(w,e).l(x,2.0*e).l(x,y+th).l(th+r2,y+th).on(r2,r2,270.0,-90.0).l(th,h).z())},
        "uturnArrow"=>{let (th,e,l)=(ss*a(0),ss*a(1),ss*a(2));let y5=h*a(4);let y4=y5-l;let x=w-e;let xr=x+th/2.0;let r=(ss*a(3)).min(xr/2.0).min(y4);let r2=(r-th).max(0.0);one(p().m(0.0,h).l(0.0,r).on(r,r,180.0,90.0).l(xr-r,0.0).on(r,r,270.0,90.0).l(xr,y4).l(w,y4).l(x,y5).l(w-2.0*e,y4).l(xr-th,y4).l(xr-th,th+r2).on(r2,r2,0.0,-90.0).l(th+r2,th).on(r2,r2,270.0,-90.0).l(th,h).z())},
        "stripedRightArrow"=>{let (x,y)=(w-(ss*a(1)).min(w),h*a(0)/2.0);let u=ss/32.0;let b=|x0:f32,x1:f32|[(x0,vc-y),(x1,vc-y),(x1,vc+y),(x0,vc+y)];one(p().poly(&b(0.0,u)).poly(&b(2.0*u,4.0*u)).poly(&[(5.0*u,vc-y),(x,vc-y),(x,0.0),(w,vc),(x,h),(x,vc+y),(5.0*u,vc+y)]))},
        "notchedRightArrow"=>{let (l,y)=((ss*a(1)).min(w),h*a(0)/2.0);let x=w-l;one(p().poly(&[(0.0,vc-y),(x,vc-y),(x,0.0),(w,vc),(x,h),(x,vc+y),(0.0,vc+y),(y*l/vc,vc)]))},
        "homePlate"=>{let x=w-(ss*a(0)).min(w);one(p().poly(&[(0.0,0.0),(x,0.0),(w,vc),(x,h),(0.0,h)]))},"chevron"=>{let l=(ss*a(0)).min(w);one(p().poly(&[(0.0,0.0),(w-l,0.0),(w,vc),(w-l,h),(0.0,h),(l,vc)]))},
        "rightArrowCallout"=>{let (s,e,l)=(ss*a(0)/2.0,ss*a(1),ss*a(2));let x=w*a(3);one(p().poly(&[(0.0,0.0),(x,0.0),(x,vc-s),(w-l,vc-s),(w-l,vc-e),(w,vc),(w-l,vc+e),(w-l,vc+s),(x,vc+s),(x,h),(0.0,h)]))},"downArrowCallout"=>remap(geometry("rightArrowCallout",h,w,adj_or(adj,d)),|x,y|(w-y,x)),
        "mathPlus"=>{let (x,y,t)=(w*0.36745,h*0.36745,ss*a(0)/2.0);one(p().poly(&[(hc-x,vc-t),(hc-t,vc-t),(hc-t,vc-y),(hc+t,vc-y),(hc+t,vc-t),(hc+x,vc-t),(hc+x,vc+t),(hc+t,vc+t),(hc+t,vc+y),(hc-t,vc+y),(hc-t,vc+t),(hc-x,vc+t)]))},
        "mathMinus"=>{let (x,y)=(w*0.36745,h*a(0)/2.0);one(p().poly(&[(hc-x,vc-y),(hc+x,vc-y),(hc+x,vc+y),(hc-x,vc+y)]))},
        "mathMultiply"=>{let g=(w*w+h*h).sqrt();let (c,s)=(w/g,h/g);let t=ss*a(0)/2.0;let l=g*0.51965/2.0;let arms=[(c,s),(-c,s),(-c,-s),(c,-s)];let mut v=vec![];for i in 0..4{let (x,y)=arms[i];let (nx,ny)=(-y,x);let (u,q)=arms[(i+1)%4];let k=t/(x*q-y*u).abs().max(0.01);v.push((hc+x*l-nx*t,vc+y*l-ny*t));v.push((hc+x*l+nx*t,vc+y*l+ny*t));v.push((hc+(x+u)*k,vc+(y+q)*k));}one(p().poly(&v))},
        "mathDivide"=>{let (x,y,g,r)=(w*0.36745,h*a(0)/2.0,h*a(1),h*a(2));one(p().poly(&[(hc-x,vc-y),(hc+x,vc-y),(hc+x,vc+y),(hc-x,vc+y)]).oval(hc,vc-y-g-r,r,r).oval(hc,vc+y+g+r,r,r))},
        "mathEqual"=>{let (x,t,g)=(w*0.36745,h*a(0),h*a(1)/2.0);let b=|y:f32|[(hc-x,y),(hc+x,y),(hc+x,y+t),(hc-x,y+t)];one(p().poly(&b(vc-g-t)).poly(&b(vc+g)))},
        "flowChartInputOutput"=>one(p().poly(&[(0.0,h),(w*0.2,0.0),(w,0.0),(w*0.8,h)])),"flowChartPredefinedProcess"=>vec![p().poly(&[(0.0,0.0),(w,0.0),(w,h),(0.0,h)]).full(),p().m(w/8.0,0.0).l(w/8.0,h).m(w*7.0/8.0,0.0).l(w*7.0/8.0,h).line()],
        "flowChartInternalStorage"=>vec![p().poly(&[(0.0,0.0),(w,0.0),(w,h),(0.0,h)]).full(),p().m(w/8.0,0.0).l(w/8.0,h).m(0.0,h/8.0).l(w,h/8.0).line()],
        "flowChartDocument"=>one(p().m(0.0,0.0).l(w,0.0).l(w,h*0.802).c(hc,h*0.802,hc,h*1.1075,0.0,h*0.934).z()),
        "flowChartMultidocument"=>[(0.14,0.0),(0.07,0.085),(0.0,0.17)].iter().map(|(x,y)|{let (ww,hh)=(w*0.86,h*0.83);let (x,y)=(x*w,y*h);p().m(x,y).l(x+ww,y).l(x+ww,y+hh*0.802).c(x+ww/2.0,y+hh*0.802,x+ww/2.0,y+hh*1.1075,x,y+hh*0.934).z().full()}).collect(),
        "flowChartPreparation"=>one(p().poly(&[(0.0,vc),(w*0.2,0.0),(w*0.8,0.0),(w,vc),(w*0.8,h),(w*0.2,h)])),"flowChartManualInput"=>one(p().poly(&[(0.0,h*0.2),(w,0.0),(w,h),(0.0,h)])),"flowChartManualOperation"=>one(p().poly(&[(0.0,0.0),(w,0.0),(w*0.8,h),(w*0.2,h)])),
        "flowChartOffpageConnector"=>one(p().poly(&[(0.0,0.0),(w,0.0),(w,h*0.8),(hc,h),(0.0,h*0.8)])),"flowChartPunchedCard"=>one(p().poly(&[(0.0,h*0.2),(w*0.2,0.0),(w,0.0),(w,h),(0.0,h)])),
        "flowChartPunchedTape"=>{let y=h*0.1;let q=w/4.0;one(p().m(0.0,y).arc(q,y,q,y,180.0,-180.0,true).arc(3.0*q,y,q,y,180.0,180.0,true).l(w,h-y).arc(3.0*q,h-y,q,y,0.0,-180.0,true).arc(q,h-y,q,y,0.0,180.0,true).z())},
        "flowChartSummingJunction"=>{let k=std::f32::consts::FRAC_1_SQRT_2;vec![p().oval(hc,vc,hc,vc).full(),p().m(hc-hc*k,vc-vc*k).l(hc+hc*k,vc+vc*k).m(hc+hc*k,vc-vc*k).l(hc-hc*k,vc+vc*k).line()]},"flowChartOr"=>vec![p().oval(hc,vc,hc,vc).full(),p().m(hc,0.0).l(hc,h).m(0.0,vc).l(w,vc).line()],
        "flowChartCollate"=>one(p().poly(&[(0.0,0.0),(w,0.0),(hc,vc)]).poly(&[(hc,vc),(w,h),(0.0,h)])),"flowChartSort"=>vec![p().poly(&[(0.0,vc),(hc,0.0),(w,vc),(hc,h)]).full(),p().m(0.0,vc).l(w,vc).line()],
        "flowChartOnlineStorage"=>{let r=w/6.0;one(p().m(r,0.0).l(w,0.0).arc(w,vc,r,vc,270.0,-180.0,true).l(r,h).arc(r,vc,r,vc,90.0,180.0,true).z())},"flowChartDelay"=>one(p().m(0.0,0.0).l(hc,0.0).arc(hc,vc,hc,vc,270.0,180.0,true).l(0.0,h).z()),
        "flowChartDisplay"=>{let r=w/6.0;one(p().m(0.0,vc).l(r,0.0).l(w-r,0.0).arc(w-r,vc,r,vc,270.0,180.0,true).l(r,h).z())},
        "star4"=>one(star(w,h,4,a(0)*2.0,1.0,1.0)),"star5"=>one(star(w,h,5,a(0)*2.0,1.05146,1.10557)),"star6"=>one(star(w,h,6,a(0)*2.0,1.1547,1.0)),"star7"=>one(star(w,h,7,a(0)*2.0,1.02572,1.0521)),"star8"=>one(star(w,h,8,a(0)*2.0,1.0,1.0)),"star10"=>one(star(w,h,10,a(0)*2.0,1.05146,1.0)),"star12"=>one(star(w,h,12,a(0)*2.0,1.0,1.0)),"star16"=>one(star(w,h,16,a(0)*2.0,1.0,1.0)),"star24"=>one(star(w,h,24,a(0)*2.0,1.0,1.0)),"star32"=>one(star(w,h,32,a(0)*2.0,1.0,1.0)),
        "ribbon"|"ribbon2"=>{let t=h*a(0).min(0.33);let m=w*a(1).clamp(0.25,0.75);let (l,r)=(hc-m/2.0,hc+m/2.0);let e=w/8.0;let n=(h-t)/2.0;let f=w/16.0;
            let v=vec![p().poly(&[(0.0,t),(l+f,t),(l+f,h),(0.0,h),(e,t+n)]).full(),p().poly(&[(w,t),(r-f,t),(r-f,h),(w,h),(w-e,t+n)]).full(),p().poly(&[(l,h-t),(l+f,h),(l+f,h-t)]).shaded(-35),p().poly(&[(r,h-t),(r-f,h),(r-f,h-t)]).shaded(-35),p().poly(&[(l,0.0),(r,0.0),(r,h-t),(l,h-t)]).full()];
            if preset=="ribbon2"{v}else{remap(v,|x,y|(x,h-y))}},
        "horizontalScroll"=>{let c=ss*a(0).min(0.25);let r=c/2.0;vec![p().m(0.0,2.0*c).arc(r,2.0*c-r,r,r,180.0,90.0,true).l(w-c,c).l(w-c,r).arc(w-r,r,r,r,180.0,180.0,true).l(w,h-2.0*c).arc(w-r,h-2.0*c,r,r,0.0,90.0,true).l(c,h-2.0*c+r).l(c,h-r).arc(r,h-r,r,r,0.0,180.0,true).z().full(),p().m(w-c,c).l(w-r,c).arc(w-r,r,r,r,90.0,-90.0,true).m(w-r,c).l(w-r,r).arc(w-r-r/2.0,r,r/2.0,r/2.0,0.0,180.0,true).m(c,h-2.0*c+r).l(c,2.0*c).arc(r,2.0*c,r,r,0.0,180.0,true).m(r,2.0*c+r).l(r,2.0*c).arc(r+r/2.0,2.0*c,r/2.0,r/2.0,180.0,180.0,true).line()]},
        "verticalScroll"=>remap(geometry("horizontalScroll",h,w,adj_or(adj,d)),|x,y|(y,x)),
        "wave"=>{let y=h*a(0);let k=y*10.0/3.0;one(p().m(0.0,y).c(w/3.0,y-k,w*2.0/3.0,y+k,w,y).l(w,h-y).c(w*2.0/3.0,h-y+k,w/3.0,h-y-k,0.0,h-y).z())},
        "doubleWave"=>{let y=h*a(0);let k=y*10.0/3.0;let s=w/6.0;one(p().m(0.0,y).c(s,y-k,2.0*s,y+k,hc,y).c(4.0*s,y-k,5.0*s,y+k,w,y).l(w,h-y).c(5.0*s,h-y+k,4.0*s,h-y-k,hc,h-y).c(2.0*s,h-y+k,s,h-y-k,0.0,h-y).z())},
        "wedgeRectCallout"|"wedgeRoundRectCallout"=>{
            let (dx,dy)=(w*a(0),h*a(1));let tip=(hc+dx,vc+dy);let r=if preset=="wedgeRectCallout"{0.0}else{ss*a(2)};let flat=dy.abs()-(dx*h/w).abs()>0.0;let gx=if dx>0.0{(w*7.0/12.0,w*10.0/12.0)}else{(w*2.0/12.0,w*5.0/12.0)};let gy=if dy>0.0{(h*7.0/12.0,h*10.0/12.0)}else{(h*2.0/12.0,h*5.0/12.0)};
            let mut q=p().m(r,0.0);if flat&&dy<0.0{q=q.l(gx.0,0.0).l(tip.0,tip.1).l(gx.1,0.0);}q=q.l(w-r,0.0);if r>0.0{q=q.on(r,r,270.0,90.0);}if !flat&&dx>0.0{q=q.l(w,gy.0).l(tip.0,tip.1).l(w,gy.1);}q=q.l(w,h-r);if r>0.0{q=q.on(r,r,0.0,90.0);}
            if flat&&dy>=0.0{q=q.l(gx.1,h).l(tip.0,tip.1).l(gx.0,h);}q=q.l(r,h);if r>0.0{q=q.on(r,r,90.0,90.0);}if !flat&&dx<=0.0{q=q.l(0.0,gy.1).l(tip.0,tip.1).l(0.0,gy.0);}q=q.l(0.0,r);if r>0.0{q=q.on(r,r,180.0,90.0);}one(q.z())},
        "wedgeEllipseCallout"=>{let (dx,dy)=(w*a(0),h*a(1));let t=(dy/h).atan2(dx/w).to_degrees();one(p().arc(hc,vc,hc,vc,t+11.0,338.0,false).l(hc+dx,vc+dy).z())},
        "cloudCallout"=>{let (tx,ty)=(hc+w*a(0),vc+h*a(1));let t=(h*a(1)/h).atan2(a(0));let (ex,ey)=(hc+hc*0.9*t.cos(),vc+vc*0.9*t.sin());let mut v=vec![cloud(w,h).full()];for (k,r) in [(0.28,0.085),(0.66,0.055),(1.0,0.03)]{v.push(p().oval(ex+(tx-ex)*k,ey+(ty-ey)*k,ss*r,ss*r).full());}v},
        "borderCallout1"=>vec![p().poly(&[(0.0,0.0),(w,0.0),(w,h),(0.0,h)]).full(),p().m(w*a(1),h*a(0)).l(w*a(3),h*a(2)).line()],
        _=>one(p().poly(&[(0.0,0.0),(w,0.0),(w,h),(0.0,h)]))
    }
}
fn adj_or<'a>(adj:&'a [i32],d:&'a [i32])->&'a [i32]{if adj.is_empty(){d}else{adj}}
/// Yellow handles that change a shape's form: which value, and where the handle sits.
pub fn handles(preset:&str,w:f32,h:f32,adj:&[i32])->Vec<(usize,(f32,f32))>{
    let d=defaults(preset);let v=|i:usize|adj.get(i).or(d.get(i)).copied().unwrap_or(0) as f32/100000.0;let ss=w.min(h);let (hc,vc)=(w/2.0,h/2.0);
    match preset{
        "roundRect"|"plaque"|"octagon"|"plus"|"bracketPair"|"round2SameRect"|"round2DiagRect"|"snipRoundRect"|"parallelogram"|"trapezoid"|"hexagon"|"frame"|"bevel"=>vec![(0,(ss*v(0),0.0))],
        "snip2SameRect"=>vec![(0,(w-ss*v(0),0.0))],"snip1Rect"|"round1Rect"=>vec![(0,(w-ss*v(0),0.0))],"snip2DiagRect"=>vec![(1,(w-ss*v(1),0.0))],"triangle"=>vec![(0,(w*v(0),0.0))],
        "bentConnector3"|"curvedConnector3"=>vec![(0,(w*v(0),vc))],"donut"|"noSmoking"|"sun"=>vec![(0,(ss*v(0),vc))],"cube"=>vec![(0,(0.0,ss*v(0)))],"can"=>vec![(0,(hc,ss*v(0)))],"moon"=>vec![(0,(ss*v(0),vc))],
        "rightArrow"|"notchedRightArrow"|"stripedRightArrow"=>vec![(0,(0.0,vc-h*v(0)/2.0)),(1,(w-ss*v(1),0.0))],"leftArrow"=>vec![(0,(w,vc-h*v(0)/2.0)),(1,(ss*v(1),0.0))],"leftRightArrow"=>vec![(0,(hc,vc-h*v(0)/2.0)),(1,(ss*v(1),0.0))],
        "downArrow"=>vec![(0,(hc-w*v(0)/2.0,0.0)),(1,(0.0,h-ss*v(1)))],"upArrow"=>vec![(0,(hc-w*v(0)/2.0,h)),(1,(0.0,ss*v(1)))],"upDownArrow"=>vec![(0,(hc-w*v(0)/2.0,vc)),(1,(0.0,ss*v(1)))],
        "homePlate"|"chevron"=>vec![(0,(w-ss*v(0),0.0))],"foldedCorner"=>vec![(0,(w-ss*v(0),h))],"diagStripe"=>vec![(0,(0.0,h*v(0)))],"corner"=>vec![(0,(0.0,h-ss*v(0))),(1,(ss*v(1),0.0))],
        "star4"|"star5"|"star6"|"star7"|"star8"|"star10"|"star12"|"star16"|"star24"|"star32"=>vec![(0,(hc,vc-h*v(0)))],"smileyFace"=>vec![(0,(hc,h*0.7646+h*v(0)))],"wave"|"doubleWave"=>vec![(0,(0.0,h*v(0)))],
        "mathPlus"|"mathMinus"|"mathEqual"|"mathDivide"=>vec![(0,(hc+w*0.36745,vc-if preset=="mathPlus"{ss}else{h}*v(0)/2.0))],"rightArrowCallout"=>vec![(3,(w*v(3),0.0))],"downArrowCallout"=>vec![(3,(0.0,h*v(3)))],
        // The tail of a callout moves in both directions with one handle.
        "wedgeRectCallout"|"wedgeRoundRectCallout"|"wedgeEllipseCallout"|"cloudCallout"=>vec![(100,(hc+w*v(0),vc+h*v(1)))],"borderCallout1"=>vec![(101,(w*v(1),h*v(0))),(102,(w*v(3),h*v(2)))],_=>vec![]
    }
}
/// The adjustment values after dragging a handle to a point inside the shape's box.
pub fn adjust(preset:&str,w:f32,h:f32,adj:&[i32],handle:usize,x:f32,y:f32)->Vec<i32>{
    let mut v:Vec<i32>=defaults(preset).to_vec();for (a,b) in v.iter_mut().zip(adj){*a=*b;}let f=|t:f32|(t*100000.0).round().clamp(-400000.0,400000.0) as i32;let (w,h)=(w.max(1.0),h.max(1.0));
    match handle{100=>{v[0]=f((x-w/2.0)/w);v[1]=f((y-h/2.0)/h);},101=>{v[1]=f(x/w);v[0]=f(y/h);},102=>{v[3]=f(x/w);v[2]=f(y/h);},
        i if i<v.len()=>{
            // Every other handle moves on a line, so the nearest value is searched for.
            let far=|a:i32,v:&mut Vec<i32>|{v[i]=a;handles(preset,w,h,v).iter().find(|q|q.0==i).map_or(f32::MAX,|q|(q.1.0-x).powi(2)+(q.1.1-y).powi(2))};
            let top=match preset{"roundRect"|"plaque"|"octagon"|"donut"|"frame"|"bevel"|"bracketPair"|"plus"|"round1Rect"|"snip1Rect"|"foldedCorner"|"round2SameRect"|"round2DiagRect"|"snip2SameRect"|"snip2DiagRect"|"snipRoundRect"|"star4"|"star5"|"star6"|"star7"|"star8"|"star10"|"star12"|"star16"|"star24"|"star32"|"noSmoking"|"mathEqual"|"mathDivide"=>50000,"sun"=>46000,"wave"|"doubleWave"=>20000,"smileyFace"=>4653,"triangle"|"diagStripe"|"bentConnector3"|"curvedConnector3"|"rightArrowCallout"|"downArrowCallout"=>100000,_=>if i==0{100000}else{200000}};
            let low=if preset=="smileyFace"{-4653}else{0};let mut best=(f32::MAX,v[i]);for k in 0..=200{let a=low+(top-low)*k/200;let e=far(a,&mut v);if e<best.0{best=(e,a);}}v[i]=best.1;}
        _=>{}}v
}
#[cfg(test)]mod tests{use super::*;
    #[test]fn every_shape_has_a_sound_outline(){let mut n=0;for g in GROUPS{for (s,_) in g.shapes{n+=1;let s=crate::objects::preset_of(s);assert!(known(s),"{s}");for (w,h) in [(200.0,120.0),(60.0,200.0),(100.0,100.0)]{let v=geometry(s,w,h,&[]);assert!(!v.is_empty());let mut pts=vec![];
        for p in &v{assert!(matches!(p.d[0],D::M(..)),"{s}");for d in &p.d{match *d{D::M(x,y)|D::L(x,y)=>{assert!(x.is_finite()&&y.is_finite(),"{s}");pts.push((x,y));},D::C(a,b,c,d,x,y)=>{assert!(x.is_finite()&&y.is_finite(),"{s}");pts.extend([(a,b),(c,d),(x,y)]);},D::Z=>{}}}}
        let ext=|f:fn(&(f32,f32))->f32|pts.iter().map(f).fold(f32::MIN,f32::max)-pts.iter().map(f).fold(f32::MAX,f32::min);assert!(ext(|p|p.0)>w*0.25&&ext(|p|p.1)>h*0.15,"{s} {w}x{h}: {} {}",ext(|p|p.0),ext(|p|p.1));
        for (i,(x,y)) in handles(s,w,h,&[]){let a=adjust(s,w,h,&[],i,x,y);for (a,b) in a.iter().zip(defaults(s)){assert!((a-b).abs()<=1000,"{s} handle {i}: {a} for {b}");}}}}}assert!(n>125,"{n}");}
}
