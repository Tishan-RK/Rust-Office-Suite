//! Charts: their data, looks and drawing.
use serde::{Serialize,Deserialize};
use std::result::Result::Ok;
use windows_sys::Win32::Graphics::GdiPlus::*;
use crate::{shapes::D,objects::{outline,pen,solid,write,measure}};
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Series{pub name:String,pub vals:Vec<Option<f64>>,pub color:Option<u32>}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Chart{pub kind:String,pub title:String,pub cats:Vec<String>,pub series:Vec<Series>,/// Lines at the end of a combination.
    #[serde(default)]pub lines:u8,pub palette:u8,
    /// 0 none, 1 below, 2 right, 3 above, 4 left.
    pub legend:u8,pub labels:bool,pub grid:bool,pub xt:String,pub yt:String,/// 0 plain, 1 tinted, 2 dark, 3 framed.
    pub look:u8,pub low:Option<f64>,pub high:Option<f64>,/// Space between groups of bars, in percent.
    pub gap:i32}
pub struct Family{pub name:&'static str,pub kinds:&'static [(&'static str,&'static str)]}
pub const FAMILIES:&[Family]=&[
    Family{name:"Column",kinds:&[("col","Clustered column"),("colStacked","Stacked column"),("col100","100% stacked column")]},
    Family{name:"Bar",kinds:&[("bar","Clustered bar"),("barStacked","Stacked bar"),("bar100","100% stacked bar")]},
    Family{name:"Line",kinds:&[("line","Line"),("lineMarkers","Line with markers"),("lineSmooth","Smooth line"),("lineStacked","Stacked line")]},
    Family{name:"Pie",kinds:&[("pie","Pie"),("doughnut","Doughnut")]},
    Family{name:"Area",kinds:&[("area","Area"),("areaStacked","Stacked area"),("area100","100% stacked area")]},
    Family{name:"Scatter",kinds:&[("scatter","Scatter"),("scatterLines","Scatter with lines"),("bubble","Bubble")]},
    Family{name:"Combination",kinds:&[("combo","Columns with a line"),("comboArea","Area with a line")]},
    Family{name:"Radar",kinds:&[("radar","Radar"),("radarFilled","Filled radar")]},
];
pub const PALETTES:[(&str,[u32;8]);8]=[
    ("Standard",[0x257de0,0xf47230,0x00b894,0xf2a600,0xee7fac,0x008a17,0x6a4ce2,0xec4647]),("Office",[0x4472c4,0xed7d31,0xa5a5a5,0xffc000,0x5b9bd5,0x70ad47,0x264478,0x9e480e]),
    ("Blue",[0x0b3c6f,0x1f5fa8,0x3c82cf,0x6ea6e4,0x9fc5ef,0x2a4f7c,0x5688bb,0xc5dcf5]),("Green",[0x0f4d2f,0x1f7a4a,0x37a169,0x6fc391,0xa3dcb7,0x2f6b4b,0x58a27a,0xcdebd7]),("Warm",[0xb3261e,0xe2632b,0xf0932b,0xf6bd3b,0x8c4a2f,0xd98880,0x7a1f3d,0xf5cba7]),
    ("Cool",[0x1a5276,0x148f8b,0x2e86c1,0x5d6dc7,0x48c9b0,0x7d5ba6,0x85c1e9,0x34495e]),("Gray",[0x262626,0x595959,0x8c8c8c,0xb3b3b3,0x404040,0x737373,0xa6a6a6,0xd0d0d0]),("Bright",[0xe6194b,0x3cb44b,0x4363d8,0xf58231,0x911eb4,0x00a5a5,0xf032e6,0x9a6324])];
