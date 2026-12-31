//! Presentations: reading and writing `.pptx`. A slide becomes a page with nothing but
//! objects on it. Each object remembers the markup it came from, and markup that was not
//! changed is written back letter by letter.
use std::{collections::{BTreeMap,HashMap,HashSet},fmt::Write as _,io,sync::{Arc,Mutex,OnceLock}};
use roxmltree::Node;
use crate::{box_text::entry,docx::{Style,esc},object_xml::{self as ox,Media,color,int,kid,on,tw,xfrm},objects::{self,*},media::{self,Clip},package::{HEAD,Links,Pack,RELS,Rel,bad,parse},shapes};
pub use crate::pptx_design::*;
const A:&str="http://schemas.openxmlformats.org/drawingml/2006/main";const P:&str="http://schemas.openxmlformats.org/presentationml/2006/main";const R:&str=RELS;
pub const NS:&str=r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
const CHART:&str="http://schemas.openxmlformats.org/drawingml/2006/chart";
pub const TYPE:&str="application/vnd.openxmlformats-officedocument.presentationml.";
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Back{Color(u32),/// From one colour to another at an angle.
    Shade(u32,u32,i32),Picture(u64)}
impl Default for Back{fn default()->Self{Back::Color(0xffffff)}}
/// Colours in the order of a theme part, with the first four as text, background, second text and second background.
#[derive(Clone,Debug,PartialEq,Eq,Default)]pub struct Theme{pub colors:Vec<u8>,pub head:String,pub body:String}
impl Theme{pub fn color(&self,i:usize)->u32{self.colors.get(i*4..i*4+4).map_or(0,|b|u32::from_be_bytes(b.try_into().unwrap())&0xffffff)}}
/// What belongs to a slide besides its objects.
#[derive(Clone,Debug,PartialEq,Eq,Default)]pub struct Slide{pub layout:String,/// The part this slide was read from.
    pub part:String,/// A background of its own, instead of that of the layout.
    pub own:Option<Back>,pub back:Back,/// Everything the layout puts behind the objects.
    pub art:Vec<Arc<Style>>,pub under:Option<Arc<Style>>,pub theme:Arc<Theme>,pub notes:String,pub hidden:bool,/// How it comes: 0 at once, 1 fade, 2 push, 3 wipe, 4 cover, 5 split.
    pub turn:u8,/// Goes on by itself after so many milliseconds.
    pub auto:u32}
pub const TURNS:[&str;6]=["None","Fade","Push","Wipe","Cover","Split"];
pub const EFFECTS:[&str;5]=["None","Appear","Fade","Fly in","Wipe"];
impl Slide{
    pub fn shown(&self)->Back{self.own.unwrap_or(self.back)}
    /// Prepare the picture for a background that is more than one colour.
    pub fn dress(&mut self,w:i32,h:i32){
        self.under=match self.shown(){Back::Color(_)=>None,Back::Shade(a,b,angle)=>{let mut s=Shape::named("rect");s.line.on=false;s.fill=Fill{on:true,color:a,to:Some(b),angle,clear:0};styled(Object::new(w,h,Kind::Shape(s)))},
            Back::Picture(id)=>{let (pw,ph)=objects::source(id).and_then(|b|crate::docx::pictures::dimensions(&b).ok()).unwrap_or((16,9));let (pw,ph)=(pw as f64,ph as f64);let k=(w as f64/pw).max(h as f64/ph);let (cx,cy)=(((1.0-w as f64/(pw*k))*50000.0) as i32,((1.0-h as f64/(ph*k))*50000.0) as i32);styled(Object::new(w,h,Kind::Picture(Picture{source:id,crop:[cx,cy,cx,cy],light:0,contrast:0,gray:false,line:Line{on:false,..Line::default()},shape:String::new(),shadow:false})))}};
    }
}
fn styled(mut o:Object)->Option<Arc<Style>>{if o.place.wrap==INLINE{o.place=Place{wrap:FRONT,z:1,..Place::default()};}objects::image(o).ok().map(|i|Arc::new(Style{image:Some(i),..Style::default()}))}
pub struct Deck{pub pack:Pack,pub width:i32,pub height:i32,pub slides:Vec<(Slide,Vec<Object>)>,/// Things that are shown but cannot be edited.
    pub kept:usize}
pub fn kind_name(ph:&str)->&'static str{match ph{"title"|"ctrTitle"=>"title","body"|"subTitle"|"obj"|"pic"|"chart"|"tbl"|"dgm"|"media"|"clipArt"|""=>"body","dt"=>"dt","ftr"=>"ftr","sldNum"=>"sldNum",_=>"other"}}

// ---- pictures of a package
fn media_names()->std::sync::MutexGuard<'static,HashMap<(u64,u64),String>>{static S:OnceLock<Mutex<HashMap<(u64,u64),String>>>=OnceLock::new();S.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner())}
fn media_ids()->std::sync::MutexGuard<'static,HashMap<(u64,String),Option<u64>>>{static S:OnceLock<Mutex<HashMap<(u64,String),Option<u64>>>>=OnceLock::new();S.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner())}
fn load_picture(pack:&Pack,part:&str)->Option<u64>{
    let key=(pack.id,part.to_owned());if let Some(v)=media_ids().get(&key){return *v;}let id=pack.parts.get(part).and_then(|b|objects::to_png(b).ok()).map(|b|objects::keep(&b));
    media_ids().insert(key,id);if let Some(i)=id{media_names().entry((pack.id,i)).or_insert(part.to_owned());}id
}

