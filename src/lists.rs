//! Lists with several levels: what stands in front of a paragraph, tab stops, and the lines
//! and ground of paragraphs, as the file format describes them.
use super::{esc,ListKind,Paragraph,Document,W};
use roxmltree::Node;
use std::{collections::HashMap,sync::{Arc,OnceLock,atomic::{AtomicI32,Ordering}}};
/// A place where a tab ends. `kind`: left, centre, right, decimal. `lead`: nothing, dots, dashes, a line.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]pub struct Tab{pub at:i32,pub kind:u8,pub lead:u8}
/// Ground and lines of a paragraph. `edges`: above 1, left 2, below 4, right 8. `width` in eighths of a point.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]pub struct Band{pub fill:Option<u32>,pub edges:u8,pub color:u32,pub width:u8}
/// One level of a list. `text` holds `%1` for the number of the first level. `after`: a tab, a space, nothing.
#[derive(Clone,Debug,PartialEq,Eq,Default)]pub struct Level{pub format:u8,pub text:String,pub start:i32,pub left:i32,pub first:i32,/// Number ends at its place instead of beginning there.
    pub right:bool,pub after:u8}
/// Lists with the same `chain` count on; `again` begins anew when the list is first used.
#[derive(Clone,Debug,PartialEq,Eq,Default)]pub struct ListDef{pub id:i32,pub chain:i32,pub again:Vec<Option<i32>>,pub levels:Vec<Level>}
const FORMATS:[&str;9]=["bullet","decimal","lowerLetter","upperLetter","lowerRoman","upperRoman","decimalZero","none","ordinal"];
const MARK:&str="OfficeList";
fn w<'a>(n:Node<'a,'_>)->Option<&'a str>{(n.tag_name().namespace()==Some(W)).then(||n.tag_name().name())}
fn child<'a,'i>(n:Node<'a,'i>,t:&str)->Option<Node<'a,'i>>{n.children().find(|c|c.has_tag_name((W,t)))}
fn val<'a>(n:Node<'a,'_>,t:&str)->Option<&'a str>{child(n,t)?.attribute((W,"val"))}
fn num(n:Node,t:&str)->Option<i32>{val(n,t)?.parse().ok()}
/// Signs of the old symbol fonts as ordinary letters.
fn plain(s:&str)->String{s.chars().map(|c|match c as u32{0xf0b7|0xb7|0xf06c|0xf09f=>'\u{2022}',0xf0a7|0xf06e|0xf0a8=>'\u{25aa}',0xf0d8|0xf0d6=>'\u{27a2}',0xf0fc=>'\u{2713}',0xf076=>'\u{2756}',0xf0e0|0xf0e8=>'\u{2192}',0xf0a1|0xf06f|0xf0a3=>'\u{25a1}',0xf02d=>'\u{2013}',0xf000..=0xf0ff=>'\u{2022}',_=>c}).collect()}
/// The lists that the editor makes itself: bullets or numbers.
pub fn defaults(kind:ListKind)->&'static Arc<ListDef>{
    static ALL:OnceLock<[Arc<ListDef>;2]>=OnceLock::new();
    let all=ALL.get_or_init(||[0,1].map(|k|Arc::new(ListDef{levels:(0..9).map(|i|Level{format:if k==0{0}else{[1,2,4][i%3]},text:if k==0{["\u{2022}","\u{25e6}","\u{25aa}"][i%3].into()}else{format!("%{}.",i+1)},start:1,left:720*(i as i32+1),first:-360,right:false,after:0}).collect(),..ListDef::default()})));
    &all[(kind!=ListKind::Bullet) as usize]
}
/// Lists that can be chosen. Each use is a list of its own.
pub const CHOICES:[&str;8]=["1.  a.  i.","1  1.1  1.1.1","1)  a)  i)","I.  A.  1.","Article 1  1.1  (a)","\u{2022}  \u{25e6}  \u{25aa}","\u{2013}  \u{2013}  \u{2013}","\u{2713}  \u{27a2}  \u{25aa}"];
pub fn choice(n:usize)->ListDef{
    static NEXT:AtomicI32=AtomicI32::new(-1);let id=NEXT.fetch_sub(1,Ordering::Relaxed);
    let level=|i:usize|{let (format,text)=match n{0=>([1,2,4][i%3],format!("%{}.",i+1)),1=>(1,(1..=i+1).map(|k|format!("%{k}")).collect::<Vec<_>>().join(".")),2=>([1,2,4][i%3],format!("%{})",i+1)),3=>([5,3,1][i%3],format!("%{}.",i+1)),4=>match i{0=>(1,"Article %1.".into()),1=>(1,"%1.%2".into()),_=>([2,4,1][i%3],format!("(%{})",i+1))},5=>(0,["\u{2022}","\u{25e6}","\u{25aa}"][i%3].into()),6=>(0,"\u{2013}".into()),_=>(0,["\u{2713}","\u{27a2}","\u{25aa}"][i%3].into())};
        let (left,first)=if n==1{(360+[0,432,936,1440,1944,2448,2952,3456,4032][i],-[360,432,504,648,792,936,1080,1224,1440][i])}else if n==4{([1134,1134,1701][i.min(2)]+(i as i32-2).max(0)*567,if i<2{-1134}else{-567})}else{(720*(i as i32+1),-360)};Level{format,text,start:1,left,first,right:false,after:0}};
    ListDef{id,chain:id,again:vec![],levels:(0..9).map(level).collect()}
}
/// All lists of a document by their number.
pub fn read(root:Node)->HashMap<String,Arc<ListDef>>{
    let mut shapes:HashMap<&str,(i32,bool,Vec<Level>)>=HashMap::new();let mut out=HashMap::new();
    let level=|n:Node|{let s=val(n,"numFmt").or_else(||n.descendants().find(|c|w(*c)==Some("numFmt")).and_then(|c|c.attribute((W,"val")))).unwrap_or("decimal");let format=FORMATS.iter().position(|f|*f==s).unwrap_or(1) as u8;let mut text=val(n,"lvlText").unwrap_or("").to_owned();if format==0{text=plain(&text);if text.trim()=="o"{text="\u{25e6}".into();}}
        let ind=child(n,"pPr").and_then(|p|child(p,"ind"));let get=|k:&str|ind.and_then(|i|i.attribute((W,k))).and_then(|v|v.parse::<i32>().ok());let left=get("left").or_else(||get("start")).unwrap_or(0).clamp(0,14400);let first=get("hanging").map(|v|-v).or_else(||get("firstLine")).unwrap_or(0).clamp(-5760,5760);
        Level{format,text,start:num(n,"start").unwrap_or(1).clamp(0,100_000),left,first,right:matches!(val(n,"lvlJc"),Some("right"|"end")),after:match val(n,"suff"){Some("space")=>1,Some("nothing")=>2,_=>0}}};
    let place=|n:Node|n.attribute((W,"ilvl")).and_then(|v|v.parse::<usize>().ok()).filter(|v|*v<9);
    for a in root.children().filter(|n|w(*n)==Some("abstractNum")).take(4096){let Some(id)=a.attribute((W,"abstractNumId")) else{continue};let mut v=vec![Level{format:7,..Level::default()};9];for l in a.children().filter(|n|w(*n)==Some("lvl")){if let Some(i)=place(l){v[i]=level(l);}}
        shapes.insert(id,(shapes.len() as i32,val(a,"name")==Some(MARK),v));}
    for n in root.children().filter(|n|w(*n)==Some("num")).take(4096){
        let (Some(id),Some((chain,own,levels)))=(n.attribute((W,"numId")),val(n,"abstractNumId").and_then(|a|shapes.get(a))) else{continue};let mut d=ListDef{id:id.parse().unwrap_or(0),chain:*chain,again:vec![],levels:levels.clone()};
        for o in n.children().filter(|c|w(*c)==Some("lvlOverride")){let Some(i)=place(o) else{continue};if let Some(l)=child(o,"lvl"){d.levels[i]=level(l);}if let Some(s)=num(o,"startOverride"){d.again.resize(9,None);d.again[i]=Some(s.clamp(0,100_000));}}
        out.insert(id.to_owned(),if *own{let k=if levels[0].format==0{ListKind::Bullet}else{ListKind::Decimal};let e=defaults(k);if e.levels==d.levels{e.clone()}else{Arc::new(d)}}else{Arc::new(d)});
    }
    out
}
/// Lists of the editor's own kind are not named in a paragraph.
pub fn own(d:&Arc<ListDef>)->bool{[ListKind::Bullet,ListKind::Decimal].iter().any(|k|Arc::ptr_eq(d,defaults(*k)))}
impl Level{pub fn kind(&self)->ListKind{if self.format==0{ListKind::Bullet}else if self.format==7&&!self.text.contains('%')&&self.text.trim().is_empty()||self.text.is_empty(){ListKind::None}else{ListKind::Decimal}}}
impl Paragraph{
    /// Distance of the text from the margin, and of its first line from the other lines.
    pub fn indent(&self)->(i32,i32){let s=self.spacing;if self.list!=ListKind::None&&self.num.is_none()&&s.left==0&&s.first==0{(720*(self.level as i32+1),-360)}else{(s.left,s.first)}}
    pub fn list_level(&self)->Option<&Level>{if self.list==ListKind::None{return None;}self.num.as_ref().unwrap_or_else(||defaults(self.list)).levels.get(self.level as usize)}
    /// Another level of the same list, with its indent.
    pub fn set_level(&mut self,to:u8){if self.list==ListKind::None{return;}let mut to=to.min(8);// Lists often describe only their first levels.
        if let Some(d)=&self.num{while to>0&&d.levels.get(to as usize).is_none_or(|l|l.kind()==ListKind::None){to-=1;}}if to==self.level{return;}let own=self.indent();let was=self.list_level().map(|l|(l.left,l.first));self.level=to;let Some(l)=self.list_level().cloned() else{return};
        if self.num.is_none(){let by=if was==Some(own){(0,0)}else{((own.0+l.left-was.map_or(0,|v|v.0)).clamp(0,14400),own.1)};(self.spacing.left,self.spacing.first)=by;}else{(self.spacing.left,self.spacing.first)=(l.left,l.first);}if l.kind()!=ListKind::None{self.list=l.kind();}}
}
fn roman(mut n:i32)->String{let mut s=String::new();for (v,t) in [(1000,"m"),(900,"cm"),(500,"d"),(400,"cd"),(100,"c"),(90,"xc"),(50,"l"),(40,"xl"),(10,"x"),(9,"ix"),(5,"v"),(4,"iv"),(1,"i")]{while n>=v&&s.len()<60{s+=t;n-=v;}}s}
pub fn number(format:u8,n:i32)->String{match format{2|3=>{if n<1{return "0".into();}let k=((n-1)%26) as u8;let s:String=std::iter::repeat_n((b'a'+k) as char,((n-1)/26+1).min(20) as usize).collect();if format==3{s.to_uppercase()}else{s}}4=>roman(n),5=>roman(n).to_uppercase(),6=>format!("{n:02}"),7=>String::new(),8=>format!("{n}{}",match (n%100,n%10){(11..=13,_)=>"th",(_,1)=>"st",(_,2)=>"nd",(_,3)=>"rd",_=>"th"}),_=>n.to_string()}}
/// Counts the lists of a document from its beginning. None in between ends the lists of the editor's own kind.
#[derive(Default)]pub struct Counter{at:HashMap<i32,[Option<i32>;9]>,seen:std::collections::HashSet<i32>,own:[Option<i32>;9]}
impl Counter{
    pub fn next(&mut self,p:Option<&Paragraph>)->Option<String>{
        let Some(p)=p.filter(|p|p.list!=ListKind::None) else{self.own=[None;9];return None};let d=p.num.as_ref().unwrap_or_else(||defaults(p.list));let i=(p.level as usize).min(8);let l=d.levels.get(i)?;
        let had=match &p.num{Some(d)=>{let had=self.at.entry(d.chain).or_default();if self.seen.insert(d.id){for (k,a) in d.again.iter().enumerate(){if let Some(a)=a&&k<9{had[k]=Some(a-1);}}}had}None=>{if p.list==ListKind::Bullet&&i==0{self.own=[None;9];}&mut self.own}};
        let start=|k:usize|d.again.get(k).copied().flatten().filter(|_|d.levels[k].format!=0).unwrap_or(d.levels[k].start);
        if l.format==0{for v in had.iter_mut().skip(i+1){*v=None;}return Some(l.text.clone());}
        had[i]=Some(had[i].map_or(start(i),|v|v+1));for v in had.iter_mut().skip(i+1){*v=None;}
        let mut out=String::new();let mut c=l.text.chars().peekable();while let Some(q)=c.next(){if q=='%'&&let Some(k)=c.peek().and_then(|v|v.to_digit(10)).filter(|v|*v>0){c.next();let k=k as usize-1;if d.levels[k].format!=0{out+=&number(d.levels[k].format,*had[k].get_or_insert(start(k)));}}else{out.push(q);}}
        Some(out)
    }
}
/// Every paragraph in the order of the text; None where a cell or table ends.
/// The documents of tables inside cells; they stay where they are for as long as the program runs.
fn nested(d:&Document)->Vec<Arc<Document>>{use crate::docx::preserve::nest;let mut v=vec![];for p in every(d).into_iter().flatten(){for g in p.runs.iter().filter_map(|r|nest::grid(r.style.image.as_ref()?)){if let Some(d)=nest::doc(g.doc){v.extend(nested(&d));v.push(d);}}}v}
pub fn every(d:&Document)->Vec<Option<&Paragraph>>{let mut v=vec![];for i in 0..=d.paragraphs.len(){for t in d.tables.iter().filter(|t|t.at==i){v.push(None);for c in t.rows.iter().flat_map(|r|&r.cells){v.extend(c.paragraphs.iter().map(Some));v.push(None);}}v.extend(d.paragraphs.get(i).map(Some));}v}
/// The lists that a document needs in its file: for each paragraph the number of its list.
#[derive(Default)]pub struct Plan{pub defs:Vec<(Arc<ListDef>,bool)>,pub of:HashMap<usize,usize>}
/// `bool`: this list counts from its beginning although it looks like another one.
pub fn plan(d:&Document)->Plan{
    let mut p=Plan::default();let mut bullets=None;let mut numbers=None;let mut first=true;
    let inner=nested(d);for q in every(d).into_iter().chain(inner.iter().flat_map(|d|std::iter::once(None).chain(every(d)))){let Some(q)=q.filter(|q|q.list!=ListKind::None) else{numbers=None;continue};if q.num.is_none()&&q.list==ListKind::Bullet&&q.level==0{numbers=None;}
        let k=match &q.num{Some(n)=>match p.defs.iter().position(|d|d.0==*n){Some(k)=>k,None=>{p.defs.push((n.clone(),false));p.defs.len()-1}},
            None=>{let slot=if q.list==ListKind::Bullet{&mut bullets}else{&mut numbers};*slot.get_or_insert_with(||{p.defs.push((defaults(q.list).clone(),q.list!=ListKind::Bullet&&!std::mem::take(&mut first)));p.defs.len()-1})}};
        p.of.insert(q as *const _ as usize,k);}
    p
}
/// Markup of the shape of a list.
pub fn shape_xml(d:&Arc<ListDef>,id:usize)->String{
    let name=if own(d){format!(r#"<w:name w:val="{MARK}"/>"#)}else{String::new()};
    format!(r#"<w:abstractNum w:abstractNumId="{id}"><w:multiLevelType w:val="multilevel"/>{name}{}</w:abstractNum>"#,d.levels.iter().enumerate().map(|(i,l)|format!(r#"<w:lvl w:ilvl="{i}"><w:start w:val="{}"/><w:numFmt w:val="{}"/>{}<w:lvlText w:val="{}"/><w:lvlJc w:val="{}"/><w:pPr><w:ind w:left="{}" {}="{}"/></w:pPr></w:lvl>"#,l.start,FORMATS[l.format.min(8) as usize],match l.after{1=>r#"<w:suff w:val="space"/>"#,2=>r#"<w:suff w:val="nothing"/>"#,_=>""},esc(&l.text),if l.right{"right"}else{"left"},l.left,if l.first<0{"w:hanging"}else{"w:firstLine"},l.first.abs())).collect::<String>())
}
pub fn num_xml(d:&ListDef,id:usize,shape:usize,again:bool)->String{let over:String=(0..9).filter_map(|i|d.again.get(i).copied().flatten().or((again&&i==0).then_some(d.levels[0].start)).map(|s|format!(r#"<w:lvlOverride w:ilvl="{i}"><w:startOverride w:val="{s}"/></w:lvlOverride>"#))).collect();format!(r#"<w:num w:numId="{id}"><w:abstractNumId w:val="{shape}"/>{over}</w:num>"#)}
/// The whole part for a new file. Lists that count on share their shape.
pub fn part(p:&Plan)->String{
    let mut shapes:Vec<&Arc<ListDef>>=vec![];let mut nums=String::new();
    for (i,(d,again)) in p.defs.iter().enumerate(){let k=shapes.iter().position(|s|own(s)&&Arc::ptr_eq(s,d)||!own(s)&&!own(d)&&s.chain==d.chain&&s.levels==d.levels).unwrap_or_else(||{shapes.push(d);shapes.len()-1});nums+=&num_xml(d,i+1,k,*again);}
    format!(r#"<w:numbering xmlns:w="{W}">{}{nums}</w:numbering>"#,shapes.iter().enumerate().map(|(i,d)|shape_xml(d,i)).collect::<String>())
}
// ---- tab stops, lines and ground
const KINDS:[&str;4]=["left","center","right","decimal"];const LEADS:[&str;4]=["none","dot","hyphen","underscore"];
/// Take over what a style or a paragraph says about them.
pub fn look(tabs:&mut Vec<Tab>,band:&mut Band,pr:Node){
    if let Some(t)=child(pr,"tabs"){for n in t.children().filter(|n|w(*n)==Some("tab")){let Some(at)=n.attribute((W,"pos")).and_then(|v|v.parse::<f64>().ok()).map(|v|v as i32) else{continue};let v=n.attribute((W,"val")).unwrap_or("left");tabs.retain(|t|t.at!=at);
        if v=="clear"||v=="bar"||tabs.len()>=60||!(-5760..=31680).contains(&at){continue;}let kind=match v{"center"=>1,"right"|"end"=>2,"decimal"=>3,_=>0};tabs.push(Tab{at,kind,lead:match n.attribute((W,"leader")){Some("dot"|"middleDot")=>1,Some("hyphen")=>2,Some("underscore"|"heavy")=>3,_=>0}});}tabs.sort_by_key(|t|t.at);}
    if let Some(s)=child(pr,"shd"){band.fill=s.attribute((W,"fill")).and_then(|v|u32::from_str_radix(v,16).ok()).filter(|v|*v<=0xffffff);}
    if let Some(b)=child(pr,"pBdr"){for (bit,names) in [(1,["top","top"]),(2,["left","start"]),(4,["bottom","bottom"]),(8,["right","end"])]{if let Some(n)=names.iter().find_map(|t|child(b,t)){if matches!(n.attribute((W,"val")),None|Some("nil"|"none")){band.edges&=!bit;}else{band.edges|=bit;band.color=n.attribute((W,"color")).and_then(|v|u32::from_str_radix(v,16).ok()).unwrap_or(0)&0xffffff;band.width=n.attribute((W,"sz")).and_then(|v|v.parse::<f64>().ok()).unwrap_or(4.0).clamp(2.0,96.0) as u8;}}}if band.edges==0{band.color=0;band.width=0;}}
}
/// `gone`: stops of before that have to be taken away.
pub fn tabs_xml(tabs:&[Tab],gone:&[Tab])->String{let mut v:Vec<(i32,String)>=gone.iter().filter(|g|!tabs.iter().any(|t|t.at==g.at)).map(|g|(g.at,format!(r#"<w:tab w:val="clear" w:pos="{}"/>"#,g.at))).collect();v.extend(tabs.iter().map(|t|(t.at,format!(r#"<w:tab w:val="{}"{} w:pos="{}"/>"#,KINDS[t.kind.min(3) as usize],if t.lead>0{format!(r#" w:leader="{}""#,LEADS[t.lead.min(3) as usize])}else{String::new()},t.at))));if v.is_empty(){return String::new();}v.sort_by_key(|t|t.0);format!("<w:tabs>{}</w:tabs>",v.into_iter().map(|t|t.1).collect::<String>())}
/// `all`: say also which sides have no line.
pub fn border_xml(b:&Band,all:bool)->String{let s:String=[("top",1),("left",2),("bottom",4),("right",8)].iter().filter_map(|(n,bit)|if b.edges&bit!=0{Some(format!(r#"<w:{n} w:val="single" w:sz="{}" w:space="{}" w:color="{:06X}"/>"#,b.width.max(2),if bit&5!=0{1}else{4},b.color))}else if all{Some(format!(r#"<w:{n} w:val="nil"/>"#))}else{None}).collect();if s.is_empty(){s}else{format!("<w:pBdr>{s}</w:pBdr>")}}
pub fn fill_xml(b:&Band,all:bool)->String{match b.fill{Some(c)=>format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{c:06X}"/>"#),None if all=>r#"<w:shd w:val="clear" w:color="auto" w:fill="auto"/>"#.into(),None=>String::new()}}