pub fn round(k:&str)->bool{matches!(k,"pie"|"doughnut")}
pub fn numeric(k:&str)->bool{matches!(k,"scatter"|"scatterLines"|"bubble")}
impl Chart{
    /// How many of the last series are lines in a combination.
    pub fn tail(&self)->usize{(self.lines as usize).max(1)}
    pub fn sample(kind:&str)->Self{
        let s=|n:&str,v:&[f64]|Series{name:n.into(),vals:v.iter().map(|v|Some(*v)).collect(),color:None};let mut c=Self{kind:kind.into(),title:String::new(),cats:["Category 1","Category 2","Category 3","Category 4"].map(String::from).to_vec(),series:vec![s("Series 1",&[4.3,2.5,3.5,4.5]),s("Series 2",&[2.4,4.4,1.8,2.8]),s("Series 3",&[2.0,2.0,3.0,5.0])],palette:0,legend:1,labels:false,grid:true,xt:String::new(),yt:String::new(),look:0,low:None,high:None,gap:60,lines:0};
        if round(kind){c.cats=["1st quarter","2nd quarter","3rd quarter","4th quarter"].map(String::from).to_vec();c.series=vec![s("Sales",&[8.2,3.2,1.4,1.2])];c.legend=2;c.labels=true;c.title="Sales".into();}else{c.title="Chart title".into();}
        if numeric(kind){c.cats=["0.7","1.8","2.6","3.4","4.1"].map(String::from).to_vec();c.series=vec![s("Y values",&[2.7,3.2,0.8,2.1,3.9])];if kind=="bubble"{c.series.push(s("Size",&[10.0,4.0,8.0,6.0,12.0]));}c.legend=0;}c
    }
    pub fn color(&self,i:usize)->u32{self.series.get(i).and_then(|s|s.color).unwrap_or(PALETTES[self.palette as usize%PALETTES.len()].1[i%8])}
    fn slice(&self,i:usize)->u32{let c=PALETTES[self.palette as usize%PALETTES.len()].1[i%8];if i<8{c}else{let f=|s:u32|{let v=c>>s&255;v+(255-v)*2/5};f(16)<<16|f(8)<<8|f(0)}}
}
pub fn show(v:f64)->String{
    let a=v.abs();let t=if a>=1e9{format!("{:.1}B",v/1e9)}else if a>=1e6{format!("{:.1}M",v/1e6)}else{let r=(v*100.0).round()/100.0;let s=if (r-r.round()).abs()<1e-9{format!("{r:.0}")}else{format!("{r:.2}").trim_end_matches('0').to_owned()};let (i,f)=s.split_once('.').map_or((s.clone(),String::new()),|(a,b)|(a.into(),format!(".{b}")));let (sign,i)=i.strip_prefix('-').map_or(("",i.clone()),|r|("-",r.to_owned()));let mut o=String::new();for (n,c) in i.chars().enumerate(){if n>0&&(i.len()-n)%3==0{o.push(',');}o.push(c);}format!("{sign}{o}{f}")};t.replace(".0B","B").replace(".0M","M")
}
/// Axis steps on round numbers.
pub fn ticks(lo:f64,hi:f64,zero:bool,fixed:(Option<f64>,Option<f64>))->Vec<f64>{
    let (mut lo,mut hi)=if zero{(lo.min(0.0),hi.max(0.0))}else{(lo,hi)};if let Some(v)=fixed.0{lo=v;}if let Some(v)=fixed.1{hi=v;}let span=if hi-lo>0.0{hi-lo}else{1.0};let raw=span/5.0;let base=10f64.powf(raw.log10().floor());let step=[1.0,2.0,2.5,5.0,10.0].iter().map(|m|m*base).find(|s|*s>=raw*0.999).unwrap_or(raw);
    let (a,b)=((lo/step+1e-9).floor() as i64,(hi/step-1e-9).ceil() as i64);(a..=b.max(a+1).min(a+40)).map(|i|i as f64*step).collect()
}
type G=*mut GpGraphics;
unsafe fn rect(g:G,x:f32,y:f32,w:f32,h:f32,c:u32){unsafe{if w>0.0&&h>0.0{let b=solid(0xff000000|c);GdipFillRectangle(g,b.0,x,y,w,h);}}}
unsafe fn lines(g:G,p:&[(f32,f32)],c:u32,w:f32,smooth:bool,close:bool){unsafe{if p.len()<2{return;}let o=outline(&trace(p,smooth,close),1.0);let q=pen(0xff000000|c,w);GdipDrawPath(g,q.0,o.0);}}
/// A line through points, straight or as a curve that never overshoots sideways.
fn trace(p:&[(f32,f32)],smooth:bool,close:bool)->Vec<D>{let mut d=vec![D::M(p[0].0,p[0].1)];for i in 1..p.len(){if smooth{let at=|k:i32|p[k.clamp(0,p.len() as i32-1) as usize];let i=i as i32;let (a,b,c,e)=(at(i-2),at(i-1),at(i),at(i+1));d.push(D::C(b.0+(c.0-a.0)/6.0,b.1+(c.1-a.1)/6.0,c.0-(e.0-b.0)/6.0,c.1-(e.1-b.1)/6.0,c.0,c.1));}else{d.push(D::L(p[i].0,p[i].1));}}if close{d.push(D::Z);}d}
unsafe fn area(g:G,p:&[(f32,f32)],c:u32){unsafe{if p.len()>2{let o=outline(&trace(p,false,true),1.0);let b=solid(c);GdipFillPath(g,b.0,o.0);}}}
unsafe fn dot(g:G,x:f32,y:f32,r:f32,c:u32,ring:u32){unsafe{let b=solid(c);GdipFillEllipse(g,b.0,x-r,y-r,2.0*r,2.0*r);let p=pen(0xff000000|ring,r*0.35);GdipDrawEllipse(g,p.0,x-r,y-r,2.0*r,2.0*r);}}
const F:&str="Calibri";
/// `s` is one pixel at 96 dpi, so text keeps its size when a chart is resized.
pub unsafe fn paint(g:G,c:&Chart,w:f32,h:f32,s:f32){unsafe{
    let (back,ink,soft,rule)=match c.look{1=>(Some(0xf3f5f9),0x222222,0x5a5a5a,0xd4d9e2),2=>(Some(0x22262e),0xf2f2f2,0xb9bfca,0x434a57),_=>(Some(0xffffff),0x262626,0x595959,0xe2e2e2)};
    if let Some(b)=back{rect(g,0.0,0.0,w,h,b);}if c.look==3{let p=pen(0xff000000|0xbfbfbf,s);GdipDrawRectangle(g,p.0,s/2.0,s/2.0,w-s,h-s);}let ground=back.unwrap_or(0xffffff);
    let small=(12.0*s).min(h/14.0).max(1.0);let label=|t:&str,x:f32,y:f32,ww:f32,hh:f32,al:u8,col:u32|write(g,t,(x,y,ww,hh),F,small,0,0xff000000|col,al,1,false);let line=small*1.5;
    let m=12.0*s;let (mut x0,mut y0,mut x1,mut y1)=(m,m*0.8,w-m,h-m*0.8);
    if !c.title.is_empty(){let t=(18.0*s).min(h/9.0);write(g,&c.title,(x0,y0,x1-x0,t*1.5),F,t,0,0xff000000|ink,1,1,false);y0+=t*1.7;}
    let pie=round(&c.kind);let n=c.cats.len().max(c.series.iter().map(|q|q.vals.len()).max().unwrap_or(0));if n==0||c.series.is_empty(){label("Add data to see the chart",x0,y0,x1-x0,y1-y0,1,soft);return;}
    let shown=if c.kind=="bubble"{1}else{c.series.len()};
    // ---- legend
    let keys:Vec<(String,u32)>=if pie{(0..n).map(|i|(c.cats.get(i).cloned().unwrap_or_default(),c.slice(i))).collect()}else{(0..shown).map(|i|(c.series[i].name.clone(),c.color(i))).collect()};
    if c.legend>0{let key=small*0.75;let wide:Vec<f32>=keys.iter().map(|k|measure(g,&k.0,F,small,0,None).0.min(w*0.4)+key+small*0.7).collect();
        if matches!(c.legend,2|4){let ww=wide.iter().copied().fold(0.0,f32::max).min(w*0.4);let left=if c.legend==2{x1-ww}else{x0};let mut y=(y0+y1-line*keys.len() as f32)/2.0;y=y.max(y0);for (t,col) in &keys{if y+line>y1+1.0{break;}rect(g,left,y+(line-key)/2.0,key,key,*col);label(t,left+key*1.3,y,ww-key*1.3,line,0,soft);y+=line;}if c.legend==2{x1-=ww+m;}else{x0+=ww+m;}}
        else{let mut rows:Vec<Vec<usize>>=vec![vec![]];let mut used=0.0;for (i,ww) in wide.iter().enumerate(){if used+ww>x1-x0&&!rows.last().unwrap().is_empty(){rows.push(vec![]);used=0.0;}used+=ww;rows.last_mut().unwrap().push(i);}rows.truncate(3);let hh=rows.len() as f32*line;let mut y=if c.legend==1{y1-hh}else{y0};
            for r in rows{let mut x=(x0+x1-r.iter().map(|i|wide[*i]).sum::<f32>())/2.0;for i in r{rect(g,x,y+(line-key)/2.0,key,key,keys[i].1);label(&keys[i].0,x+key*1.3,y,wide[i]-key*1.3,line,0,soft);x+=wide[i];}y+=line;}if c.legend==1{y1-=hh+small*0.5;}else{y0+=hh+small*0.5;}}}
    let val=|i:usize,j:usize|c.series.get(i).and_then(|s|s.vals.get(j)).copied().flatten();
    if pie{
        let v:Vec<f64>=(0..n).map(|j|val(0,j).unwrap_or(0.0).max(0.0)).collect();let total:f64=v.iter().sum();let d=(x1-x0).min(y1-y0).max(4.0);let (cx,cy)=((x0+x1)/2.0,(y0+y1)/2.0);let r=d/2.0;let mut a=-90.0f32;
        for (j,v) in v.iter().enumerate(){let sweep=if total>0.0{(v/total*360.0) as f32}else{0.0};if sweep<=0.0{continue;}let b=solid(0xff000000|c.slice(j));GdipFillPie(g,b.0,cx-r,cy-r,d,d,a,sweep);a+=sweep;}
        a=-90.0;if v.iter().filter(|v|**v>0.0).count()>1{for v in &v{let t=a.to_radians();lines(g,&[(cx,cy),(cx+(r+s)*t.cos(),cy+(r+s)*t.sin())],ground,2.0*s,false,false);a+=(v/total.max(1e-12)*360.0) as f32;}}
        let hole=if c.kind=="doughnut"{0.56}else{0.0};if hole>0.0{let b=solid(0xff000000|ground);GdipFillEllipse(g,b.0,cx-r*hole,cy-r*hole,d*hole,d*hole);}
        if c.labels&&total>0.0{a=-90.0;for (j,v) in v.iter().enumerate(){let sweep=(v/total*360.0) as f32;if sweep>14.0{let t=(a+sweep/2.0).to_radians();let q=r*if hole>0.0{0.78}else{0.68};let k=c.slice(j);let lum=(k>>16&255)*30+(k>>8&255)*59+(k&255)*11;label(&format!("{:.0}%",v/total*100.0),cx+q*t.cos()-small*2.0,cy+q*t.sin()-line/2.0,small*4.0,line,1,if lum>16000{0x202020}else{0xffffff});}a+=sweep;}}
        return;
    }
    let (stacked,full)=(c.kind.contains("Stacked")||c.kind.contains("100"),c.kind.contains("100"));let sums:Vec<f64>=(0..n).map(|j|(0..shown).map(|i|val(i,j).unwrap_or(0.0).abs()).sum::<f64>().max(1e-12)).collect();
    let value=|i:usize,j:usize|val(i,j).map(|v|if full{v/sums[j]*100.0}else{v});
    // Running totals, positive and negative apart.
    let base=|i:usize,j:usize|{let v=value(i,j).unwrap_or(0.0);if !stacked{return(0.0,v);}let b:f64=(0..i).filter_map(|k|value(k,j)).filter(|q|(*q<0.0)==(v<0.0)||c.kind.starts_with("line")||c.kind.starts_with("area")).sum();(b,b+v)};
    let ends=(0..shown).flat_map(|i|(0..n).map(move|j|(i,j))).filter(|(i,j)|value(*i,*j).is_some()).map(|(i,j)|base(i,j).1);let (lo,hi)=(ends.clone().fold(f64::MAX,f64::min),ends.fold(f64::MIN,f64::max));let (lo,hi)=if lo>hi{(0.0,1.0)}else{(lo,hi)};
    let steps=if full{if lo<0.0{vec![-100.0,-50.0,0.0,50.0,100.0]}else{vec![0.0,20.0,40.0,60.0,80.0,100.0]}}else{ticks(lo,hi,true,(c.low,c.high))};let (lo,hi)=(steps[0],*steps.last().unwrap());let mark=|v:f64|if full{format!("{v:.0}%")}else{show(v)};
    if c.kind.starts_with("radar"){
        let r=((x1-x0).min(y1-y0)/2.0-line).max(4.0);let (cx,cy)=((x0+x1)/2.0,(y0+y1)/2.0);let at=|j:usize,v:f64|{let t=(-90.0+360.0*j as f32/n as f32).to_radians();let q=r*((v-lo)/(hi-lo)) as f32;(cx+q*t.cos(),cy+q*t.sin())};
        for v in &steps[1..]{lines(g,&(0..n).map(|j|at(j,*v)).collect::<Vec<_>>(),rule,s,false,true);label(&mark(*v),cx-small*4.2,at(0,*v).1-line/2.0,small*4.0,line,2,soft);}for j in 0..n{lines(g,&[(cx,cy),at(j,hi)],rule,s,false,false);let (x,y)=at(j,hi);let t=(-90.0+360.0*j as f32/n as f32).to_radians();let ww=w*0.22;let al=if t.cos()>0.2{0}else if t.cos()< -0.2{2}else{1};label(&c.cats.get(j).cloned().unwrap_or_default(),if al==0{x+3.0*s}else if al==2{x-ww-3.0*s}else{x-ww/2.0},y-line/2.0+t.sin()*line*0.6,ww,line,al,soft);}
        for i in 0..shown{let p:Vec<_>=(0..n).map(|j|at(j,value(i,j).unwrap_or(lo))).collect();if c.kind=="radarFilled"{area(g,&p,0x66000000|c.color(i));}lines(g,&p,c.color(i),2.2*s,false,true);if c.kind=="radar"{for q in p{dot(g,q.0,q.1,3.0*s,0xff000000|c.color(i),ground);}}}return;
    }
    // ---- axes
    let flat=c.kind.starts_with("bar");let xy=numeric(&c.kind);
    if !c.yt.is_empty(){let mut st=0;GdipSaveGraphics(g,&mut st);GdipTranslateWorldTransform(g,x0+line/2.0,(y0+y1)/2.0,MatrixOrderPrepend);GdipRotateWorldTransform(g,-90.0,MatrixOrderPrepend);write(g,if flat{&c.xt}else{&c.yt},(-(y1-y0)/2.0,-line/2.0,y1-y0,line),F,small,0,0xff000000|soft,1,1,false);GdipRestoreGraphics(g,st);x0+=line;}else if flat&&!c.xt.is_empty(){let mut st=0;GdipSaveGraphics(g,&mut st);GdipTranslateWorldTransform(g,x0+line/2.0,(y0+y1)/2.0,MatrixOrderPrepend);GdipRotateWorldTransform(g,-90.0,MatrixOrderPrepend);write(g,&c.xt,(-(y1-y0)/2.0,-line/2.0,y1-y0,line),F,small,0,0xff000000|soft,1,1,false);GdipRestoreGraphics(g,st);x0+=line;}
    let below=if flat{&c.yt}else{&c.xt};if !below.is_empty(){label(below,x0,y1-line,x1-x0,line,1,soft);y1-=line;}
    let widest=|t:&mut dyn Iterator<Item=String>|t.map(|t|measure(g,&t,F,small,0,None).0).fold(0.0,f32::max);
    let side=if flat{widest(&mut c.cats.iter().cloned()).min((x1-x0)*0.35)}else{widest(&mut steps.iter().map(|v|mark(*v)))}+small*0.4;let (px,py)=(x0+side,y1-line);let (pw,ph)=((x1-px-small*0.6).max(4.0),(py-y0-small*0.4).max(4.0));let top=py-ph;
    let along=|v:f64|((v.clamp(lo.min(hi),hi)-lo)/(hi-lo)) as f32;let vy=|v:f64|py-ph*along(v);let vx=|v:f64|px+pw*along(v);
    for v in &steps{if flat{let x=vx(*v);if c.grid{rect(g,x,top,s,ph,rule);}label(&mark(*v),x-small*3.0,py,small*6.0,line,1,soft);}else{let y=vy(*v);if c.grid{rect(g,px,y,pw,s,rule);}label(&mark(*v),x0,y-line/2.0,side-small*0.3,line,2,soft);}}
    if xy{
        let xs:Vec<f64>=(0..n).map(|j|c.cats.get(j).and_then(|t|t.trim().replace(',',"").parse().ok()).unwrap_or(j as f64+1.0)).collect();let t=ticks(xs.iter().copied().fold(f64::MAX,f64::min),xs.iter().copied().fold(f64::MIN,f64::max),true,(None,None));let (a,b)=(t[0],*t.last().unwrap());let at=|x:f64|px+pw*((x-a)/(b-a)) as f32;
        for v in &t{let x=at(*v);if c.grid{rect(g,x,top,s,ph,rule);}label(&show(*v),x-small*3.0,py,small*6.0,line,1,soft);}rect(g,px,vy(0.0),pw,1.5*s,soft);
        for i in 0..shown{let mut p:Vec<(f32,f32,usize)>=(0..n).filter_map(|j|value(i,j).map(|v|(at(xs[j]),vy(v),j))).collect();if c.kind=="scatterLines"{p.sort_by(|a,b|a.0.total_cmp(&b.0));lines(g,&p.iter().map(|q|(q.0,q.1)).collect::<Vec<_>>(),c.color(i),2.2*s,true,false);}let big=c.series.get(1).map_or(1.0,|q|q.vals.iter().flatten().fold(0.0f64,|a,b|a.max(*b))).max(1e-12);
            for (x,y,j) in p{let r=if c.kind=="bubble"{((val(1,j).unwrap_or(1.0).max(0.0)/big).sqrt() as f32*ph*0.13).max(3.0*s)}else{4.5*s};dot(g,x,y,r,if c.kind=="bubble"{0xb0000000}else{0xff000000}|c.color(i),ground);if c.labels{label(&show(val(i,j).unwrap_or(0.0)),x-small*3.0,y-r-line,small*6.0,line,1,ink);}}}
        return;
    }
    let extent=if flat{ph}else{pw};let points=c.kind.starts_with("line")||c.kind.starts_with("area")||c.kind=="comboArea";let edge=c.kind.starts_with("area");let band=if edge&&n>1{extent/(n-1) as f32}else{extent/n as f32};let mid=|j:usize|if edge&&n>1{band*j as f32}else{band*(j as f32+0.5)};
    // Category names, thinned out when they would collide.
    if flat{let every=(line*0.9/band).ceil().max(1.0) as usize;for j in (0..n).step_by(every){label(&c.cats.get(j).cloned().unwrap_or_default(),x0,top+mid(j)-line/2.0,side-small*0.3,line,2,soft);}}
    else{let need=widest(&mut c.cats.iter().cloned()).min(small*9.0);let every=(need/band).ceil().max(1.0) as usize;for j in (0..n).step_by(every){let ww=band*every as f32;let mut x=px+mid(j)-ww/2.0;if edge{x=x.clamp(px-side,x1-ww+small);}label(&c.cats.get(j).cloned().unwrap_or_default(),x,py,ww,line,1,soft);}}
    let combo=c.kind.starts_with("combo")&&shown>1;let tail=c.tail().min(shown.saturating_sub(1));let bars=if points{0}else if combo{shown-tail}else{shown};
    let tag=|v:f64,x:f32,y:f32|label(&mark(v),x-small*3.0,y-line,small*6.0,line,1,ink);
    if bars>0{let room=band*100.0/(100.0+c.gap.clamp(0,500) as f32);let each=if stacked{room}else{room/bars as f32};let air=if stacked||each<4.0*s{0.0}else{s};
        for j in 0..n{for i in 0..bars{let Some(v)=value(i,j) else{continue};let (a,b)=base(i,j);let from=mid(j)-room/2.0+if stacked{0.0}else{each*i as f32}+air/2.0;let thick=(each-air).max(0.8);
            if flat{let (p,q)=(vx(a.min(b)),vx(a.max(b)));rect(g,p,top+from,(q-p).max(if v==0.0{0.0}else{s}),thick,c.color(i));if stacked&&i>0&&q-p>3.0*s{rect(g,if v<0.0{q-s}else{p},top+from,s,thick,ground);}if c.labels{if stacked{label(&mark(v),p,top+from,(q-p).max(1.0),thick,1,0xffffff);}else{label(&mark(v),if v<0.0{p-small*5.0-3.0*s}else{q+3.0*s},top+from+(thick-line)/2.0,small*5.0,line,if v<0.0{2}else{0},ink);}}}
            else{let (p,q)=(vy(a.max(b)),vy(a.min(b)));rect(g,px+from,p,thick,(q-p).max(if v==0.0{0.0}else{s}),c.color(i));if stacked&&i>0&&q-p>3.0*s{rect(g,px+from,if v<0.0{p}else{q-s},thick,s,ground);}if c.labels{if stacked{if q-p>line{label(&mark(v),px+from-small,(p+q-line)/2.0,thick+2.0*small,line,1,0xffffff);}}else{tag(v,px+from+thick/2.0,if v<0.0{q+line}else{p});}}}}}
    }
    if points||combo{for i in (if combo&&!points{shown-tail}else{0})..shown{let fill=c.kind.starts_with("area")||c.kind=="comboArea"&&i+tail<shown;let p:Vec<(f32,f32,usize)>=(0..n).filter_map(|j|value(i,j).map(|_|(px+mid(j),vy(base(i,j).1),j))).collect();if p.is_empty(){continue;}
        let xy:Vec<_>=p.iter().map(|q|(q.0,q.1)).collect();
        if fill{let mut v=xy.clone();for q in p.iter().rev(){v.push((q.0,vy(base(i,q.2).0)));}area(g,&v,if stacked{0xff000000}else{0xa0000000}|c.color(i));lines(g,&xy,if stacked{ground}else{c.color(i)},1.5*s,false,false);}
        else{let mut run:Vec<(f32,f32)>=vec![];let mut last=None;for q in &p{if last.is_some_and(|l:usize|l+1!=q.2){lines(g,&run,c.color(i),2.5*s,c.kind=="lineSmooth",false);run.clear();}run.push((q.0,q.1));last=Some(q.2);}lines(g,&run,c.color(i),2.5*s,c.kind=="lineSmooth",false);if c.kind=="lineMarkers"||combo||p.len()==1{for q in &p{dot(g,q.0,q.1,3.6*s,0xff000000|c.color(i),ground);}}}
        if c.labels{for q in &p{tag(value(i,q.2).unwrap_or(0.0),q.0,q.1-3.0*s);}}}}
    if flat{rect(g,vx(0.0),top,1.5*s,ph,soft);}else{rect(g,px,vy(0.0),pw,1.5*s,soft);}
}}
/// Numbers as people write them.
pub fn number(t:&str)->Option<f64>{
    let t=t.trim();let negative=t.starts_with('(')&&t.ends_with(')')||t.contains('-')||t.contains('\u{2212}');if t.is_empty()||t.chars().filter(|c|c.is_alphabetic()).count()>3{return None;}
    if let Ok(v)=t.parse::<f64>(){return v.is_finite().then_some(v);}
    let mut d:String=t.chars().filter(|c|c.is_ascii_digit()||matches!(c,'.'|',')).collect();if !d.contains('.')&&d.matches(',').count()==1&&d.len()-d.find(',')?-1!=3{d=d.replace(',',".");}else{d=d.replace(',',"");}d.parse::<f64>().ok().map(|v|if negative{-v}else{v})
}
#[cfg(test)]mod tests{use super::*;
    #[test]fn axis_steps_cover_the_values(){for (a,b) in [(0.0,4.9),(-3.0,12.0),(0.0,0.0),(900.0,1700.0),(0.0,1e7)]{let t=ticks(a,b,true,(None,None));assert!(t[0]<=a&&*t.last().unwrap()>=b&&(2..=12).contains(&t.len()),"{a} {b} {t:?}");}assert_eq!(show(-1234.5),"-1,234.5");assert_eq!(show(2_500_000.0),"2.5M");assert_eq!(number("$1,234.50"),Some(1234.5));assert_eq!(number("12,5"),Some(12.5));assert_eq!(number("(40)"),Some(-40.0));assert_eq!(number("abcd"),None);}
    #[test]fn charts_draw_with_awkward_data(){for f in FAMILIES{for (k,_) in f.kinds{for (n,m) in [(0,1),(1,1),(1,3),(40,8)]{let mut c=Chart::sample(k);c.cats=(0..n).map(|i|format!("Name {i}")).collect();c.series=(0..m).map(|i|Series{name:format!("S{i}"),vals:(0..n).map(|j|if (i+j)%5==4{None}else{Some((j as f64-3.0)*(i as f64-1.0)*7.0)}).collect(),color:None}).collect();c.labels=true;for (w,h) in [(7000,4000),(900,700)]{crate::objects::pixels(&crate::objects::Object::new(w,h,crate::objects::Kind::Chart(c.clone())),0.066).unwrap();}}}}}
    #[test]fn contact_sheet(){let Some(dir)=std::env::var_os("OFFICE_OBJECT_PREVIEW") else{return};let kinds:Vec<_>=FAMILIES.iter().flat_map(|f|f.kinds).collect();let mut p=crate::objects::Pixels::new(1600,1300).unwrap();p.data.fill(230);unsafe{p.draw(|g|{for (i,(k,_)) in kinds.iter().enumerate(){let mut c=Chart::sample(k);c.look=(i%4) as u8;c.labels=i%3==1||round(k);if i==1{c.xt="Months".into();c.yt="Amount".into();}let mut s=0;GdipSaveGraphics(g,&mut s);GdipTranslateWorldTransform(g,(i%5) as f32*318.0+8.0,(i/5) as f32*258.0+8.0,MatrixOrderPrepend);paint(g,&c,310.0,250.0,0.8);GdipRestoreGraphics(g,s);}}).unwrap();}std::fs::write(std::path::PathBuf::from(dir).join("charts.png"),p.png(false).unwrap()).unwrap();}
}