// ---- reading
/// Letters as they look at one level of a list.
#[derive(Clone,Debug)]struct Level{size:f64,font:String,color:u32,bold:bool,italic:bool,under:bool,strike:bool,caps:bool,align:u8,mark:Option<String>,lead:i32,gap:f64}
struct Cx<'a>{pack:&'a Pack,part:&'a str,rels:Vec<Rel>,media:Media,theme:Arc<Theme>,base:Vec<Level>,kept:std::cell::Cell<usize>}
impl Cx<'_>{
    fn target(&self,id:&str)->Option<&Rel>{self.rels.iter().find(|r|r.id==id)}
    fn picture(&self,blip:Node)->Option<u64>{let r=self.target(blip.attribute((R,"embed"))?)?;if r.outside{return None;}load_picture(self.pack,&r.target)}
}
fn bullet(c:&str,font:&str)->String{let c=c.chars().next().unwrap_or('\u{2022}');let f=font.to_lowercase();let c=if f.contains("wingdings"){match c{'\u{a7}'|'\u{f0a7}'|'n'|'\u{f06e}'=>'\u{25aa}','\u{d8}'|'\u{f0d8}'=>'\u{27a2}','\u{fc}'|'\u{f0fc}'=>'\u{2713}','v'|'\u{f076}'=>'\u{2756}','q'|'\u{f071}'|'o'|'\u{f06f}'=>'\u{25ab}','\u{e0}'|'\u{f0e0}'=>'\u{2192}',_=>'\u{2022}'}}else if ('\u{f000}'..='\u{f0ff}').contains(&c)||c=='\u{b7}'{'\u{2022}'}else if c.is_alphanumeric()||c.is_whitespace(){'\u{2022}'}else{c};c.to_string()}
impl Level{
    fn run(&mut self,r:Node,cx:&Cx){
        if let Some(v)=int(r,"sz"){self.size=v as f64;}if r.attribute("b").is_some(){self.bold=on(r,"b");}if r.attribute("i").is_some(){self.italic=on(r,"i");}if let Some(u)=r.attribute("u"){self.under=u!="none";}if let Some(u)=r.attribute("strike"){self.strike=u!="noStrike";}if let Some(c)=r.attribute("cap"){self.caps=c=="all";}
        if let Some(f)=kid(r,"latin").and_then(|n|n.attribute("typeface")){self.font=cx.font(f);}
        for n in r.children().filter(|n|n.is_element()){let c=match n.tag_name().name(){"solidFill"=>color(n,&cx.media,None),"gradFill"=>n.descendants().find(|g|g.tag_name().name()=="gs").and_then(|g|color(g,&cx.media,None)),_=>None};if let Some((c,clear))=c{self.color=if clear>0{mix(c,cx.theme.color(1),clear)}else{c};}}
    }
    fn para(&mut self,p:Node,cx:&Cx){
        if let Some(a)=p.attribute("algn"){self.align=match a{"ctr"=>1,"r"=>2,"just"|"dist"=>3,_=>0};}
        for n in p.children().filter(|n|n.is_element()){match n.tag_name().name(){
            "defRPr"=>self.run(n,cx),"buNone"=>self.mark=None,"buChar"=>{let f=kid(p,"buFont").and_then(|n|n.attribute("typeface")).unwrap_or("");self.mark=Some(bullet(n.attribute("char").unwrap_or(""),f));},"buAutoNum"=>self.mark=Some("1.".into()),"buBlip"=>self.mark=Some("\u{2022}".into()),
            "lnSpc"=>if let Some(v)=kid(n,"spcPct").and_then(|n|percent(n)){self.lead=(v*100.0).round() as i32;}else if let Some(v)=kid(n,"spcPts").and_then(|n|int(n,"val")){self.lead=((v as f64/(self.size*1.2)*100.0).round() as i32).clamp(30,400);},
            "spcBef"=>self.gap=if let Some(v)=kid(n,"spcPts").and_then(|n|int(n,"val")){v as f64}else{kid(n,"spcPct").and_then(|n|percent(n)).unwrap_or(0.0)*self.size},_=>{}}}
    }
    fn span(&self,len:usize,k:f64)->Span{Span{len,font:self.font.clone(),size:((self.size*k/50.0).round() as u16).clamp(2,1600),color:self.color,bold:self.bold,italic:self.italic,underline:self.under,strike:self.strike}}
}
fn percent(n:Node)->Option<f64>{let v=n.attribute("val")?;if let Some(p)=v.strip_suffix('%'){return p.parse::<f64>().ok().map(|v|v/100.0);}v.parse::<f64>().ok().map(|v|v/100000.0)}
pub fn mix(a:u32,b:u32,percent:i32)->u32{let f=|s:u32|{let (x,y)=((a>>s&255) as i32,(b>>s&255) as i32);((x*(100-percent)+y*percent)/100) as u32};f(16)<<16|f(8)<<8|f(0)}
impl Cx<'_>{
    fn font(&self,f:&str)->String{if f.starts_with("+mj"){self.theme.head.clone()}else if f.starts_with("+mn"){self.theme.body.clone()}else{f.to_owned()}}
    fn levels(&self,list:Option<Node>,v:&mut [Level]){let Some(l)=list else{return};if let Some(d)=kid(l,"defPPr"){for q in v.iter_mut(){q.para(d,self);}}for (i,q) in v.iter_mut().enumerate(){if let Some(n)=kid(l,&format!("lvl{}pPr",i+1)){q.para(n,self);}}}
}
/// The same placeholder in a layout or master.
fn holder<'a,'i>(tree:Option<Node<'a,'i>>,ph:&str,idx:u32,master:bool)->Option<Node<'a,'i>>{
    let all:Vec<(Node,&str,u32)>=tree?.descendants().filter(|n|matches!(n.tag_name().name(),"sp"|"pic"|"graphicFrame")).filter_map(|n|{let p=ph_of(n)?;Some((n,p.attribute("type").unwrap_or("obj"),p.attribute("idx").and_then(|v|v.parse().ok()).unwrap_or(0)))}).collect();
    if !master{if let Some(v)=all.iter().find(|v|v.2==idx&&(idx>0||kind_name(v.1)==kind_name(ph))){return Some(v.0);}if let Some(v)=all.iter().find(|v|v.1==ph){return Some(v.0);}}
    all.iter().find(|v|kind_name(v.1)==kind_name(ph)).map(|v|v.0)
}
fn ph_of<'a,'i>(n:Node<'a,'i>)->Option<Node<'a,'i>>{n.children().find(|c|c.tag_name().name().starts_with("nv")).and_then(|n|kid(n,"nvPr")).and_then(|n|kid(n,"ph"))}
fn props<'a,'i>(n:Node<'a,'i>)->Option<Node<'a,'i>>{n.children().find(|c|c.tag_name().name().starts_with("nv")).and_then(|n|kid(n,"cNvPr"))}
#[derive(Clone,Copy)]struct Frame{x:f64,y:f64,w:f64,h:f64,rot:f32,fh:bool,fv:bool}
fn frame(x:Option<Node>)->Option<Frame>{let x=x?;let (o,e)=(kid(x,"off")?,kid(x,"ext")?);Some(Frame{x:int(o,"x")? as f64,y:int(o,"y")? as f64,w:int(e,"cx")? as f64,h:int(e,"cy")? as f64,rot:(int(x,"rot").unwrap_or(0) as f64/60000.0).rem_euclid(360.0) as f32,fh:on(x,"flipH"),fv:on(x,"flipV")})}
fn frame_of(n:Node)->Option<Frame>{frame(kid(n,"xfrm").or_else(||kid(n,"spPr").or_else(||kid(n,"grpSpPr")).and_then(|p|kid(p,"xfrm"))))}
/// Words of a shape. `up` are the same placeholder further up, nearest first.
fn words(own:Option<Node>,up:&[Node],cx:&Cx,mut lv:Vec<Level>,style:Option<Node>)->(Text,u16){
    if let Some((c,_))=style.and_then(|s|kid(s,"fontRef")).and_then(|r|color(r,&cx.media,None)){for l in &mut lv{l.color=c;}}
    let bodies:Vec<Node>=own.into_iter().chain(up.iter().filter_map(|n|kid(*n,"txBody"))).collect();for b in bodies.iter().rev(){cx.levels(kid(*b,"lstStyle"),&mut lv);}
    let attr=|a:&str|bodies.iter().filter_map(|b|kid(*b,"bodyPr")).find_map(|b|b.attribute(a));let mut t=Text{align:lv[0].align,..Text::default()};
    t.valign=match attr("anchor"){Some("ctr")=>1,Some("b")=>2,_=>0};t.vertical=matches!(attr("vert"),Some(v) if v!="horz");t.turn=(attr("rot").and_then(|v|v.parse::<i64>().ok()).unwrap_or(0)/60000) as i32%360+if attr("vert")==Some("vert270"){180}else{0};t.nowrap=attr("wrap")==Some("none");let inset=|a:&str,d:i32|attr(a).and_then(|v|v.parse::<i64>().ok()).map_or(d,tw);let pad=[inset("lIns",144),inset("tIns",72),inset("rIns",144),inset("bIns",72)];if pad!=[144,72,144,72]{t.pad=Some(pad);}
    let fit=bodies.iter().filter_map(|b|kid(*b,"bodyPr")).find_map(|b|b.children().find(|n|n.tag_name().name().ends_with("utofit")||n.tag_name().name()=="spAutoFit"));let mut k=1.0;let mut less=0;let mut shrinks=false;
    if let Some(f)=fit{match f.tag_name().name(){"spAutoFit"=>t.grow=true,"normAutofit"=>{shrinks=true;if own.and_then(|b|kid(b,"bodyPr")).is_some_and(|b|b==f.parent().unwrap()){k=f.attribute("fontScale").and_then(scale).unwrap_or(1.0);less=(f.attribute("lnSpcReduction").and_then(scale).unwrap_or(0.0)*100.0) as i32;}},_=>{}}}
    let l0=lv[0].span(0,k);t.font=l0.font;t.size=l0.size;t.color=l0.color;t.bold=l0.bold;t.italic=l0.italic;t.lead=(lv[0].lead-less).max(30);t.gap=(lv[0].gap*k/5.0).round() as i32;
    let mut spans:Vec<Span>=vec![];let mut aligns=vec![];let mut count=[0u32;9];let mut first=true;let mut shift:Option<i64>=None;
    for p in own.into_iter().flat_map(|b|b.children()).filter(|n|n.has_tag_name((A,"p"))){
        let pr=kid(p,"pPr");let n=pr.and_then(|q|int(q,"lvl")).unwrap_or(0).clamp(0,8) as usize;let mut l=lv[n].clone();if let Some(q)=pr{l.para(q,cx);}if !first{t.text.push('\n');if let Some(s)=spans.last_mut(){s.len+=1;}else{spans.push(l.span(1,k));}}
        let mut line=String::new();let mut runs:Vec<(String,Level)>=vec![];for r in p.children().filter(|n|n.is_element()){match r.tag_name().name(){"r"|"fld"=>{let mut l=l.clone();if let Some(q)=kid(r,"rPr"){l.run(q,cx);if kid(q,"hlinkClick").is_some(){l.color=cx.theme.color(10);l.under=true;}}let w=kid(r,"t").and_then(|t|t.text()).unwrap_or("").replace(['\n','\r'],"");let w=if l.caps{w.to_uppercase()}else{w};runs.push((w,l));},"br"=>{let mut l=l.clone();if let Some(q)=kid(r,"rPr"){l.run(q,cx);}runs.push(("\u{b}".into(),l));},"endParaRPr" if runs.is_empty()=>l.run(r,cx),_=>{}}}
        for (w,_) in &runs{line+=w;}
        if !line.trim().is_empty()||own.is_some_and(|b|b.children().filter(|n|n.has_tag_name((A,"p"))).count()==1){let v=if l.mark.is_some(){0}else{pr.and_then(|q|int(q,"marL")).unwrap_or(0)+pr.and_then(|q|int(q,"indent")).unwrap_or(0).min(0)};shift=Some(shift.map_or(v,|s|s.min(v)));}
        if first{t.gap=(l.gap*k/5.0).round() as i32;t.lead=(l.lead-less).max(30);}first=false;
        if let Some(m)=l.mark.as_ref().filter(|_|!line.trim().is_empty()){let m=if m=="1."{count[n]+=1;for c in &mut count[n+1..]{*c=0;}format!("{}.",count[n])}else{m.clone()};let mark=format!("{}{m}\t","\t".repeat(n));let look=runs.first().map_or(&l,|r|&r.1).span(mark.chars().count(),k);spans.push(Span{underline:false,strike:false,..look});t.text+=&mark;}else if !line.is_empty(){count=[0;9];}
        for (w,l) in &runs{let n=w.chars().count();if n>0{spans.push(l.span(n,k));t.text+=w;}}
        if runs.is_empty()&&t.text.is_empty(){let s=l.span(0,k);t.size=s.size;t.color=s.color;t.font=s.font;t.bold=s.bold;t.italic=s.italic;}
        aligns.push(l.align);
    }
    // A margin that all paragraphs share belongs to the box.
    if let Some(s)=shift.filter(|s|*s>0){let p=t.pad.get_or_insert([144,72,144,72]);p[0]+=tw(s).min(28800);}
    if !t.text.is_empty(){t.set_looks(spans);}if !aligns.is_empty(){t.set_aligns(aligns);}let full=if shrinks{(lv[0].size/50.0).round() as u16}else{0};(t,full)
}
fn scale(v:&str)->Option<f64>{v.strip_suffix('%').map_or_else(||v.parse::<f64>().ok().map(|v|v/100000.0),|p|p.parse::<f64>().ok().map(|v|v/100.0))}
/// Fill and line of a shape, looked up where a placeholder gets them from.
fn figure(own:Node,up:&[Node],cx:&Cx,size:(f64,f64))->io::Result<(Shape,Option<u64>)>{
    let style=kid(own,"style");let chain:Vec<Node>=std::iter::once(own).chain(up.iter().copied()).filter_map(|n|kid(n,"spPr")).collect();let p=*chain.first().ok_or_else(||bad("Shape without properties"))?;let mut o=Shape::named("rect");
    if let Some(p)=chain.iter().find(|p|kid(**p,"prstGeom").is_some()||kid(**p,"custGeom").is_some()){if let Some(g)=kid(*p,"prstGeom"){let n=g.attribute("prst").unwrap_or("rect");let n=if n=="flowChartOfflineStorage"{"flowChartMerge"}else{n};if !shapes::known(n){return Err(bad("Shape kind not supported"));}o.preset=n.into();
        let mut v:Vec<(String,i32)>=kid(g,"avLst").into_iter().flat_map(|l|l.children()).filter(|n|n.is_element()).filter_map(|n|Some((n.attribute("name")?.to_owned(),n.attribute("fmla")?.strip_prefix("val ")?.trim().parse().ok()?))).filter(|v|v.0.starts_with("adj")).collect();v.sort();if !v.is_empty(){let mut a=shapes::defaults(n).to_vec();for (k,x) in v{let i=k[3..].parse::<usize>().unwrap_or(1).max(1)-1;if let Some(q)=a.get_mut(i){*q=x;}}if a!=shapes::defaults(n){o.adj=a;}}}
        else if let Some(g)=kid(*p,"custGeom"){o.free=Some(ox::read_free(g,size.0.max(1.0),size.1.max(1.0))?);}}
    let filled=|p:&&Node|p.children().any(|c|matches!(c.tag_name().name(),"noFill"|"solidFill"|"gradFill"|"pattFill"|"blipFill"|"grpFill"));let mut picture=None;
    let from=chain.iter().find(filled).copied().unwrap_or(p);if let Some(b)=kid(from,"blipFill"){picture=kid(b,"blip").and_then(|b|cx.picture(b));if picture.is_none(){return Err(bad("Picture missing"));}o.fill.on=false;}else{o.fill=ox::read_fill(from,&cx.media,style,None)?;}
    if shapes::open(&o.preset)&&o.free.is_none()&&o.preset!="arc"{o.fill.on=false;}o.line=ox::read_line(chain.iter().find(|p|kid(**p,"ln").is_some()).copied().unwrap_or(p),&cx.media,style);o.shadow=p.descendants().any(|n|n.has_tag_name((A,"outerShdw")));
    if o.preset=="rect"&&kid(own,"nvSpPr").and_then(|n|kid(n,"cNvSpPr")).is_some_and(|n|on(n,"txBox")){o.preset="textBox".into();}Ok((o,picture))
}
/// Presentation of anything that cannot be worked with.
fn stand_in(label:&str)->Kind{let mut s=Shape::named("rect");s.fill=Fill{on:true,color:0xeceef2,..Fill::default()};s.line=Line{color:0xa9afbb,width:3,dash:1,..Line::default()};s.text=Text{text:label.into(),color:0x5b6270,size:24,..Text::default()};Kind::Shape(s)}
fn read_picture(n:Node,cx:&Cx)->io::Result<Kind>{
    let f=kid(n,"blipFill").ok_or_else(||bad("Picture missing"))?;let b=kid(f,"blip").ok_or_else(||bad("Picture missing"))?;let id=cx.picture(b).ok_or_else(||bad("Picture missing"))?;
    if let Some(t)=props(n).and_then(|p|p.attribute("name")).and_then(|n|n.strip_prefix("Equation: ")){let mut e=t.splitn(3,'|');if let (Some(s),Some(c),Some(t))=(e.next().and_then(|v|v.parse().ok()),e.next().and_then(|v|u32::from_str_radix(v,16).ok()),e.next())&&let Ok(o)=crate::equation::object(crate::equation::Equation{text:t.into(),size:s,color:c}){return Ok(o.kind);}}
    let mut p=Picture{source:id,crop:[0;4],light:0,contrast:0,gray:kid(b,"grayscl").is_some(),line:Line{on:false,color:0,width:4,..Line::default()},shape:String::new(),shadow:false};
    if let Some(l)=kid(b,"lum"){p.light=(int(l,"bright").unwrap_or(0)/1000).clamp(-100,100) as i32;p.contrast=(int(l,"contrast").unwrap_or(0)/1000).clamp(-100,100) as i32;}
    if let Some(s)=kid(f,"srcRect"){p.crop=["l","t","r","b"].map(|a|int(s,a).unwrap_or(0).clamp(0,95000) as i32);if p.crop[0]+p.crop[2]>98000||p.crop[1]+p.crop[3]>98000{p.crop=[0;4];}}
    if let Some(s)=kid(n,"spPr"){p.line=ox::read_line(s,&cx.media,None);if let Some(g)=kid(s,"prstGeom").and_then(|g|g.attribute("prst")).filter(|g|*g!="rect"&&shapes::known(g)){p.shape=g.into();}p.shadow=s.descendants().any(|n|n.has_tag_name((A,"outerShdw")));}Ok(Kind::Picture(p))
}
/// The built-in table look that most files use, or what the file says about its own.
fn table_style(t:Node,cx:&Cx)->[(Option<u32>,Option<u32>,bool,Option<u32>);4]{
    let id=kid(t,"tblPr").and_then(|p|kid(p,"tableStyleId")).and_then(|n|n.text()).unwrap_or("").trim().to_owned();let accent=cx.theme.color(4);let mut v=[(None,None,false,None);4];if id.is_empty()||id=="{2D5ABB26-0587-4C30-8999-92F81FD0307C}"{return v;}
    if let Some(d)=cx.pack.parts.iter().find(|p|p.0.ends_with("tableStyles.xml")).and_then(|p|crate::package::text(p.1).ok())&&let Ok(d)=parse(&d)&&let Some(s)=d.descendants().find(|n|n.attribute("styleId")==Some(id.as_str())){
        for (i,n) in ["wholeTbl","band1H","firstRow","lastRow"].into_iter().enumerate(){let Some(n)=kid(s,n) else{continue};let c=kid(n,"tcStyle");let fill=c.and_then(|c|kid(c,"fill")).and_then(|f|kid(f,"solidFill")).and_then(|f|color(f,&cx.media,None)).map(|c|c.0);let tx=kid(n,"tcTxStyle");let line=c.and_then(|c|kid(c,"tcBdr")).and_then(|b|b.descendants().find(|n|n.tag_name().name()=="solidFill")).and_then(|f|color(f,&cx.media,None)).map(|c|c.0);v[i]=(fill,tx.and_then(|t|color(t,&cx.media,None)).map(|c|c.0),tx.is_some_and(|t|on(t,"b")),line);}return v;}
    if id=="{5940675A-B579-460E-94D1-54222C63F5DA}"{v[0].3=Some(cx.theme.color(0));return v;}
    v[0]=(Some(mix(accent,0xffffff,80)),Some(cx.theme.color(0)),false,Some(0xffffff));v[1]=(Some(mix(accent,0xffffff,60)),None,false,None);v[2]=(Some(accent),Some(0xffffff),true,None);v[3]=v[2];v
}
fn read_table(t:Node,cx:&Cx,w:i32,h:i32)->io::Result<Kind>{
    let mut xs=vec![0i64];for g in kid(t,"tblGrid").into_iter().flat_map(|g|g.children()).filter(|n|n.tag_name().name()=="gridCol"){xs.push(xs.last().unwrap()+int(g,"w").unwrap_or(0).max(1));}if xs.len()<2||xs.len()>100{return Err(bad("Table without columns"));}
    let st=table_style(t,cx);let pr=kid(t,"tblPr");let flag=|a:&str|pr.is_some_and(|p|on(p,a));let rows:Vec<Node>=t.children().filter(|n|n.tag_name().name()=="tr").collect();if rows.len()*(xs.len()-1)>2000{return Err(bad("Table too large"));}let last=rows.len().saturating_sub(1);
    let mut cells=vec![];let mut high:Vec<i32>=rows.iter().map(|r|tw(int(*r,"h").unwrap_or(0))).collect();
    for (i,r) in rows.iter().enumerate(){for (j,c) in r.children().filter(|n|n.tag_name().name()=="tc").enumerate(){
        if on(c,"hMerge")||on(c,"vMerge")||j+1>=xs.len(){continue;}let across=int(c,"gridSpan").unwrap_or(1).clamp(1,(xs.len()-1-j) as i64) as usize;let down=int(c,"rowSpan").unwrap_or(1).clamp(1,(rows.len()-i) as i64) as usize;
        let special=if flag("firstRow")&&i==0{2}else if flag("lastRow")&&i==last{3}else if flag("bandRow")&&(i+!flag("firstRow") as usize)%2==1{1}else{0};let pick=|f:&dyn Fn(usize)->bool|if f(special){special}else{0};let look=(st[pick(&|n|st[n].0.is_some())].0,st[pick(&|n|st[n].1.is_some())].1,special>1&&st[special].2,st[0].3);
        let mut lv=cx.base.clone();for l in &mut lv{l.mark=None;if let Some(c)=look.1{l.color=c;}l.bold|=look.2;}let (mut x,_)=words(kid(c,"txBody"),&[],cx,lv,None);let q=kid(c,"tcPr");x.valign=match q.and_then(|q|q.attribute("anchor")){Some("ctr")=>1,Some("b")=>2,_=>0};let m=|a:&str,d:i32|q.and_then(|q|int(q,a)).map_or(d,tw);let pad=[m("marL",144),m("marT",72),m("marR",144),m("marB",72)];x.pad=(pad!=[144,72,144,72]).then_some(pad);x.vertical=q.and_then(|q|q.attribute("vert")).is_some_and(|v|v!="horz");
        let mut s=Shape::named("rect");s.fill=Fill{on:look.0.is_some(),color:look.0.unwrap_or(0xffffff),..Fill::default()};if let Some(q)=q&&q.children().any(|n|matches!(n.tag_name().name(),"noFill"|"solidFill"|"gradFill"|"pattFill")){s.fill=ox::read_fill(q,&cx.media,None,None)?;}
        s.line=Line{on:look.3.is_some(),color:look.3.unwrap_or(0),width:4,..Line::default()};if let Some(l)=q.and_then(|q|["lnB","lnT","lnL","lnR"].iter().find_map(|n|kid(q,n).filter(|l|kid(*l,"solidFill").is_some()))){s.line=Line{on:true,color:color(kid(l,"solidFill").unwrap(),&cx.media,None).map_or(0,|c|c.0),width:int(l,"w").map_or(4,|v|((v as f64/3175.0).round() as i32).clamp(1,40)),..Line::default()};}else if q.is_some_and(|q|["lnB","lnT","lnL","lnR"].iter().all(|n|kid(q,n).is_some_and(|l|kid(l,"noFill").is_some()))){s.line.on=false;}
        s.text=x;let wide=tw(xs[j+across]-xs[j]);if down==1&&!s.text.text.is_empty(){let mut o=Object::new(wide,1,Kind::Shape(s.clone()));o.h=crate::box_text::needed(&o);high[i]=high[i].max(o.h);}cells.push((i,j,down,tw(xs[j]),wide,s));}}
    let mut ys=vec![0];for h in &high{ys.push(ys.last().unwrap()+(*h).max(20));}let parts=cells.into_iter().map(|(i,_,down,x,w,shape)|Part{x,y:ys[i],w,h:ys[i+down]-ys[i],rot:0.0,fh:false,fv:false,shape,inner:None}).collect();let _=(w,h);Ok(Kind::Group{w:tw(*xs.last().unwrap()).max(20),h:(*ys.last().unwrap()).max(20),parts,layout:"table".into()})
}
fn read_graphic(n:Node,cx:&Cx,w:i32,h:i32)->io::Result<Kind>{
    let d=n.descendants().find(|n|n.has_tag_name((A,"graphicData"))).and_then(|n|n.first_element_child()).ok_or_else(||bad("Empty frame"))?;
    match d.tag_name().name(){"tbl"=>read_table(d,cx,w,h),"chart" if d.tag_name().namespace()==Some(CHART)=>{let r=d.attribute((R,"id")).and_then(|i|cx.target(i)).ok_or_else(||bad("Chart data missing"))?;Ok(Kind::Chart(ox::read_chart(&cx.pack.text(&r.target)?,&cx.media)?))},
        "relIds"=>{// A diagram brings along how it looked when it was saved.
            let same=d.attribute((R,"dm")).and_then(|i|cx.target(i)).map(|r|r.target.clone()).unwrap_or_default();let num:String=same.chars().filter(|c|c.is_ascii_digit()).collect();let r=cx.rels.iter().filter(|r|r.is("diagramDrawing")).find(|r|r.target.chars().filter(|c|c.is_ascii_digit()).collect::<String>()==num).or_else(||cx.rels.iter().find(|r|r.is("diagramDrawing"))).ok_or_else(||bad("Diagram without a drawing"))?;
            let t=cx.pack.text(&r.target)?;let x=parse(&t)?;let tree=kid(x.root_element(),"spTree").ok_or_else(||bad("Empty diagram"))?;let sub=Cx{pack:cx.pack,part:&r.target,rels:cx.pack.rels(&r.target),media:cx.media.clone(),theme:cx.theme.clone(),base:cx.base.clone(),kept:Default::default()};let mut parts=vec![];read_parts(tree,&sub,(0.0,0.0,1.0,1.0),&mut parts)?;if parts.is_empty(){return Err(bad("Empty diagram"));}Ok(Kind::Group{w,h,parts,layout:String::new()})},
        "oleObj"=>{let p=d.descendants().find(|n|n.tag_name().name()=="pic").ok_or_else(||bad("Embedded object"))?;read_picture(p,cx)},_=>Err(bad("Unknown content"))}
}
/// The shapes that SmartArt in a text document was drawn with. Its colours come with them.
pub fn diagram(xml:&str,media:&Media)->io::Result<Vec<Part>>{
    let x=parse(xml)?;let tree=kid(x.root_element(),"spTree").ok_or_else(||bad("Empty diagram"))?;let pack=Pack::default();let theme=Arc::new(Theme{colors:media.get("theme").cloned().unwrap_or_default(),head:"Calibri Light".into(),body:"Calibri".into()});
    let plain=Level{size:1800.0,font:theme.body.clone(),color:theme.color(0),bold:false,italic:false,under:false,strike:false,caps:false,align:0,mark:None,lead:100,gap:0.0};let cx=Cx{pack:&pack,part:"",rels:vec![],media:media.clone(),theme,base:vec![plain;9],kept:Default::default()};let mut parts=vec![];read_parts(tree,&cx,(0.0,0.0,1.0,1.0),&mut parts)?;for p in &mut parts{let t=&mut p.shape.text;if t.text.trim().is_empty(){(t.size,t.align,t.lead,t.pad)=(22,0,0,None);}}if parts.is_empty()||parts.len()>300{return Err(bad("Empty diagram"));}Ok(parts)
}
fn read_parts(g:Node,cx:&Cx,map:(f64,f64,f64,f64),out:&mut Vec<Part>)->io::Result<()>{
    for c in g.children().filter(|n|n.is_element()){let name=c.tag_name().name();if !matches!(name,"sp"|"cxnSp"|"pic"|"grpSp"|"graphicFrame"){if name=="AlternateContent"||name=="contentPart"{return Err(bad("Unknown content"));}continue;}if props(c).is_some_and(|p|on(p,"hidden")){continue;}
        let f=frame_of(c).ok_or_else(||bad("Part without a place"))?;let (x,y,w,h)=(map.0+f.x*map.2,map.1+f.y*map.3,f.w*map.2,f.h*map.3);
        if name=="grpSp"&&f.rot==0.0&&!f.fh&&!f.fv{let (cx0,cy0,cw,ch)=child_box(c,&f);read_parts(c,cx,(x-cx0*w/cw,y-cy0*h/ch,w/cw,h/ch),out)?;continue;}
        let mut p=Part{x:tw(x as i64),y:tw(y as i64),w:tw(w as i64).max(1),h:tw(h as i64).max(1),rot:f.rot,fh:f.fh,fv:f.fv,shape:Shape::named("rect"),inner:None};match read_kind(c,cx,&[],p.w,p.h)?.0{Kind::Shape(s)=>p.shape=s,k=>p.inner=Some(Box::new(Object::new(p.w,p.h,k)))}out.push(p);if out.len()>600{return Err(bad("Too many parts"));}}
    Ok(())
}
fn child_box(g:Node,f:&Frame)->(f64,f64,f64,f64){let x=kid(g,"grpSpPr").and_then(|p|kid(p,"xfrm"));let v=|n:&str,a:&str|x.and_then(|x|kid(x,n)).and_then(|n|int(n,a)).map(|v|v as f64);(v("chOff","x").unwrap_or(f.x),v("chOff","y").unwrap_or(f.y),v("chExt","cx").unwrap_or(f.w).max(1.0),v("chExt","cy").unwrap_or(f.h).max(1.0))}
fn read_kind(n:Node,cx:&Cx,up:&[Node],w:i32,h:i32)->io::Result<(Kind,u16)>{
    let size=(w as f64*635.0,h as f64*635.0);Ok((match n.tag_name().name(){
        "sp"|"cxnSp"=>{let (mut s,pic)=figure(n,up,cx,size)?;let mut lv=cx.base.clone();if let Some(p)=ph_of(n).or_else(||up.first().and_then(|n|ph_of(*n))){let k=kind_name(p.attribute("type").unwrap_or("obj"));if let Some(m)=cx.media.get("styles").and_then(|b|std::str::from_utf8(b).ok())&&let Ok(d)=parse(m){cx.levels(kid(d.root_element(),match k{"title"=>"titleStyle","body"=>"bodyStyle",_=>"otherStyle"}),&mut lv);}}
            let (t,full)=words(kid(n,"txBody"),up,cx,lv,kid(n,"style"));s.text=t;if let Some(r)=kid(n,"txXfrm").and_then(|x|int(x,"rot")){s.text.turn=(s.text.turn+(r as f64/60000.0).round() as i32)%360;}if let Some(id)=pic{if !s.text.text.trim().is_empty(){return Err(bad("Words on a picture"));}return Ok((Kind::Picture(Picture{source:id,crop:[0;4],light:0,contrast:0,gray:false,line:s.line,shape:if s.preset=="rect"||s.preset=="textBox"{String::new()}else{s.preset},shadow:s.shadow}),0));}return Ok((Kind::Shape(s),full));},
        "pic"=>read_picture(n,cx)?,"graphicFrame"=>read_graphic(n,cx,w,h)?,
        "grpSp"=>{let f=frame_of(n).ok_or_else(||bad("Group without a place"))?;let (x,y,cw,ch)=child_box(n,&f);let (kx,ky)=(f.w/cw,f.h/ch);let mut parts=vec![];read_parts(n,cx,(-x*kx,-y*ky,kx,ky),&mut parts)?;if parts.is_empty(){return Err(bad("Empty group"));}let layout=props(n).and_then(|p|p.attribute("name")).and_then(|n|n.strip_prefix("Diagram: ")).filter(|n|DIAGRAMS.iter().any(|d|d.0==*n)).unwrap_or("").to_owned();Kind::Group{w,h,parts,layout}},
        _=>return Err(bad("Unknown content"))},0))
}
/// Markup with the name spaces it needs from further out.
fn whole(n:Node)->String{
    let mut x=n.document().input_text()[n.range()].to_owned();let end=x.find(|c:char|c.is_whitespace()||c=='>'||c=='/').unwrap_or(x.len());let mut add=String::new();
    for ns in n.namespaces(){if let Some(p)=ns.name().filter(|p|!matches!(*p,"a"|"r"|"p"|"xml")){if x.contains(&format!("{p}:"))&&!x[..x.find('>').unwrap_or(0)].contains(&format!("xmlns:{p}=")){let _=write!(add,r#" xmlns:{p}="{}""#,ns.uri());}}}x.insert_str(end,&add);x
}
fn hashes(o:&Object)->(u64,u64){let h=|o:&Object|serde_json::to_vec(o).unwrap_or_default().iter().fold(0xcbf29ce484222325u64,|h,b|(h^*b as u64).wrapping_mul(0x100000001b3));
    let mut q=o.clone();q.tag=Tag{ph:q.tag.ph,idx:q.tag.idx,..Tag::default()};q.place=Place::default();(q.w,q.h,q.rot,q.fh,q.fv)=(0,0,0.0,false,false);if let Kind::Group{w,h,parts,layout}=&mut q.kind&&layout.is_empty()&&*w==o.w{(*w,*h)=(0,0);let _=parts;}let look=h(&q);if let Kind::Shape(s)=&mut q.kind{let t=&s.text;s.text=Text{valign:t.valign,pad:t.pad,grow:t.grow,vertical:t.vertical,turn:t.turn,nowrap:t.nowrap,..Text::default()};}(look,h(&q))}
fn geo(o:&Object)->[i32;7]{[o.place.x,o.place.y,o.w,o.h,(o.rot*100.0).round() as i32,o.fh as i32,o.fv as i32]}
/// One thing on a slide. Whatever goes wrong, something is shown and the markup is kept.
fn read_object(n:Node,cx:&Cx,layout:Option<Node>,master:Option<Node>,z:i64)->Option<Object>{
    let mc=n.tag_name().name()=="AlternateContent";let real=if mc{let pick=|w:&str|n.children().filter(|c|c.tag_name().name()==w).find_map(|c|c.children().find(|c|matches!(c.tag_name().name(),"sp"|"pic"|"grpSp"|"graphicFrame"|"cxnSp")));pick("Fallback").or_else(||pick("Choice"))}else{Some(n)};
    let Some(m)=real else{let mut o=Object::new(1440,720,stand_in("Content"));o.tag.kept=true;o.place=Place{wrap:FRONT,z,..Place::default()};tie(&mut o,n,cx);return Some(o);};
    let ph=ph_of(m);let kind=ph.map(|p|p.attribute("type").unwrap_or("obj").to_owned()).unwrap_or_default();let idx=ph.and_then(|p|int(p,"idx")).unwrap_or(0).max(0) as u32;let up:Vec<Node>=if ph.is_some(){let l=holder(layout,&kind,idx,false);let lk=l.and_then(ph_of).and_then(|p|p.attribute("type")).unwrap_or(&kind).to_owned();l.into_iter().chain(holder(master,&lk,idx,true)).collect()}else{vec![]};
    let f=frame_of(m).or_else(||up.iter().find_map(|n|frame_of(*n))).unwrap_or(Frame{x:0.0,y:0.0,w:914400.0,h:457200.0,rot:0.0,fh:false,fv:false});let (w,h)=(tw(f.w as i64).max(1),tw(f.h as i64).max(1));let hidden=props(m).is_some_and(|p|on(p,"hidden"));
    let mut kept=mc||hidden;let (kind_,full)=if hidden{(stand_in("Hidden"),0)}else{read_kind(m,cx,&up,w,h).unwrap_or_else(|_e|{#[cfg(test)]println!("KEPT {_e}");kept=true;(match m.tag_name().name(){"pic"=>stand_in("Picture"),"graphicFrame"=>stand_in("Embedded content"),"grpSp"=>stand_in("Group"),_=>stand_in("Shape")},0)})};
    if m.tag_name().name()=="graphicFrame"&&matches!(kind_,Kind::Picture(_)){kept=true;}let clip=read_clip(m,cx);if clip.is_none()&&m.descendants().any(|n|matches!(n.tag_name().name(),"videoFile"|"audioFile"|"wavAudioFile"|"quickTimeFile")){kept=true;}
    let mut o=Object::new(w,h,kind_);if let Kind::Group{h:gh,layout,..}=&o.kind&&layout=="table"{o.h=(o.h).max(*gh);}(o.rot,o.fh,o.fv)=(f.rot,f.fh,f.fv);o.alt=props(m).and_then(|p|p.attribute("descr")).unwrap_or("").to_owned();o.place=Place{wrap:FRONT,x:tw(f.x as i64),y:tw(f.y as i64),z,..Place::default()};
    o.tag=Tag{ph:kind,idx,full,kept,media:clip.map(Box::new),..Tag::default()};if kept{cx.kept.set(cx.kept.get()+1);}tie(&mut o,n,cx);Some(o)
}
fn tie(o:&mut Object,n:Node,cx:&Cx){let (look,shell)=hashes(o);o.tag.tie=Some(Box::new(Tie{pack:cx.pack.id,part:cx.part.to_owned(),xml:whole(n),look,shell,geo:geo(o)}));}
fn tree<'a,'i>(d:&'a roxmltree::Document<'i>)->Option<Node<'a,'i>>{kid(d.root_element(),"cSld").and_then(|c|kid(c,"spTree"))}
fn things<'a,'i>(t:Node<'a,'i>)->impl Iterator<Item=Node<'a,'i>>{t.children().filter(|n|n.is_element()&&!matches!(n.tag_name().name(),"nvGrpSpPr"|"grpSpPr"|"extLst"))}
fn read_back(c:Option<Node>,cx:&Cx)->Option<Back>{
    let b=kid(c?,"bg")?;if let Some(p)=kid(b,"bgPr"){if let Some(f)=kid(p,"blipFill"){return kid(f,"blip").and_then(|b|cx.picture(b)).map(Back::Picture);}let f=ox::read_fill(p,&cx.media,None,None).ok()?;return Some(match f.to{_ if !f.on=>Back::Color(cx.theme.color(1)),Some(t)=>Back::Shade(f.color,t,f.angle),None=>Back::Color(f.color)});}
    kid(b,"bgRef").and_then(|r|color(r,&cx.media,None)).map(|c|Back::Color(c.0))
}
/// A layout with its master: what every slide made from it has in common.
#[derive(Clone)]pub struct Stage{pub name:String,pub kind:String,pub back:Back,pub art:Vec<Arc<Style>>,pub theme:Arc<Theme>,/// Empty placeholders.
    pub holders:Vec<Object>,media:Media,base:Vec<Level>,layout:String,master:String}
fn theme_of(pack:&Pack,master:&str,map:Option<Node>)->(Arc<Theme>,Media){
    let part=pack.rels(master).into_iter().find(|r|r.is("theme")).map(|r|r.target).unwrap_or_default();let x=pack.text(&part).unwrap_or_default();let c=ox::theme(&x).unwrap_or_else(||[0u32,0xffffff,0x44546a,0xe7e6e6,0x4472c4,0xed7d31,0xa5a5a5,0xffc000,0x5b9bd5,0x70ad47,0x0563c1,0x954f72].iter().flat_map(|c|c.to_be_bytes()).collect());
    let slot=|n:&str|match n{"dk1"=>0,"lt1"=>1,"dk2"=>2,"lt2"=>3,"hlink"=>10,"folHlink"=>11,a=>a.strip_prefix("accent").and_then(|v|v.parse::<usize>().ok()).map_or(0,|v|v.clamp(1,6)+3)};let mut out=c.clone();
    for (i,(n,d)) in [("tx1","dk1"),("bg1","lt1"),("tx2","dk2"),("bg2","lt2"),("accent1","accent1"),("accent2","accent2"),("accent3","accent3"),("accent4","accent4"),("accent5","accent5"),("accent6","accent6"),("hlink","hlink"),("folHlink","folHlink")].into_iter().enumerate(){let s=slot(map.and_then(|m|m.attribute(n)).unwrap_or(d));out[i*4..i*4+4].copy_from_slice(&c[s*4..s*4+4]);}
    let font=|k:&str|parse(&x).ok().and_then(|d|d.descendants().find(|n|n.has_tag_name((A,k))).and_then(|n|kid(n,"latin")).and_then(|n|n.attribute("typeface")).map(str::to_owned)).filter(|f|!f.is_empty()&&!f.starts_with('+')).unwrap_or("Calibri".into());
    let t=Theme{head:font("majorFont"),body:font("minorFont"),colors:out.clone()};(Arc::new(t),Media::from([("theme".to_owned(),out)]))
}
pub fn hint(ph:&str)->&'static str{match ph{"title"|"ctrTitle"=>"Click to add a title","subTitle"=>"Click to add a subtitle","pic"=>"Click to add a picture","chart"=>"Click to add a chart","tbl"=>"Click to add a table","dt"=>"Date","ftr"=>"Footer","sldNum"=>"#",_=>"Click to add text"}}
pub fn stage(pack:&Pack,layout:&str,w:i32,h:i32)->io::Result<Stage>{
    static KNOWN:OnceLock<Mutex<HashMap<(u64,String,i32,i32),Stage>>>=OnceLock::new();let key=(pack.id,layout.to_owned(),w,h);if let Some(s)=KNOWN.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner()).get(&key){return Ok(s.clone());}
    let lt=pack.text(layout)?;let ld=parse(&lt)?;let lrels=pack.rels(layout);let master=lrels.iter().find(|r|r.is("slideMaster")).map(|r|r.target.clone()).ok_or_else(||bad("A layout has no master."))?;let mt=pack.text(&master)?;let md=parse(&mt)?;let mr=md.root_element();
    let over=kid(ld.root_element(),"clrMapOvr").and_then(|o|kid(o,"overrideClrMapping"));let (theme,mut media)=theme_of(pack,&master,over.or_else(||kid(mr,"clrMap")));if let Some(s)=kid(mr,"txStyles"){media.insert("styles".into(),whole(s).replacen("<p:txStyles",&format!("<p:txStyles {NS}"),1).into_bytes());}
    let plain=Level{size:1800.0,font:theme.body.clone(),color:theme.color(0),bold:false,italic:false,under:false,strike:false,caps:false,align:0,mark:None,lead:100,gap:0.0};let mut cx=Cx{pack,part:&master,rels:pack.rels(&master),media,theme:theme.clone(),base:vec![plain;9],kept:Default::default()};
    if let Some(p)=pack.rels("").into_iter().find(|r|r.is("officeDocument")).and_then(|r|pack.text(&r.target).ok())&&let Ok(d)=parse(&p){let mut b=cx.base.clone();cx.levels(kid(d.root_element(),"defaultTextStyle"),&mut b);cx.base=b;}
    let (lc,mc)=(kid(ld.root_element(),"cSld"),kid(mr,"cSld"));let mut art=vec![];let mut back=read_back(mc,&cx).unwrap_or_default();
    if ld.root_element().attribute("showMasterSp").is_none_or(|v|v!="0"&&v!="false")&&let Some(t)=tree(&md){for (i,n) in things(t).filter(|n|ph_of(*n).is_none()).enumerate(){if let Some(o)=read_object(n,&cx,None,None,i as i64+1){art.push(o);}}}
    cx.part=layout;cx.rels=lrels;if let Some(b)=read_back(lc,&cx){back=b;}let mut holders=vec![];
    if let Some(t)=tree(&ld){for (i,n) in things(t).enumerate(){let own=ph_of(n);let Some(mut o)=read_object(n,&cx,None,tree(&md),(i as i64+1)*1024) else{continue};if own.is_none(){art.push(o);continue;}
        // The words in a layout only explain it. How the first level looks is what counts.
        let bullets=if let Kind::Shape(s)=&o.kind{entry(&s.text.text).is_some()}else{false};let first={let up:Vec<Node>=std::iter::once(n).chain(holder(tree(&md),&o.tag.ph,o.tag.idx,true)).collect();read_kind_empty(n,&cx,&up)};if let (Kind::Shape(s),Some(t))=(&mut o.kind,first){s.text=t;}else{let mut s=Shape::named("textBox");s.fill.on=false;s.line.on=false;o.kind=Kind::Shape(s);}
        o.tag.tie=None;o.tag.kept=false;o.alt.clear();o.tag.hint=format!("{}{}",if bullets&&matches!(o.tag.ph.as_str(),"body"|"obj"){crate::box_text::BULLET}else{""},hint(&o.tag.ph));if o.tag.full>0{o.tag.full=o.shape().map_or(0,|s|s.text.size);}holders.push(o);}}
    let s=Stage{name:lc.and_then(|c|c.attribute("name")).unwrap_or("Layout").into(),kind:ld.root_element().attribute("type").unwrap_or("").into(),back,art:art.into_iter().filter_map(|mut o|{o.tag=Tag::default();styled(o)}).collect(),theme,holders,media:cx.media.clone(),base:cx.base.clone(),layout:lt.clone(),master:mt.clone()};let _=w;
    let mut k=KNOWN.get().unwrap().lock().unwrap_or_else(|e|e.into_inner());if k.len()>300{k.clear();}k.insert(key,s.clone());Ok(s)
}
/// The words of a placeholder without any words, as they would look.
fn read_kind_empty(n:Node,cx:&Cx,up:&[Node])->Option<Text>{let k=kind_name(ph_of(n)?.attribute("type").unwrap_or("obj"));let mut lv=cx.base.clone();if let Some(m)=cx.media.get("styles").and_then(|b|std::str::from_utf8(b).ok())&&let Ok(d)=parse(m){cx.levels(kid(d.root_element(),match k{"title"=>"titleStyle","body"=>"bodyStyle",_=>"otherStyle"}),&mut lv);}Some(words(None,up,cx,lv,None).0)}
/// A new slide with the empty placeholders of a layout.
pub fn fresh(pack:&Pack,layout:&str,w:i32,h:i32)->io::Result<(Slide,Vec<Object>)>{
    let s=stage(pack,layout,w,h)?;let mut l=Slide{layout:layout.into(),back:s.back,art:s.art.clone(),theme:s.theme.clone(),..Slide::default()};l.dress(w,h);Ok((l,s.holders.iter().filter(|o|!matches!(o.tag.ph.as_str(),"dt"|"ftr"|"sldNum")).cloned().collect()))
}
fn main_part(pack:&Pack)->io::Result<String>{pack.rels("").into_iter().find(|r|r.is("officeDocument")).map(|r|r.target).filter(|p|pack.parts.contains_key(p)).ok_or_else(||bad("This is not a presentation."))}
/// Masters in order, each with its layouts: part, name, kind.
pub fn layouts(pack:&Pack)->Vec<(String,String,String)>{
    let Ok(m)=main_part(pack) else{return vec![]};let rels=pack.rels(&m);let mut v=vec![];let Ok(t)=pack.text(&m) else{return v};let Ok(d)=parse(&t) else{return v};
    for r in kid(d.root_element(),"sldMasterIdLst").into_iter().flat_map(|l|l.children()).filter_map(|n|n.attribute((R,"id"))).filter_map(|i|rels.iter().find(|r|r.id==i)){let (Ok(x),q)=(pack.text(&r.target),pack.rels(&r.target)) else{continue};let Ok(x)=parse(&x) else{continue};for l in kid(x.root_element(),"sldLayoutIdLst").into_iter().flat_map(|l|l.children()).filter_map(|n|n.attribute((R,"id"))).filter_map(|i|q.iter().find(|r|r.id==i)){if let Ok(t)=pack.text(&l.target)&&let Ok(d)=parse(&t){v.push((l.target.clone(),kid(d.root_element(),"cSld").and_then(|c|c.attribute("name")).unwrap_or("Layout").to_owned(),d.root_element().attribute("type").unwrap_or("").to_owned()));}}}v
}
pub fn master_of(pack:&Pack,layout:&str)->String{pack.rels(layout).into_iter().find(|r|r.is("slideMaster")).map(|r|r.target).unwrap_or_default()}
fn read_turn(root:Node)->(u8,u32){let mut n=kid(root,"transition");if n.is_none(){n=root.children().find(|c|c.tag_name().name()=="AlternateContent"&&c.descendants().any(|d|d.tag_name().name()=="transition")).and_then(|c|c.children().find(|c|c.tag_name().name()=="Fallback").or_else(||c.first_element_child())).and_then(|c|kid(c,"transition"));}
    let Some(t)=n else{return(0,0)};(t.children().find(|n|n.is_element()&&!matches!(n.tag_name().name(),"sndAc"|"extLst")).map_or(0,|k|match k.tag_name().name(){"cut"=>0,"push"=>2,"wipe"=>3,"cover"|"pull"=>4,"split"=>5,_=>1}),int(t,"advTm").unwrap_or(0).clamp(0,3_600_000) as u32)}
/// Order of appearance: shape number, place, effect, together with the one before.
fn read_order(root:Node)->Vec<(String,u16,u8,bool)>{
    let mut v:Vec<(String,u16,u8,bool)>=vec![];for c in kid(root,"timing").into_iter().flat_map(|t|t.descendants()).filter(|n|n.tag_name().name()=="cTn"&&n.attribute("presetClass")==Some("entr")){let Some(id)=c.descendants().find(|n|n.tag_name().name()=="spTgt").and_then(|n|n.attribute("spid")) else{continue};if v.iter().any(|q|q.0==id){continue;}
        let e=match c.attribute("presetID"){Some("10")=>2,Some("2")=>3,Some("22")=>4,_=>1};v.push((id.into(),v.len() as u16+1,e,c.attribute("nodeType")!=Some("clickEffect")));}if let Some(f)=v.first_mut(){f.3=false;}v
}
/// The sound or video of a picture, when the file is in the presentation.
fn read_clip(m:Node,cx:&Cx)->Option<Clip>{
    let p=m.children().find(|n|n.tag_name().name()=="nvPicPr").and_then(|n|kid(n,"nvPr"))?;let f=p.children().find(|n|matches!(n.tag_name().name(),"videoFile"|"audioFile"|"wavAudioFile"|"quickTimeFile"))?;let extra=p.descendants().find(|n|n.tag_name().name()=="media");
    let inside=|id:Option<&str>|cx.rels.iter().find(|r|Some(r.id.as_str())==id&&!r.outside&&cx.pack.parts.contains_key(&r.target)).map(|r|r.target.clone());let part=inside(extra.and_then(|n|n.attribute((R,"embed")))).or_else(||inside(f.attribute((R,"link")))).or_else(||inside(f.attribute((R,"embed"))))?;
    static KNOWN:OnceLock<Mutex<HashMap<(u64,String),u64>>>=OnceLock::new();let key=(cx.pack.id,part.clone());let known=KNOWN.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner()).get(&key).copied();
    let file=known.unwrap_or_else(||{let id=media::keep(cx.pack.parts[&part].clone(),part.rsplit('.').next().unwrap_or("bin"));KNOWN.get().unwrap().lock().unwrap_or_else(|e|e.into_inner()).insert(key,id);id});clip_names().entry((cx.pack.id,file)).or_insert(part);
    let cut=extra.and_then(|n|n.children().find(|c|c.tag_name().name()=="trim"));let ms=|k:&str|cut.and_then(|n|n.attribute(k)).and_then(|v|v.parse::<f64>().ok()).filter(|v|(0.0..4e9).contains(v)).map_or(0,|v|v.round() as u32);
    Some(Clip{file,video:matches!(f.tag_name().name(),"videoFile"|"quickTimeFile"),loud:80,cut:(ms("st"),ms("end")),..Clip::default()})
}
fn clip_names()->std::sync::MutexGuard<'static,HashMap<(u64,u64),String>>{static S:OnceLock<Mutex<HashMap<(u64,u64),String>>>=OnceLock::new();S.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner())}
/// How sounds and videos are played, by the number of their shape.
fn read_play(root:Node)->BTreeMap<String,Clip>{
    let mut o=BTreeMap::new();let Some(t)=kid(root,"timing") else{return o};let to=|n:Node|n.descendants().find(|d|d.tag_name().name()=="spTgt").and_then(|d|d.attribute("spid")).map(str::to_owned);
    for n in t.descendants().filter(|n|matches!(n.tag_name().name(),"video"|"audio")){let (Some(m),Some(id))=(kid(n,"cMediaNode"),to(n)) else{continue};let c=kid(m,"cTn");let off=|k:&str|m.attribute(k).is_some_and(|v|v=="0"||v=="false");
        o.insert(id,Clip{loud:if on(m,"mute"){0}else{(int(m,"vol").unwrap_or(50000)/1000).clamp(0,100) as u8},hide:off("showWhenStopped"),across:int(m,"numSld").unwrap_or(1)>1,full:on(n,"fullScrn"),again:c.and_then(|c|c.attribute("repeatCount")).is_some_and(|v|v!="1000"&&v!="0"),..Clip::default()});}
    for n in t.descendants().filter(|n|n.tag_name().name()=="cTn"&&n.attribute("presetClass")==Some("mediacall")&&n.descendants().any(|c|c.tag_name().name()=="cmd"&&c.attribute("cmd").is_some_and(|v|v.starts_with("play")||v=="togglePause"))){
        if !n.ancestors().any(|a|a.attribute("nodeType")==Some("mainSeq")){continue;}if let Some(c)=to(n).and_then(|i|o.get_mut(&i)){c.how=if n.attribute("nodeType")==Some("clickEffect"){2}else{1};}}
    o
}
fn play_only(c:&Clip)->Clip{Clip{file:0,video:false,cut:(0,0),long:0,new:false,..c.clone()}}
/// The number of the shape in its markup.
fn number(xml:&str)->Option<&str>{let i=xml.find("cNvPr ")?;let t=&xml[i..];let t=&t[..t.find('>')?];let a=t.find(" id=\"")?+5;Some(&t[a..a+t[a..].find('"')?])}
fn notes_of(pack:&Pack,part:&str)->String{let Some(n)=pack.rels(part).into_iter().find(|r|r.is("notesSlide")) else{return String::new()};let Ok(t)=pack.text(&n.target) else{return String::new()};let Ok(d)=parse(&t) else{return String::new()};
    d.descendants().find(|n|n.tag_name().name()=="sp"&&ph_of(*n).is_some_and(|p|p.attribute("type")==Some("body"))).and_then(|n|kid(n,"txBody")).map_or(String::new(),|b|b.children().filter(|n|n.has_tag_name((A,"p"))).map(|p|p.descendants().filter_map(|n|match n.tag_name().name(){"t"=>n.text(),"br"=>Some("\n"),_=>None}).collect::<String>()).collect::<Vec<_>>().join("\n"))}
pub fn read_slide(pack:&Pack,part:&str,w:i32,h:i32)->io::Result<(Slide,Vec<Object>,usize)>{
    let t=pack.text(part)?;let d=parse(&t)?;let root=d.root_element();let rels=pack.rels(part);let layout=rels.iter().find(|r|r.is("slideLayout")).map(|r|r.target.clone()).ok_or_else(||bad("A slide has no layout."))?;let st=stage(pack,&layout,w,h)?;let (ld,md)=(parse(&st.layout)?,parse(&st.master)?);
    let mut theme=st.theme.clone();let mut media=st.media.clone();let mut back=st.back;let mut base=st.base.clone();
    // A slide can swap light and dark.
    if let Some(m)=kid(root,"clrMapOvr").and_then(|o|kid(o,"overrideClrMapping")){let (a,b)=theme_of(pack,&master_of(pack,&layout),Some(m));for l in &mut base{if l.color==theme.color(0){l.color=a.color(0);}}if back==Back::Color(theme.color(1)){back=Back::Color(a.color(1));}theme=a;media.extend(b);}
    let cx=Cx{pack,part,rels,media,theme:theme.clone(),base,kept:Default::default()};let c=kid(root,"cSld");let mut objects=vec![];
    if let Some(t)=tree(&d){for (i,n) in things(t).enumerate(){if let Some(o)=read_object(n,&cx,tree(&ld),tree(&md),(i as i64+1)*1024){objects.push(o);}}}
    for (id,n,e,with) in read_order(root){if let Some(o)=objects.iter_mut().find(|o|o.tag.tie.as_ref().is_some_and(|t|number(&t.xml)==Some(&id))){(o.tag.turn,o.tag.effect,o.tag.with)=(n,e,with);}}
    for (id,c) in read_play(root){if let Some(m)=objects.iter_mut().find(|o|o.tag.tie.as_ref().is_some_and(|t|number(&t.xml)==Some(&id))).and_then(|o|o.tag.media.as_mut()){**m=Clip{file:m.file,video:m.video,cut:m.cut,..c};}}
    let (turn,auto)=read_turn(root);let art=if root.attribute("showMasterSp").is_some_and(|v|v=="0"||v=="false"){vec![]}else{st.art.clone()};for o in &mut objects{if !o.tag.ph.is_empty(){o.tag.hint=st.holders.iter().find(|h|h.tag.ph==o.tag.ph&&h.tag.idx==o.tag.idx).map_or_else(||hint(&o.tag.ph).to_owned(),|h|h.tag.hint.clone());}}
    let mut s=Slide{layout,part:part.into(),own:read_back(c,&cx),back,art,under:None,theme,notes:notes_of(pack,part),hidden:root.attribute("show").is_some_and(|v|v=="0"||v=="false"),turn,auto};s.dress(w,h);Ok((s,objects,cx.kept.get()))
}
pub fn open(bytes:&[u8])->io::Result<Deck>{
    let mut pack=Pack::open(bytes)?;crate::package::usual(&mut pack);let m=main_part(&pack)?;let t=pack.text(&m)?;let d=parse(&t)?;let root=d.root_element();if root.tag_name().name()!="presentation"{return Err(bad("This is not a presentation."));}
    let z=kid(root,"sldSz").ok_or_else(||bad("The slides have no size."))?;let (width,height)=(tw(int(z,"cx").unwrap_or(12192000)),tw(int(z,"cy").unwrap_or(6858000)));if !(4320..=31680).contains(&width)||!(4320..=31680).contains(&height){return Err(bad("Slides wider or higher than 55 cm, or smaller than 8 cm, cannot be opened yet."));}
    let rels=pack.rels(&m);let mut slides=vec![];let mut kept=0;for r in kid(root,"sldIdLst").into_iter().flat_map(|l|l.children()).filter_map(|n|n.attribute((R,"id"))).filter_map(|i|rels.iter().find(|r|r.id==i)){if slides.len()>=1000{return Err(bad("Presentations can have up to 1000 slides."));}let (s,o,k)=read_slide(&pack,&r.target,width,height)?;slides.push((s,o));kept+=k;}
    Ok(Deck{pack,width,height,slides,kept})
}

// ---- things on sheets of cells, which use the same markup with other names around it
pub struct Things<'a>{cx:Cx<'a>}
impl<'a> Things<'a>{
    pub fn new(pack:&'a Pack,part:&'a str,theme:Option<Vec<u8>>)->Self{
        let mut media=Media::new();let mut t=Theme{colors:vec![],head:"Calibri".into(),body:"Calibri".into()};if let Some(b)=theme{t.colors=b.clone();media.insert("theme".into(),b);}else{t.colors=[0u32,0xffffff,0x0e2841,0xe8e8e8,0x156082,0xe97132,0x196b24,0x0f9ed5,0xa02b93,0x4ea72e,0x467886,0x96607d].iter().flat_map(|c|c.to_be_bytes()).collect();}
        let l=Level{size:1100.0,font:"Calibri".into(),color:0,bold:false,italic:false,under:false,strike:false,caps:false,align:0,mark:None,lead:100,gap:0.0};Self{cx:Cx{pack,part,rels:pack.rels(part),media,theme:Arc::new(t),base:vec![l;9],kept:Default::default()}}
    }
    pub fn read(&self,n:Node,w:i32,h:i32)->Object{
        let f=frame_of(n);let kind=read_kind(n,&self.cx,&[],w,h).map(|k|k.0).unwrap_or_else(|_|stand_in(match n.tag_name().name(){"graphicFrame"=>"Shown in the original program",_=>"Object"}));let mut o=Object::new(w.max(1),h.max(1),kind);if let Some(f)=f{(o.rot,o.fh,o.fv)=(f.rot,f.fh,f.fv);}
        if let Some(p)=props(n){o.alt=p.attribute("descr").unwrap_or("").into();}o.place=Place{wrap:FRONT,..Place::default()};o
    }
}
/// Markup for things on a sheet. Pictures are added to the package and `links`.
pub fn sheet_things(pack:&mut Pack,part:&str,links:Links,used:HashSet<u32>,list:&[&Object])->io::Result<(Vec<String>,Links)>{
    let mut new=BTreeMap::new();let mut p=Pen{pack,links,ids:used,new:&mut new,from:part.into()};let mut o=vec![];for q in list{let (x,_)=p.object(q,(0,0))?;let mut x=x.replace("<p:nvPr/>","").replace("<p:nvPr></p:nvPr>","").replace("<p:","<xdr:").replace("</p:","</xdr:");if x.contains("</a:tbl>"){let mut k=(*q).clone();if let Kind::Group{layout,..}=&mut k.kind{layout.clear();}x=p.object(&k,(0,0))?.0.replace("<p:nvPr/>","").replace("<p:nvPr></p:nvPr>","").replace("<p:","<xdr:").replace("</p:","</xdr:");}o.push(x);}Ok((o,p.links))
}

// ---- writing
struct Pen<'a>{pack:&'a mut Pack,links:Links,ids:HashSet<u32>,/// Pictures that were added while writing.
    new:&'a mut BTreeMap<u64,String>,from:String}
fn rgb(c:u32)->String{format!(r#"<a:solidFill><a:srgbClr val="{c:06X}"/></a:solidFill>"#)}
/// The paragraphs of a text.
fn paras_xml(t:&Text,ph:&str)->String{
    let looks=t.looks();let mut each=looks.iter().flat_map(|s|std::iter::repeat_n(s,s.len));let mut last=&looks[0];let mut o=String::new();
    let run=|tag:&str,s:&Span|format!(r#"<a:{tag} lang="en-US" sz="{}" b="{}" i="{}"{}{} dirty="0">{}<a:latin typeface="{f}"/><a:cs typeface="{f}"/></a:{tag}>"#,(s.size as u32*50).clamp(100,400000),s.bold as u8,s.italic as u8,if s.underline{r#" u="sng""#}else{r#" u="none""#},if s.strike{r#" strike="sngStrike""#}else{r#" strike="noStrike""#},rgb(s.color),f=esc(&s.font));
    for (n,l) in t.text.split('\n').enumerate(){
        let e=entry(l);let mark:String=e.map_or(String::new(),|e|l.trim_start_matches('\t').chars().take(e.1-1).collect());let mut skip=e.map_or(0,|e|e.0+e.1);let mut runs:Vec<(&Span,String)>=vec![];for c in l.chars(){let s=each.next().unwrap_or(last);last=s;if skip>0{skip-=1;continue;}match runs.last_mut(){Some(r) if std::ptr::eq(r.0,s)&&c!='\u{b}'&&r.1!="\u{b}"=>r.1.push(c),_=>runs.push((s,c.to_string()))}}let end=last;each.next();
        let bu=match e{Some((lvl,_))=>{let number=mark.ends_with('.')&&mark.len()>1;(format!(r#" marL="{}" indent="-228600"{}"#,(lvl+1)*228600,if lvl>0{format!(r#" lvl="{lvl}""#)}else{String::new()}),if number{let start=mark.trim_end_matches('.').parse::<u32>().unwrap_or(1);format!(r#"<a:buFont typeface="+mj-lt"/><a:buAutoNum type="arabicPeriod"{}/>"#,if start>1&&(n==0||!t.text.split('\n').nth(n-1).and_then(|l|l.trim_start_matches('\t').split_once('.')).and_then(|p|p.0.parse::<u32>().ok()).is_some_and(|p|p+1==start)){format!(r#" startAt="{start}""#)}else{String::new()})}else{format!(r#"<a:buFont typeface="Arial"/><a:buChar char="{}"/>"#,esc(&mark))})},None=>(r#" marL="0" indent="0""#.to_owned(),"<a:buNone/>".to_owned())};
        let _=write!(o,r#"<a:p><a:pPr{} algn="{}">{}{}{}</a:pPr>"#,bu.0,["l","ctr","r","just"][t.align_of(n) as usize%4],if t.lead>0{format!(r#"<a:lnSpc><a:spcPct val="{}"/></a:lnSpc>"#,t.lead*1000)}else{String::new()},if t.gap>0{format!(r#"<a:spcBef><a:spcPts val="{}"/></a:spcBef>"#,t.gap*5)}else{r#"<a:spcBef><a:spcPts val="0"/></a:spcBef>"#.into()},bu.1);
        for (s,w) in &runs{if w=="\u{b}"{let _=write!(o,"<a:br>{}</a:br>",run("rPr",s));}else if ph=="sldNum"{let _=write!(o,r#"<a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="slidenum">{}<a:t>{}</a:t></a:fld>"#,run("rPr",s),esc(w));}else{let _=write!(o,"<a:r>{}<a:t>{}</a:t></a:r>",run("rPr",s),esc(w));}}
        o+=&run("endParaRPr",end);o+="</a:p>";
    }o
}
fn body_xml(t:&Text,ph:&str,full:u16,tag:&str)->String{let e=t.edges();let fit=if t.grow{"<a:spAutoFit/>"}else if full>0{"<a:normAutofit/>"}else{"<a:noAutofit/>"};let up=t.vertical&&t.turn>=180;let rot=t.turn-if up{180}else{0};format!(r#"<{tag}><a:bodyPr rot="{}" vert="{}" wrap="{}" lIns="{}" tIns="{}" rIns="{}" bIns="{}" rtlCol="0" anchor="{}">{fit}</a:bodyPr><a:lstStyle/>{}</{tag}>"#,rot*60000,if up{"vert270"}else if t.vertical{"vert"}else{"horz"},if t.nowrap{"none"}else{"square"},e.0 as i64*635,e.1 as i64*635,e.2 as i64*635,e.3 as i64*635,["t","ctr","b"][t.valign as usize%3],paras_xml(t,ph))}
impl Pen<'_>{
    fn id(&mut self)->u32{let i=(2..).find(|i|!self.ids.contains(i)).unwrap();self.ids.insert(i);i}
    fn picture(&mut self,source:u64)->String{
        let part=media_names().get(&(self.pack.id,source)).cloned().filter(|p|self.pack.parts.contains_key(p)).or_else(||self.new.get(&source).cloned()).unwrap_or_else(||{let n=self.pack.free(if self.from.starts_with("xl/"){"xl/media/image"}else{"ppt/media/image"},".png");let b=objects::source(source).map(|b|b.to_vec()).unwrap_or_default();self.pack.put(&n,b);self.pack.endings.insert("png".into(),"image/png".into());self.new.insert(source,n.clone());n});self.links.add("image",&part,false)
    }
    /// A sound or a video with its file, as the markup that belongs to a picture.
    fn clip(&mut self,c:&Clip)->Option<String>{
        let part=match clip_names().get(&(self.pack.id,c.file)).cloned().filter(|p|self.pack.parts.contains_key(p)).or_else(||self.new.get(&!c.file).cloned()){Some(p)=>p,None=>{let (b,ext)=media::file(c.file)?;let n=self.pack.free("ppt/media/media",&format!(".{ext}"));self.pack.parts.insert(n.clone(),b);self.pack.endings.entry(ext.clone()).or_insert_with(||media::type_of(&ext).into());self.new.insert(!c.file,n.clone());n}};
        let a=self.links.add("http://schemas.microsoft.com/office/2007/relationships/media",&part,false);let (tag,b)=if c.video{("videoFile",self.links.add("video",&part,false))}else{("audioFile",self.links.add("audio",&part,false))};
        Some(format!(r#"<p:nvPr><a:{tag} r:link="{b}"/><p:extLst><p:ext uri="{{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}}"><p14:media xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" r:embed="{a}">{}</p14:media></p:ext></p:extLst></p:nvPr>"#,if c.cut==(0,0){String::new()}else{let t=|k:&str,v:u32|if v>0{format!(r#" {k}="{v}""#)}else{String::new()};format!("<p14:trim{}{}/>",t("st",c.cut.0),t("end",c.cut.1))}))
    }
    fn drawn(&mut self,o:&Object)->io::Result<String>{let mut o=o.clone();(o.rot,o.fh,o.fv)=(0.0,false,false);let b=objects::pixels(&o,220.0/1440.0)?.png(true)?;Ok(self.picture(objects::keep(&b)))}
    /// Any object as new markup, at a place given in the units of the file.
    fn object(&mut self,o:&Object,at:(i64,i64))->io::Result<(String,u32)>{
        let id=self.id();let (w,h)=(o.w as i64*635,o.h as i64*635);let clip=match &o.tag.media{Some(c) if !self.from.starts_with("xl/")=>self.clip(c),_=>None};let x=xfrm(at.0,at.1,w,h,o.rot,o.fh,o.fv);let ph=if o.tag.ph.is_empty(){String::new()}else{format!(r#"<p:ph{}{}/>"#,if o.tag.ph=="obj"{String::new()}else{format!(r#" type="{}""#,esc(&o.tag.ph))},if o.tag.idx>0{format!(r#" idx="{}""#,o.tag.idx)}else{String::new()})};
        let name=match &o.kind{Kind::Group{layout,..} if DIAGRAMS.iter().any(|d|d.0==layout)=>format!("Diagram: {layout}"),Kind::Equation(e)=>format!("Equation: {}|{:06X}|{}",e.size,e.color,e.text),_ if kind_name(&o.tag.ph)=="title"=>format!("Title {id}"),_=>format!("{} {id}",o.label())};let nv=format!(r#"<p:cNvPr id="{id}" name="{}"{}{}"#,esc(&name),if o.alt.is_empty(){String::new()}else{format!(r#" descr="{}""#,esc(&o.alt))},if clip.is_some(){r#"><a:hlinkClick r:id="" action="ppaction://media"/></p:cNvPr>"#}else{"/>"});
        Ok((match &o.kind{
            Kind::Shape(s) if shapes::connector(&s.preset)=>format!("<p:cxnSp><p:nvCxnSpPr>{nv}<p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>{x}{}{}{}</p:spPr></p:cxnSp>",ox::geometry_xml(s),ox::line_xml(&s.line),if s.shadow{ox::SHADOW}else{""}),
            Kind::Shape(s)=>format!("<p:sp><p:nvSpPr>{nv}{}<p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{x}{}{}{}{}</p:spPr>{}</p:sp>",if !ph.is_empty(){r#"<p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>"#}else if s.preset=="textBox"{r#"<p:cNvSpPr txBox="1"/>"#}else{"<p:cNvSpPr/>"},ox::geometry_xml(s),ox::fill_xml(&s.fill),ox::line_xml(&s.line),if s.shadow{ox::SHADOW}else{""},body_xml(&s.text,&o.tag.ph,o.tag.full,"p:txBody")),
            Kind::Picture(p)=>{let r=self.picture(p.source);let mut eff=String::new();if p.gray{eff+="<a:grayscl/>";}if p.light!=0||p.contrast!=0{let _=write!(eff,r#"<a:lum bright="{}" contrast="{}"/>"#,p.light*1000,p.contrast*1000);}let crop=if p.crop==[0;4]{String::new()}else{format!(r#"<a:srcRect l="{}" t="{}" r="{}" b="{}"/>"#,p.crop[0],p.crop[1],p.crop[2],p.crop[3])};
                format!(r#"<p:pic><p:nvPicPr>{nv}<p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr>{}</p:nvPicPr><p:blipFill><a:blip r:embed="{r}">{eff}</a:blip>{crop}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{x}<a:prstGeom prst="{}"><a:avLst/></a:prstGeom>{}{}</p:spPr></p:pic>"#,clip.as_deref().unwrap_or("<p:nvPr/>"),if p.shape.is_empty(){"rect"}else{&p.shape},if p.line.on{ox::line_xml(&p.line)}else{String::new()},if p.shadow{ox::SHADOW}else{""})},
            Kind::Equation(_)|Kind::Grid(_)=>{let r=self.drawn(o)?;format!(r#"<p:pic><p:nvPicPr>{nv}<p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{r}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{x}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#)},
            Kind::Chart(c)=>{let book=ox::workbook(c)?;let part=self.pack.free("ppt/charts/chart",".xml");self.pack.typed(&part,ox::CHART_TYPE,ox::chart_xml(c));let b=self.pack.free("ppt/embeddings/Microsoft_Excel_Sheet",".xlsx");self.pack.put(&b,book);self.pack.endings.insert("xlsx".into(),ox::BOOK_TYPE.into());self.pack.set_rels(&part,&[Rel{id:"rId1".into(),kind:format!("{RELS}/package"),target:b,outside:false}]);let r=self.links.add("chart",&part,false);
                frame_xml(&nv,&ph,&x,CHART,&format!(r#"<c:chart xmlns:c="{CHART}" r:id="{r}"/>"#))},
            Kind::Group{parts,layout,w:gw,h:gh} if layout=="table"=>frame_xml(&nv,&ph,&x,"http://schemas.openxmlformats.org/drawingml/2006/table",&table_xml(parts,(o.w as f64/(*gw).max(1) as f64,o.h as f64/(*gh).max(1) as f64))),
            Kind::Group{w:gw,h:gh,parts,..}=>{let mut b=String::new();for p in parts{let mut q=p.inner.as_ref().map_or_else(||Object::new(p.w,p.h,Kind::Shape(p.shape.clone())),|i|(**i).clone());(q.w,q.h,q.rot,q.fh,q.fv)=(p.w,p.h,p.rot,p.fh,p.fv);b+=&self.object(&q,(p.x as i64*635,p.y as i64*635))?.0;}
                format!("<p:grpSp><p:nvGrpSpPr>{nv}<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{}</p:grpSpPr>{b}</p:grpSp>",x.replace("</a:xfrm>",&format!(r#"<a:chOff x="0" y="0"/><a:chExt cx="{}" cy="{}"/></a:xfrm>"#,*gw as i64*635,*gh as i64*635)))}
        },id))
    }
    /// The markup an object came with, brought up to date; None when it has to be written anew.
    fn again(&mut self,o:&Object)->Option<(String,u32)>{
        let t=o.tag.tie.as_ref().filter(|t|t.pack==self.pack.id)?;if !o.tag.kept&&o.tag.media.as_ref().is_some_and(|m|m.new){return None;}let (look,shell)=hashes(o);let mut x=t.xml.clone();
        if !o.tag.kept&&look!=t.look{if shell!=t.shell||!matches!(o.kind,Kind::Shape(_)){return None;}let s=o.shape()?;x=new_words(&x,&paras_xml(&s.text,&o.tag.ph))?;}
        if geo(o)!=t.geo{x=new_place(&x,o)?;}
        // Numbers of relationships belong to the slide the markup came from.
        if t.part!=self.from{let old=self.pack.rels(&t.part);let mut out=String::new();let mut rest=x.as_str();while let Some(i)=rest.find(" r:"){let (a,b)=rest.split_at(i+3);out+=a;let Some(q)=b.find("=\"").filter(|q|b[..*q].bytes().all(|c|c.is_ascii_alphabetic())) else{rest=b;continue};let v=&b[q+2..];let e=v.find('"')?;out+=&b[..q+2];match old.iter().find(|r|r.id==v[..e]){Some(r)=>{let mut to=r.target.clone();if !r.outside&&!["image","slide","video","audio","media","hyperlink","slideLayout"].iter().any(|k|r.is(k))&&self.links.list.iter().all(|l|l.target!=r.target){to=self.pack.copy(&r.target)?;}out+=&self.links.add(&r.kind,&to,r.outside);
                if r.is("diagramData"){for d in old.iter().filter(|d|d.is("diagramDrawing")){let to=self.pack.copy(&d.target)?;self.links.add(&d.kind,&to,false);}}},None=>out+=&v[..e]}rest=&v[e..];}out+=rest;x=out;}
        let old=number(&x)?.to_owned();let id=match old.parse::<u32>().ok().filter(|i|self.ids.insert(*i)){Some(i)=>i,None=>{let i=self.id();let at=x.find("cNvPr ")?;let a=at+x[at..].find(" id=\"")?+5;x.replace_range(a..a+old.len(),&i.to_string());i}};Some((x,id))
    }
}
fn frame_xml(nv:&str,ph:&str,x:&str,uri:&str,body:&str)->String{format!(r#"<p:graphicFrame><p:nvGraphicFramePr>{nv}<p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr>{ph}</p:nvPr></p:nvGraphicFramePr>{}<a:graphic><a:graphicData uri="{uri}">{body}</a:graphicData></a:graphic></p:graphicFrame>"#,x.replace("<a:xfrm","<p:xfrm").replace("</a:xfrm>","</p:xfrm>"))}
fn table_xml(parts:&[Part],k:(f64,f64))->String{
    let lines=|f:&dyn Fn(&Part)->(i32,i32)|{let mut v:Vec<i32>=parts.iter().flat_map(|p|{let q=f(p);[q.0,q.0+q.1]}).collect();v.sort();v.dedup_by(|a,b|(*a-*b).abs()<8);v};let (xs,ys)=(lines(&|p|(p.x,p.w)),lines(&|p|(p.y,p.h)));let near=|v:&[i32],x:i32|(0..v.len()).min_by_key(|i|(v[*i]-x).abs()).unwrap_or(0);
    let mut o=String::from("<a:tbl><a:tblPr/><a:tblGrid>");for w in xs.windows(2){let _=write!(o,r#"<a:gridCol w="{}"/>"#,((w[1]-w[0]) as f64*635.0*k.0).round() as i64);}o+="</a:tblGrid>";
    for i in 0..ys.len().saturating_sub(1){let _=write!(o,r#"<a:tr h="{}">"#,((ys[i+1]-ys[i]) as f64*635.0*k.1).round() as i64);for j in 0..xs.len()-1{let hit=parts.iter().find(|p|{let (a,b,c,d)=(near(&xs,p.x),near(&xs,p.x+p.w),near(&ys,p.y),near(&ys,p.y+p.h));(a..b).contains(&j)&&(c..d).contains(&i)});let Some(p)=hit else{o+="<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p/></a:txBody><a:tcPr/></a:tc>";continue};
        let (a,b,c,d)=(near(&xs,p.x),near(&xs,p.x+p.w),near(&ys,p.y),near(&ys,p.y+p.h));let mut at=String::new();if j==a&&b-a>1{let _=write!(at,r#" gridSpan="{}""#,b-a);}if i==c&&d-c>1{let _=write!(at,r#" rowSpan="{}""#,d-c);}if j>a{at+=r#" hMerge="1""#;}if i>c{at+=r#" vMerge="1""#;}
        let s=&p.shape;let e=s.text.edges();let own=j==a&&i==c;let words=if own{paras_xml(&s.text,"")}else{"<a:p/>".into()};let l=ox::line_xml(&s.line);let edge:String=["lnL","lnR","lnT","lnB"].iter().map(|n|l.replace("<a:ln>",&format!("<a:{n}>")).replace("<a:ln ",&format!("<a:{n} ")).replace("</a:ln>",&format!("</a:{n}>"))).collect();
        let _=write!(o,r#"<a:tc{at}><a:txBody><a:bodyPr/><a:lstStyle/>{words}</a:txBody><a:tcPr marL="{}" marT="{}" marR="{}" marB="{}" anchor="{}">{edge}{}</a:tcPr></a:tc>"#,e.0 as i64*635,e.1 as i64*635,e.2 as i64*635,e.3 as i64*635,["t","ctr","b"][s.text.valign as usize%3],ox::fill_xml(&s.fill));}o+="</a:tr>";}
    o+"</a:tbl>"
}
/// Do something with markup and the places of its parts.
fn with<T>(x:&str,f:impl FnOnce(Node,usize)->Option<T>)->Option<T>{let head=format!("<x {NS}>");let all=format!("{head}{x}</x>");let d=roxmltree::Document::parse(&all).ok()?;f(d.root_element().first_element_child()?,head.len())}
fn new_words(x:&str,paras:&str)->Option<String>{with(x,|n,off|{let b=kid(n,"txBody")?;let list:Vec<_>=b.children().filter(|n|n.has_tag_name((A,"p"))).collect();let (a,z)=(list.first()?.range().start-off,list.last()?.range().end-off);let mut o=format!("{}{paras}{}",&x[..a],&x[z..]);if let Some(f)=kid(b,"bodyPr").and_then(|b|kid(b,"normAutofit")){let r=f.range();o.replace_range(r.start-off..r.end-off,"<a:normAutofit/>");}Some(o)})}
fn new_place(x:&str,o:&Object)->Option<String>{
    let turn=xfrm(o.place.x as i64*635,o.place.y as i64*635,o.w as i64*635,o.h as i64*635,o.rot,o.fh,o.fv);
    // Every version of the same thing moves along.
    with(x,|n,off|{let all:Vec<Node>=if n.tag_name().name()=="AlternateContent"{n.children().filter(|c|c.is_element()).filter_map(|c|c.first_element_child()).collect()}else{vec![n]};let mut out=x.to_owned();for n in all.into_iter().rev(){
        let p=kid(n,"spPr").or_else(||kid(n,"grpSpPr"));if let Some(f)=kid(n,"xfrm").or_else(||p.and_then(|p|kid(p,"xfrm"))){let own=&x[f.range().start-off..f.range().end-off];let tag=if own.starts_with("<p:"){"p"}else if own.starts_with("<a:"){"a"}else{return None};let inner:String=["chOff","chExt"].iter().filter_map(|t|kid(f,t)).map(|t|x[t.range().start-off..t.range().end-off].to_owned()).collect();let t=turn.replace("</a:xfrm>",&format!("{inner}</a:xfrm>")).replace("<a:xfrm",&format!("<{tag}:xfrm")).replace("</a:xfrm>",&format!("</{tag}:xfrm>"));out.replace_range(f.range().start-off..f.range().end-off,&t);}
        else if let Some(p)=p{let r=p.range();let own=&x[r.start-off..r.end-off];if own.ends_with("/>"){let t=format!("{}>{turn}</p:spPr>",own.trim_end_matches("/>").trim_end());out.replace_range(r.start-off..r.end-off,&t);}else{let i=own.find('>')?+1;out.insert_str(r.start-off+i,&turn);}}else{return None;}}Some(out)})
}
fn order_xml(list:&[(u32,&Object)])->String{
    let mut v:Vec<&(u32,&Object)>=list.iter().filter(|v|v.1.tag.turn>0&&v.1.tag.effect>0).collect();let clips:Vec<(u32,&Clip)>=list.iter().filter_map(|v|Some((v.0,v.1.tag.media.as_deref()?))).collect();if v.is_empty()&&clips.is_empty(){return String::new();}v.sort_by_key(|v|v.1.tag.turn);let mut id=2;let mut next=||{id+=1;id};
    let mut clicks:Vec<Vec<&(u32,&Object)>>=vec![];for q in v{if q.1.tag.with&&!clicks.is_empty(){clicks.last_mut().unwrap().push(q);}else{clicks.push(vec![q]);}}
    let mut o=String::new();let mut build=String::new();for c in clicks{let mut inner=String::new();for (i,(sp,ob)) in c.iter().enumerate(){let to=format!(r#"<p:tgtEl><p:spTgt spid="{sp}"/></p:tgtEl>"#);if matches!(ob.kind,Kind::Shape(_)){let _=write!(build,r#"<p:bldP spid="{sp}" grpId="0" animBg="1"/>"#);}
        let (preset,sub)=match ob.tag.effect{2=>(10,0),3=>(2,4),4=>(22,1),_=>(1,0)};let main=next();let show=format!(r#"<p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>{to}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>"#,next());
        let anim=|id:i32,attr:&str,from:&str,end:&str|format!(r#"<p:anim calcmode="lin" valueType="num"><p:cBhvr additive="base"><p:cTn id="{id}" dur="500" fill="hold"/>{to}<p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="{from}"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="{end}"/></p:val></p:tav></p:tavLst></p:anim>"#);
        let more=match ob.tag.effect{2|4=>format!(r#"<p:animEffect transition="in" filter="{}"><p:cBhvr><p:cTn id="{}" dur="500"/>{to}</p:cBhvr></p:animEffect>"#,if ob.tag.effect==2{"fade"}else{"wipe(left)"},next()),3=>{let a=next();let b=next();anim(a,"ppt_x","#ppt_x","#ppt_x")+&anim(b,"ppt_y","1+#ppt_h/2","#ppt_y")},_=>String::new()};let sub=if ob.tag.effect==4{8}else{sub};
        let _=write!(inner,r#"<p:par><p:cTn id="{main}" presetID="{preset}" presetClass="entr" presetSubtype="{sub}" fill="hold"{} nodeType="{}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{show}{more}</p:childTnLst></p:cTn></p:par>"#,if matches!(ob.kind,Kind::Shape(_)){r#" grpId="0""#}else{""},if i==0{"clickEffect"}else{"withEffect"});}
        let _=write!(o,r#"<p:par><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{inner}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#,next(),next());}
    // Sounds and videos: those that start by themselves come first, those that wait for a click last.
    let call=|cmd:&str,node:&str,preset:u8,sp:u32,long:u32,a:i32,b:i32|format!(r#"<p:par><p:cTn id="{a}" presetID="{preset}" presetClass="mediacall" presetSubtype="0" fill="hold" nodeType="{node}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:cmd type="call" cmd="{cmd}"><p:cBhvr><p:cTn id="{b}" dur="{}" fill="hold"/><p:tgtEl><p:spTgt spid="{sp}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par>"#,long.max(1));
    let group=|begin:&str,inner:&str,a:i32,b:i32|format!(r#"<p:par><p:cTn id="{a}" fill="hold"><p:stCondLst>{begin}</p:stCondLst><p:childTnLst><p:par><p:cTn id="{b}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{inner}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#);
    let mut first=String::new();for (i,(sp,c)) in clips.iter().filter(|c|c.1.how==1).enumerate(){let (a,b)=(next(),next());first+=&call("playFrom(0.0)",if i==0{"afterEffect"}else{"withEffect"},1,*sp,c.long,a,b);}
    if !first.is_empty(){let (a,b)=(next(),next());o.insert_str(0,&group(r#"<p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond>"#,&first,a,b));}
    for (sp,c) in clips.iter().filter(|c|c.1.how==2){let (a,b,d,e)=(next(),next(),next(),next());o+=&group(r#"<p:cond delay="indefinite"/>"#,&call("playFrom(0.0)","clickEffect",1,*sp,c.long,a,b),d,e);}
    let mut own=String::new();for (sp,c) in &clips{let tag=if c.video{"video"}else{"audio"};let to=format!(r#"<p:tgtEl><p:spTgt spid="{sp}"/></p:tgtEl>"#);
        let _=write!(own,r#"<p:{tag}{}><p:cMediaNode vol="{}"{}{}><p:cTn id="{}"{} fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn>{to}</p:cMediaNode></p:{tag}>"#,if c.full&&c.video{r#" fullScrn="1""#}else{""},c.loud as u32*1000,if c.across{r#" numSld="999""#}else{""},if c.hide{r#" showWhenStopped="0""#}else{""},next(),if c.again{r#" repeatCount="indefinite""#}else{""});
        let (a,b,d,e,s)=(next(),next(),next(),next(),next());let on=format!(r#"<p:cond evt="onClick" delay="0">{to}</p:cond>"#);let _=write!(own,r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="{s}" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst>{on}</p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync><p:childTnLst>{}</p:childTnLst></p:cTn><p:nextCondLst>{on}</p:nextCondLst></p:seq>"#,group(r#"<p:cond delay="0"/>"#,&call("togglePause","clickEffect",2,*sp,1,a,b),d,e));}
    let main=if o.is_empty(){String::new()}else{format!(r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{o}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>"#)};
    format!(r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>{main}{own}</p:childTnLst></p:cTn></p:par></p:tnLst>{}</p:timing>"#,if build.is_empty(){String::new()}else{format!("<p:bldLst>{build}</p:bldLst>")})
}
fn turn_xml(kind:u8,auto:u32)->String{if kind==0&&auto==0{return String::new();}format!(r#"<p:transition{}>{}</p:transition>"#,if auto>0{format!(r#" advTm="{auto}""#)}else{String::new()},["","<p:fade/>",r#"<p:push dir="l"/>"#,"<p:wipe/>","<p:cover/>",r#"<p:split orient="vert" dir="out"/>"#][kind as usize%6])}
fn back_xml(b:Back,pen:&mut Pen)->String{let f=match b{Back::Color(c)=>rgb(c),Back::Shade(a,b,angle)=>ox::fill_xml(&Fill{on:true,color:a,to:Some(b),angle,clear:0}),Back::Picture(id)=>format!(r#"<a:blipFill dpi="0" rotWithShape="1"><a:blip r:embed="{}"/><a:srcRect/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#,pen.picture(id))};format!("<p:bg><p:bgPr>{f}<a:effectLst/></p:bgPr></p:bg>")}
/// The whole file. Slides that nobody touched keep every letter.
pub fn save(deck:&Pack,w:i32,h:i32,slides:&[(Arc<Slide>,Vec<Arc<Object>>)])->io::Result<Vec<u8>>{
    if slides.is_empty(){return Err(bad("A presentation needs at least one slide."));}let mut pack=deck.clone();let before=pack.reached();let main=main_part(&pack)?;let old=pack.rels(&main);let source=pack.text(&main)?;let d=parse(&source)?;let root=d.root_element();let mut new=BTreeMap::new();let mut done:Vec<String>=vec![];let mut used=HashSet::new();
    for (s,objects) in slides{
        let known=!s.part.is_empty()&&deck.parts.contains_key(&s.part);let part=if known&&used.insert(s.part.clone()){s.part.clone()}else{pack.free("ppt/slides/slide",".xml")};done.push(part.clone());
        let was=if known{read_slide(deck,&s.part,w,h).ok()}else{None};if part==s.part&&was.as_ref().is_some_and(|q|q.0==**s&&q.1.len()==objects.len()&&q.1.iter().zip(objects).all(|(a,b)|same(a,b))){continue;}
        let mut links=if known{deck.rels(&s.part)}else{vec![]};if part!=s.part{links.retain(|r|!r.is("notesSlide")&&!r.is("comments")&&!r.is("comment"));for r in &mut links{if !r.outside&&!["image","slide","video","audio","media","slideLayout"].iter().any(|k|r.is(k))&&let Some(n)=pack.copy(&r.target){r.target=n;}}}
        links.retain(|r|!r.is("slideLayout"));let mut pen=Pen{pack:&mut pack,links:Links{part:part.clone(),list:links},ids:HashSet::from([1]),new:&mut new,from:if known{s.part.clone()}else{String::new()}};pen.links.add("slideLayout",&s.layout,false);
        let mut body=String::new();let mut ids=vec![];let mut order:Vec<&Arc<Object>>=objects.iter().collect();order.sort_by_key(|o|(o.place.wrap,o.place.z));
        // Numbers that are taken by unchanged objects must not be given to new ones.
        let taken:Vec<u32>=order.iter().filter_map(|o|o.tag.tie.as_ref().filter(|t|t.pack==pen.pack.id).and_then(|t|number(&t.xml)?.parse().ok())).collect();pen.ids.extend(&taken);for t in taken.iter().collect::<HashSet<_>>(){pen.ids.remove(t);}
        let spare:HashSet<u32>=taken.iter().copied().collect();let mut later=vec![];for o in &order{match pen.again(o){Some((x,id))=>later.push((Some(x),id,*o)),None=>later.push((None,0,*o))}}pen.ids.extend(spare);
        for (x,id,o) in later{let (x,id)=match x{Some(x)=>(x,id),None=>pen.object(o,(o.place.x as i64*635,o.place.y as i64*635))?};body+=&x;ids.push((id,&**o));}
        let own=s.own.map(|b|(b,was.as_ref().is_some_and(|q|q.0.own==Some(b))));let text=if known{deck.text(&s.part)?}else{format!(r#"{HEAD}<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#)};
        let x=parse(&text)?;let sld=x.root_element();let cs=kid(sld,"cSld").ok_or_else(||bad("A slide is damaged."))?;let tr=kid(cs,"spTree").ok_or_else(||bad("A slide is damaged."))?;let cut=|n:Node|&text[n.range()];let open=|n:Node|{let t=cut(n);t[..t.find('>').map_or(0,|i|i+1)].to_owned()};
        let mut head=open(sld);let show=head.find(" show=\"").map(|i|(i,i+7+head[i+7..].find('"').unwrap_or(0)+1));if let Some((a,b))=show{head.replace_range(a..b,"");}if s.hidden{head.insert_str(head.len()-1,r#" show="0""#);}
        let mut o=text[..sld.range().start].to_owned()+&head+&open(cs);if let Some((b,same))=own{if same&&let Some(g)=kid(cs,"bg"){o+=cut(g);}else{o+=&back_xml(b,&mut pen);}}
        o+=&open(tr);for n in ["nvGrpSpPr","grpSpPr"]{if let Some(n)=kid(tr,n){o+=cut(n);}}o+=&body;if let Some(n)=kid(tr,"extLst"){o+=cut(n);}o+="</p:spTree>";for n in cs.children().filter(|n|n.is_element()&&!matches!(n.tag_name().name(),"bg"|"spTree")){o+=cut(n);}o+="</p:cSld>";
        if let Some(n)=kid(sld,"clrMapOvr"){o+=cut(n);}
        let has=|n:Node,t:&str|n.tag_name().name()==t||n.tag_name().name()=="AlternateContent"&&n.descendants().any(|d|d.tag_name().name()==t);
        if was.as_ref().is_some_and(|q|(q.0.turn,q.0.auto)==(s.turn,s.auto)){for n in sld.children().filter(|n|has(*n,"transition")){o+=cut(n);}}else{o+=&turn_xml(s.turn,s.auto);}
        let now:Vec<(String,u16,u8,bool)>={let mut v:Vec<_>=ids.iter().filter(|v|v.1.tag.turn>0).map(|v|(v.0.to_string(),v.1.tag.turn,v.1.tag.effect,v.1.tag.with)).collect();v.sort_by_key(|v|v.1);v};
        let plays:BTreeMap<String,Clip>=ids.iter().filter_map(|v|Some((v.0.to_string(),play_only(v.1.tag.media.as_deref()?)))).collect();let old_plays:BTreeMap<String,Clip>=if known{let had=read_play(sld);was.iter().flat_map(|w|&w.1).filter_map(|o|{let n=number(&o.tag.tie.as_ref()?.xml)?.to_owned();let m=o.tag.media.as_deref()?;Some((n.clone(),had.get(&n).cloned().unwrap_or_else(||play_only(m))))}).collect()}else{BTreeMap::new()};
        if known&&now==read_order(sld)&&plays==old_plays{for n in sld.children().filter(|n|has(*n,"timing")){let all=n.descendants().filter(|d|d.tag_name().name()=="spTgt").all(|d|d.attribute("spid").and_then(|v|v.parse().ok()).is_some_and(|v:u32|ids.iter().any(|i|i.0==v)));if all{o+=cut(n);}else{o+=&order_xml(&ids);}}}else{o+=&order_xml(&ids);}
        if let Some(n)=kid(sld,"extLst"){o+=cut(n);}o+="</p:sld>";
        // Relationships that the markup names but that nothing uses any more would keep parts alive.
        let layout=pen.links.list.clone();let mut list:Vec<Rel>=layout.into_iter().filter(|r|o.contains(&format!("\"{}\"",r.id))||!["image","video","audio","media","chart","hyperlink","oleObject","diagramData","diagramLayout","diagramColors","diagramQuickStyle","package"].iter().any(|k|r.is(k))).collect();if !o.contains("dgm:relIds"){list.retain(|r|!r.is("diagramDrawing"));}
        parse(&o).map_err(|e|io::Error::other(format!("A slide could not be written: {e}")))?;pack.typed(&part,&format!("{TYPE}slide+xml"),o);pack.set_rels(&part,&list);
        let had=was.as_ref().map_or("",|q|q.0.notes.as_str());if s.notes!=if part==s.part{had}else{""}{write_notes(&mut pack,&main,&part,&s.notes)?;}
    }
    // The list of slides, and everything that would point to slides that are gone.
    let mut links=Links{part:main.clone(),list:pack.rels(&main)};let gone:Vec<String>=old.iter().filter(|r|r.is("slide")&&!done.contains(&r.target)).map(|r|r.id.clone()).collect();links.list.retain(|r|!gone.contains(&r.id));let ids:HashMap<String,u32>=kid(root,"sldIdLst").into_iter().flat_map(|l|l.children()).filter_map(|n|Some((old.iter().find(|r|Some(r.id.as_str())==n.attribute((R,"id")))?.target.clone(),n.attribute("id")?.parse().ok()?))).collect();
    let mut top=ids.values().copied().max().unwrap_or(255).max(255);let mut list=String::from("<p:sldIdLst>");let same=kid(root,"sldIdLst").map(|l|l.children().filter_map(|n|n.attribute((R,"id"))).filter_map(|i|old.iter().find(|r|r.id==i)).map(|r|r.target.clone()).collect::<Vec<_>>()).unwrap_or_default()==done;
    for p in &done{let id=ids.get(p).copied().unwrap_or_else(||{top+=1;top});let _=write!(list,r#"<p:sldId id="{id}" r:id="{}"/>"#,links.add("slide",p,false));}list+="</p:sldIdLst>";let text=pack.text(&main)?;let d=parse(&text)?;let root=d.root_element();let mut o=text.clone();
    let size=format!(r#"<p:sldSz cx="{}" cy="{}"/>"#,w as i64*635,h as i64*635);let mut edits:Vec<(std::ops::Range<usize>,String)>=vec![];if let Some(z)=kid(root,"sldSz")&&(tw(int(z,"cx").unwrap_or(0)),tw(int(z,"cy").unwrap_or(0)))!=(w,h){edits.push((z.range(),size));}
    if !same{match kid(root,"sldIdLst"){Some(l)=>edits.push((l.range(),list)),None=>{let at=["handoutMasterIdLst","notesMasterIdLst","sldMasterIdLst"].iter().find_map(|n|kid(root,n)).ok_or_else(||bad("The presentation has no master."))?.range().end;edits.push((at..at,list));}}for e in root.descendants().filter(|n|n.has_tag_name((P,"ext"))&&n.children().any(|c|c.tag_name().name()=="sectionLst")){if let Some(p)=e.parent().filter(|p|p.children().filter(|c|c.is_element()).count()==1){edits.push((p.range(),String::new()));}else{edits.push((e.range(),String::new()));}}for n in ["custShowLst"]{if let Some(n)=kid(root,n){edits.push((n.range(),String::new()));}}}
    edits.sort_by_key(|e|(e.0.start,e.0.end));for (r,t) in edits.into_iter().rev(){o.replace_range(r,&t);}pack.put(&main,o);pack.set_rels(&main,&links.list);
    // Links between slides may lead to one that was deleted.
    for p in &done{let mut r=pack.rels(p);let n=r.len();let lost:Vec<String>=r.iter().filter(|r|r.is("slide")&&!r.outside&&!done.contains(&r.target)).map(|r|r.id.clone()).collect();if lost.is_empty(){continue;}r.retain(|r|!lost.contains(&r.id));debug_assert!(r.len()<n);let mut t=pack.text(p)?;for id in lost{while let Some(i)=t.find(&format!("\"{id}\"")){let Some(a)=t[..i].rfind("<a:hlink") else{break};let end=if t[a..].find("/>").unwrap_or(usize::MAX)<t[a..].find("</a:hlink").unwrap_or(usize::MAX){t[a..].find("/>").map(|v|a+v+2)}else{t[a..].find("</a:hlink").and_then(|v|t[a+v..].find('>').map(|w|a+v+w+1))};let Some(e)=end else{break};t.replace_range(a..e,"");}}pack.put(p,t);pack.set_rels(p,&r);}
    pack.sweep(&before);pack.bytes()
}
fn same(a:&Object,b:&Object)->bool{a.tag==b.tag&&geo(a)==geo(b)&&a.kind==b.kind&&a.alt==b.alt&&a.place.z==b.place.z}
fn write_notes(pack:&mut Pack,main:&str,slide:&str,words:&str)->io::Result<()>{
    let paras:String=words.split('\n').map(|l|format!(r#"<a:p><a:r><a:rPr lang="en-US" dirty="0"/><a:t>{}</a:t></a:r></a:p>"#,esc(l))).collect();
    if let Some(r)=pack.rels(slide).into_iter().find(|r|r.is("notesSlide")){let t=pack.text(&r.target)?;let new={let d=parse(&t)?;d.descendants().find(|n|n.tag_name().name()=="sp"&&ph_of(*n).is_some_and(|p|p.attribute("type")==Some("body"))).and_then(|n|kid(n,"txBody")).and_then(|b|{let l:Vec<_>=b.children().filter(|n|n.has_tag_name((A,"p"))).collect();Some(l.first()?.range().start..l.last()?.range().end)}).map(|r|format!("{}{paras}{}",&t[..r.start],&t[r.end..]))};if let Some(n)=new{pack.put(&r.target,n);return Ok(());}}
    let master=match pack.rels(main).into_iter().find(|r|r.is("notesMaster")){Some(r)=>r.target,None=>{
        let theme=pack.free("ppt/theme/theme",".xml");pack.typed(&theme,"application/vnd.openxmlformats-officedocument.theme+xml",theme_xml(&DESIGNS[0]));let m="ppt/notesMasters/notesMaster1.xml".to_owned();pack.typed(&m,&format!("{TYPE}notesMaster+xml"),notes_master());pack.set_rels(&m,&[Rel{id:"rId1".into(),kind:format!("{RELS}/theme"),target:theme,outside:false}]);
        let mut l=Links{part:main.into(),list:pack.rels(main)};let id=l.add("notesMaster",&m,false);pack.set_rels(main,&l.list);let t=pack.text(main)?;let at=t.find("</p:sldMasterIdLst>").map(|i|i+"</p:sldMasterIdLst>".len()).ok_or_else(||bad("The presentation has no master."))?;pack.put(main,format!(r#"{}<p:notesMasterIdLst><p:notesMasterId r:id="{id}"/></p:notesMasterIdLst>{}"#,&t[..at],&t[at..]));m}};
    let part=pack.free("ppt/notesSlides/notesSlide",".xml");pack.typed(&part,&format!("{TYPE}notesSlide+xml"),format!(r#"{HEAD}<p:notes {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="Slide Image Placeholder 1"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp><p:sp><p:nvSpPr><p:cNvPr id="3" name="Notes Placeholder 2"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>{paras}</p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"#));
    pack.set_rels(&part,&[Rel{id:"rId1".into(),kind:format!("{RELS}/notesMaster"),target:master,outside:false},Rel{id:"rId2".into(),kind:format!("{RELS}/slide"),target:slide.into(),outside:false}]);let mut l=Links{part:slide.into(),list:pack.rels(slide)};l.list.retain(|r|!r.is("notesSlide"));l.add("notesSlide",&part,false);pack.set_rels(slide,&l.list);Ok(())
}
#[cfg(test)]mod tests{use super::*;use crate::objects::Shape;use std::path::Path;
/// Parts of a package, with relationships in reading order.
fn parts(b:&[u8])->BTreeMap<String,Vec<u8>>{let p=Pack::open(b).unwrap();p.parts.iter().map(|(k,v)|(k.clone(),(**v).clone())).collect()}
fn list(d:&Deck)->Vec<(Arc<Slide>,Vec<Arc<Object>>)>{d.slides.iter().map(|(s,o)|(Arc::new(s.clone()),o.iter().cloned().map(Arc::new).collect())).collect()}
fn boxed(t:&str)->Object{let mut o=Object::new(4000,1200,Kind::Shape(Shape::named("roundRect")));o.shape_mut().unwrap().text.text=t.into();o.place=Place{wrap:crate::objects::FRONT,x:1000,y:1000,z:1<<40,..Place::default()};o}
#[test]fn a_new_deck_is_written_and_read_back(){
    for (n,d) in DESIGNS.iter().enumerate(){
        let pack=skeleton(d,19200,10800).unwrap();let all=layouts(&pack);assert!(all.len()>=5,"{}",all.len());let mut slides=vec![];
        for l in &all{let (s,o)=fresh(&pack,&l.0,19200,10800).unwrap();let mut o:Vec<Object>=o;for (i,q) in o.iter_mut().enumerate(){if let Some(s)=q.shape_mut(){s.text.text=format!("{} {i}\nsecond <line> & more",l.1);}}o.push(boxed("Added"));slides.push((Arc::new(s),o.into_iter().map(Arc::new).collect::<Vec<_>>()));}
        // Notes, a transition, effects, a chart, a hidden slide and a colour of its own.
        {let s=Arc::make_mut(&mut slides[0].0);s.notes="Say hello\nand smile".into();s.turn=2;s.auto=3500;}{let s=Arc::make_mut(&mut slides[1].0);s.hidden=true;s.own=Some(Back::Shade(0x112233,0x445566,90));}
        for (i,q) in slides[2].1.iter_mut().enumerate(){let q=Arc::make_mut(q);q.tag.turn=i as u16+1;q.tag.effect=(i%4) as u8+1;q.tag.with=i==1;}
        let mut c=Object::new(9000,5000,Kind::Chart(crate::charts::Chart::sample("col")));c.place=Place{wrap:crate::objects::FRONT,x:3000,y:3000,z:1<<41,..Place::default()};slides[3].1.push(Arc::new(c));
        let b=save(&pack,19200,10800,&slides).unwrap();if let Some(p)=std::env::var_os("OFFICE_PDUMP"){std::fs::write(Path::new(&p).join(format!("new-{n}.b.pptx")),&b).unwrap();}
        let back=open(&b).unwrap();assert_eq!((back.width,back.height,back.slides.len(),back.kept),(19200,10800,slides.len(),0));
        for (i,((s,o),(t,p))) in slides.iter().zip(&back.slides).enumerate(){assert_eq!((&s.notes,s.turn,s.auto,s.hidden,s.own),(&t.notes,t.turn,t.auto,t.hidden,t.own),"slide {i} of {}",d.name);assert_eq!(o.len(),p.len());let mut o=o.clone();o.sort_by_key(|o|o.place.z);
            for (a,b) in o.iter().zip(p){assert_eq!((a.place.x,a.place.y,a.w,a.h),(b.place.x,b.place.y,b.w,b.h));assert_eq!((a.tag.turn,a.tag.effect,a.tag.with,&a.tag.ph),(b.tag.turn,b.tag.effect,b.tag.with,&b.tag.ph),"slide {i}");if let (Some(x),Some(y))=(a.shape(),b.shape()){assert_eq!(x.text.text,y.text.text);assert_eq!((x.text.size,x.text.color,&x.text.font),(y.text.size,y.text.color,&y.text.font),"{} slide {i} {}",d.name,a.tag.ph);}else if let (Kind::Chart(x),Kind::Chart(y))=(&a.kind,&b.kind){assert_eq!((&x.kind,&x.title,&x.cats),(&y.kind,&y.title,&y.cats));assert!(x.series.iter().zip(&y.series).all(|(p,q)|p.name==q.name&&p.vals==q.vals));}else{panic!("another kind of object");}}}
        assert_eq!(parts(&b),parts(&save(&back.pack,19200,10800,&list(&back)).unwrap()),"saving again changes nothing");
    }
}
/// Real files: nothing may change that was not touched, and edits must come back.
#[test]fn real_files_survive(){
    let Some(dir)=std::env::var_os("OFFICE_PPTX") else{return};let num=|n:&str,d:usize|std::env::var(n).ok().and_then(|v|v.parse().ok()).unwrap_or(d);let (shard,shards)=(num("OFFICE_SHARD",0),num("OFFICE_SHARDS",1));let dump=std::env::var_os("OFFICE_PDUMP");
    let mut files:Vec<_>=std::fs::read_dir(dir).unwrap().flatten().map(|e|e.path()).collect();files.sort();let (mut good,mut refused,mut bad)=(0,0,0);
    for f in files.iter().skip(shard).step_by(shards){let name=f.file_stem().unwrap().to_string_lossy().into_owned();let b=std::fs::read(f).unwrap();let d=match open(&b){Ok(d)=>d,Err(e)=>{println!("REFUSED {name}: {e}");refused+=1;continue;}};
        let r=std::panic::catch_unwind(||->Result<(),String>{
            if d.slides.is_empty(){return Ok(());}let same=save(&d.pack,d.width,d.height,&list(&d)).map_err(|e|format!("save: {e}"))?;let (a,c)=(parts(&b),parts(&same));for (k,v) in &a{match c.get(k){None=>return Err(format!("lost {k}")),Some(w) if w!=v&&!k.ends_with(".rels")=>return Err(format!("changed {k}")),_=>{}}}
            // Edit: other words, another place, a new shape, a copy of a slide, and a slide less.
            let mut l=list(&d);let mut word=None;'find:for (i,s) in l.iter_mut().enumerate(){for (j,o) in s.1.iter_mut().enumerate(){if !o.tag.kept&&o.shape().is_some_and(|s|!s.text.text.trim().is_empty()){let o=Arc::make_mut(o);o.shape_mut().unwrap().text.raw.clear();let t=&mut o.shape_mut().unwrap().text;t.text="Edited <here> & now".into();t.spans.clear();t.paras.clear();word=Some((i,j));break 'find;}}}
            if let Some(o)=l[0].1.first_mut(){let o=Arc::make_mut(o);o.place.x+=300;o.w+=150;}l[0].1.push(Arc::new(boxed("New")));let copy=l[0].clone();l.insert(1,copy);let n=l.len();if n>3{l.remove(n-1);}
            let out=save(&d.pack,d.width,d.height,&l).map_err(|e|format!("save edited: {e}"))?;if let Some(p)=&dump{let ending=f.extension().unwrap().to_string_lossy();std::fs::write(Path::new(p).join(format!("{name}.a.{ending}")),&b).unwrap();std::fs::write(Path::new(p).join(format!("{name}.b.{ending}")),&out).unwrap();}
            let back=open(&out).map_err(|e|format!("reopen: {e}"))?;if back.slides.len()!=l.len(){return Err(format!("{} slides instead of {}",back.slides.len(),l.len()));}
            for (i,(x,y)) in l.iter().zip(&back.slides).enumerate(){if x.1.len()!=y.1.len(){return Err(format!("slide {i}: {} objects instead of {}",y.1.len(),x.1.len()));}let mut o=x.1.clone();o.sort_by_key(|o|o.place.z);for (a,b) in o.iter().zip(&y.1){let g=|o:&Object|[o.place.x,o.place.y,o.w,o.h];if g(a).iter().zip(g(b)).any(|(p,q)|(p-q).abs()>1){return Err(format!("slide {i}: place {:?} became {:?}",g(a),g(b)));}if let (Some(s),Some(t))=(a.shape(),b.shape()){if s.text.text!=t.text.text{return Err(format!("slide {i}: words {:?} became {:?}",s.text.text,t.text.text));}}}if x.0.notes!=y.0.notes{return Err(format!("slide {i}: notes"));}}
            let _=word;Ok(())});
        match r{Ok(Ok(()))=>good+=1,Ok(Err(e))=>{println!("BAD {name}: {e}");bad+=1;},Err(_)=>{println!("BAD {name}: panic");bad+=1;}}
    }
    println!("SUMMARY preserved {good} refused {refused} failed {bad}");assert_eq!(bad,0);
}
}
