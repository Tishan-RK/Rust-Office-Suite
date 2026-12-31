//! Tables inside the cells of other tables. In the text each of them is one object with a small
//! document of its own; in the file it is wrapped like a drawing for reading, and unwrapped on saving.
use super::*;
use crate::{docx::{PageSetup,Table},objects::{Kind as Shown,Object},text_control::with_shaper,text_lines::Shaper,text_pages::{self,Cache,Page,Section},text_paint::{self,Look},text_store::Store};
use serde::{Deserialize,Serialize};
use std::{cell::RefCell,rc::Rc,sync::{Arc,Mutex,OnceLock}};
/// `doc` is what it shows; `raw` the markup in the file that it came from, or 0.
#[derive(Clone,Copy,Serialize,Deserialize)]pub struct Grid{pub doc:u64,pub raw:u64}
impl PartialEq for Grid{fn eq(&self,o:&Self)->bool{self.doc==o.doc}}
impl std::fmt::Debug for Grid{fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{write!(f,"Grid({:x})",self.doc)}}
/// Markup of a document around one table, and what it shows. `None`: it cannot be shown.
type Source=Arc<(String,Option<Arc<Document>>)>;
#[derive(Default)]struct Kept{docs:HashMap<u64,Arc<Document>>,raws:HashMap<u64,Source>}
fn kept()->std::sync::MutexGuard<'static,Kept>{static S:OnceLock<Mutex<Kept>>=OnceLock::new();S.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner())}
struct Hash(u64);impl std::fmt::Write for Hash{fn write_str(&mut self,s:&str)->std::fmt::Result{for b in s.bytes(){self.0=(self.0^b as u64).wrapping_mul(0x100000001b3);}Ok(())}}
fn hash(f:std::fmt::Arguments)->u64{let mut h=Hash(0xcbf29ce484222325);let _=std::fmt::Write::write_fmt(&mut h,f);h.0.max(1)}
pub fn keep(d:&Document)->u64{let id=hash(format_args!("{d:?}"));kept().docs.entry(id).or_insert_with(||Arc::new(d.clone()));id}
pub fn doc(id:u64)->Option<Arc<Document>>{kept().docs.get(&id).cloned()}
fn source(id:u64)->Option<Source>{kept().raws.get(&id).cloned()}
pub fn grid(i:&Image)->Option<Grid>{match i.object.as_deref()?.kind{Shown::Grid(g)=>Some(g),_=>None}}
/// A new table for a cell of this width.
pub fn blank(rows:u8,cols:u8,width:i32)->Document{let one=(width/cols.max(1) as i32).max(240);let q=Paragraph{spacing:super::super::Spacing{before:0,after:0,line:240,left:0,right:0,first:0},..Paragraph::default()};let cell=super::super::Cell{width:one,look:Default::default(),paragraphs:vec![q.clone()]};
    let mut d=Document::from_text("");d.paragraphs=vec![q];d.tables=vec![Table{at:0,rows:vec![Row{head:false,cells:vec![cell;cols as usize]};rows as usize]}];d}

// ---- on the page
pub struct Lay{pub s:Store,pub page:Page,/// Corner of the table on its own paper, and its size.
    pub at:(f32,f32),pub w:i32,pub h:i32}
thread_local!{static LAYS:RefCell<HashMap<u64,Rc<Lay>>>=RefCell::default();}
const EDGE:i32=400;
fn lay(id:u64,f:&mut Shaper)->Option<Rc<Lay>>{if let Some(l)=LAYS.with(|c|c.borrow().get(&id).cloned()){return Some(l);}let d=doc(id)?;let s=Store::load(&d);
    let wide=d.tables.iter().flat_map(|t|&t.rows).map(|r|r.cells.iter().map(|c|c.width).sum::<i32>()).max().unwrap_or(0).max(1000);let setup=PageSetup{width:wide+2*EDGE,height:60000,left:EDGE,right:EDGE,top:EDGE,bottom:0,..PageSetup::default()};
    let page=text_pages::layout(&s,&[Section{end:usize::MAX,setup,..Default::default()}],f,&mut Cache::default()).pages.into_iter().next()?;let end=s.para_at(s.len());let empty=end.is_empty();
    let mut b=(f32::MAX,f32::MAX,0.0f32,0.0f32);let mut add=|v:[f32;4]|b=(b.0.min(v[0]),b.1.min(v[1]),b.2.max(v[2]),b.3.max(v[3]));for v in &page.boxes{add(v.at);}for l in &page.lines{if !(empty&&l.para==end.start){add([l.span.0,l.top,l.span.1,l.bottom]);}}
    if b.0==f32::MAX{b=(EDGE as f32,EDGE as f32,EDGE as f32+300.0,EDGE as f32+300.0);}let l=Rc::new(Lay{s,page,at:(b.0,b.1),w:(b.2-b.0).ceil() as i32+15,h:(b.3-b.1).ceil() as i32+15});
    LAYS.with(|c|{let mut c=c.borrow_mut();if c.len()>500{c.clear();}c.insert(id,l.clone());});Some(l)}
pub fn object(doc:u64,raw:u64)->Option<Object>{let l=with_shaper(|f|lay(doc,f))?;Some(Object::new(l.w,l.h,Shown::Grid(Grid{doc,raw})))}
/// Where the table begins on its own paper, from the margins.
pub fn shift(doc:u64)->(f32,f32){with_shaper(|f|lay(doc,f)).map_or((0.0,0.0),|l|(l.at.0-EDGE as f32,l.at.1-EDGE as f32))}
pub unsafe fn draw(dc:windows_sys::Win32::Graphics::Gdi::HDC,g:Grid,f:&mut Shaper,x:f32,y:f32,k:f32,look:&Look){if let Some(l)=lay(g.doc,f){unsafe{text_paint::page(dc,&l.s,f,&l.page,x-l.at.0*k,y-l.at.1*k,k,&Look{fine:look.fine,..Look::default()});}}}

/// As a picture, for places that cannot hold a table in a cell.
pub fn pixels(g:Grid,k:f32)->Option<crate::objects::Pixels>{with_shaper(|f|{let l=lay(g.doc,f)?;let mut p=l.page.clone();p.setup.width=l.w+2*l.at.0 as i32;p.setup.height=l.h+2*l.at.1 as i32;let k=k.min(3000.0/p.setup.width as f32).min(3000.0/p.setup.height as f32);let (w,h,mut data)=text_paint::picture(&l.s,f,&p,k,&Look::default());for q in data.chunks_exact_mut(4){q[3]=255;}Some(crate::objects::Pixels{w,h,data})})}

// ---- in the file
/// Text of the paragraphs of a cell as a file holds them: a table stands alone, and never comes last.
pub(super) fn apart(list:&[Paragraph])->Vec<String>{let mut v=vec![];for p in list{if !p.runs.iter().any(|r|r.style.image.as_ref().is_some_and(|i|grid(i).is_some())){v.push(super::shown(p));continue;}
    let mut now=String::new();for r in &p.runs{if r.style.image.as_ref().is_some_and(|i|grid(i).is_some()){if !now.is_empty(){v.push(std::mem::take(&mut now));}v.extend(r.text.chars().map(String::from));}else{now+=&r.text;}}if !now.is_empty(){v.push(now);}else if std::ptr::eq(p,&list[list.len()-1]){v.push(String::new());}}v}
const MARK:&str="w:nested=\"";
fn is(n:Node)->bool{w(n)==Some("drawing")&&n.attribute((W,"nested")).is_some()}
/// The number in a wrapped table: `x` for one that stays a label.
pub(super) fn shown(n:Node)->Option<bool>{(w(n)==Some("drawing")).then(||n.attribute((W,"nested"))).flatten().map(|v|v!="x")}
pub fn read(n:Node)->Option<Object>{let (d,r)=n.attribute((W,"nested"))?.split_once('-')?;object(d.parse().ok()?,r.parse().ok()?)}
/// Everything below a table except what belongs to wrapped tables.
pub(super) fn own<'a,'i>(t:Node<'a,'i>)->Vec<Node<'a,'i>>{let mut v=vec![];let mut todo:Vec<Node>=t.children().collect();while let Some(n)=todo.pop(){if !n.is_element()||w(n)==Some("tbl")&&rows(n).is_empty()&&child(n,"tr").is_some(){continue;}v.push(n);if !is(n){todo.extend(n.children());}}v}
/// A table in a cell that can be shown by itself: not in a box, not too long for one page.
fn inner(t:Node)->bool{
    if w(t)!=Some("tbl")||rows(t).is_empty()||rows(t).len()>40{return false;}let mut p=t.parent();while let Some(n)=p&&matches!(w(n),Some("sdt"|"sdtContent"|"customXml"|"ins")){p=n.parent();}
    p.is_some_and(|n|w(n)==Some("tc"))&&t.ancestors().filter(|a|w(*a)==Some("tc")).count()==1&&t.ancestors().skip(1).all(|a|matches!(w(a),Some("tbl"|"tr"|"tc"|"sdt"|"sdtContent"|"customXml"|"ins"|"body"|"document"))||a.is_root())&&t.descendants().filter_map(|n|n.text()).map(str::len).sum::<usize>()<8000
}
pub(super) fn wrap(xml:&str,mut name:impl FnMut(&str)->String)->io::Result<String>{
    if xml.matches("<w:tbl>").count()+xml.matches("<w:tbl ").count()<2{return Ok(xml.into());}let d=roxmltree::Document::parse(xml).map_err(invalid)?;let root=d.root_element();if root.lookup_prefix(W)!=Some("w"){return Ok(xml.into());}
    let head=&xml[root.range().start..root.first_child().map_or(root.range().start,|c|c.range().start)];let mut edits=vec![];
    for t in root.descendants().filter(|n|inner(*n)){let own=&xml[t.range()];let raw=format!(r#"{head}<w:body>{own}<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:p></w:body></{}>"#,"w:document");
        let p=child(t,"tblPr");let val=|n:&str,a:&str|p.and_then(|p|child(p,n)).and_then(|n|n.attribute((W,a)));let left=val("tblInd","w").and_then(|v|v.parse::<i32>().ok()).unwrap_or(0).clamp(0,14400);let jc=val("jc","val").filter(|v|matches!(*v,"center"|"right"|"end")).map_or(String::new(),|v|format!(r#"<w:jc w:val="{v}"/>"#));
        edits.push((t.range(),format!(r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:ind w:left="{left}" w:right="0" w:firstLine="0"/>{jc}</w:pPr><w:r><w:drawing {MARK}{}">{own}</w:drawing></w:r></w:p>"#,name(&raw))));}
    Ok(if edits.is_empty(){xml.into()}else{apply(xml,edits)})
}
/// For reading: each table is opened as a document. Also gives the number of things in them that only have a label.
pub(super) fn opened(xml:&str,open:&dyn Fn(&str)->io::Result<(Document,usize)>)->io::Result<(String,usize)>{
    let mut labels=0;let x=wrap(xml,|raw|{let id=hash(format_args!("{raw}"));let d=open(raw).ok().filter(|v|!v.0.tables.is_empty()).map(|(d,n)|{labels+=n;d});let name=d.as_ref().map_or("x".into(),|d|format!("{}-{id}",keep(d)));kept().raws.insert(id,Arc::new((raw.to_owned(),d.map(Arc::new))));name})?;Ok((x,labels))
}
/// For saving: the same places as when it was read.
pub(super) fn again(xml:&str)->io::Result<String>{wrap(xml,|raw|if source(hash(format_args!("{raw}"))).is_some_and(|s|s.1.is_none()){"x"}else{"1"}.into())}
/// Markup of the main part, with tables in cells wrapped.
pub(super) fn main_part(zip:&mut ZipArchive<Cursor<&[u8]>>)->io::Result<String>{again(&part(zip,DOC)?.ok_or_else(||invalid("Missing document body"))?)}
/// Wrapped markup for tables written by this program.
pub fn wrapped(blocks:&str)->String{format!(r#"<w:r><w:drawing {MARK}1">{blocks}</w:drawing></w:r>"#)}
/// Rows of a deleted or inserted table carry the mark themselves.
fn marked(xml:&str,t:Node,kind:&str,by:&str)->Vec<(Range<usize>,String)>{let mut v=vec![];for r in t.children().filter(|n|w(*n)==Some("tr")&&!row_mark(*n,kind)){let props=child(r,"trPr");let mut q=Props::new(xml,props,&[]);let at=q.items.iter().position(|i|i.0=="trPrChange"||i.0=="del").unwrap_or(q.items.len());q.items.insert(at,(kind.into(),format!("<w:{kind} {by}/>"),vec![]));let s=q.finish("trPr");
    match props{Some(p)=>v.push((p.range(),s)),None=>if let Some(c)=r.children().find(|c|c.is_element()&&w(*c)!=Some("tblPrEx")){let a=c.range().start;v.push((a..a,s));}}}v}
struct Cut<'x>{xml:&'x str,out:String,now:String,live:bool,open:Vec<(String,String)>}
impl Cut<'_>{
    fn flush(&mut self){if self.live{self.out+=&self.now;for o in self.open.iter().rev(){self.out+=&o.1;}}self.live=false;self.now=self.open.iter().map(|o|o.0.as_str()).collect();}
    fn walk(&mut self,n:Node){let raw=&self.xml[n.range()];let mut head=open_tag(raw);let name=head[1..].split([' ','>']).next().unwrap_or("w:p").to_owned();let props=|c:&Node|matches!(w(*c),Some("pPr"|"rPr"|"sdtPr"));if let Some(p)=n.children().find(props){head+=&self.xml[p.range()];}
        self.now+=&head;self.open.push((head,format!("</{name}>")));
        for c in n.children().filter(|c|!props(c)){if is(c){self.flush();let mut e=vec![];let up=c.ancestors().find(|a|matches!(w(*a),Some("p"|"ins"|"del"|"moveFrom"|"moveTo")));let r=c.range();let (a,b)=match (c.first_child(),c.last_child()){(Some(a),Some(b))=>(a.range().start,b.range().end),_=>(r.end,r.end)};
                if let Some(u)=up.filter(|u|w(*u)!=Some("p")){let kind=if matches!(w(u),Some("ins"|"moveTo")){"ins"}else{"del"};let by:String=u.attributes().filter(|t|matches!(t.name(),"author"|"date")).map(|t|format!(r#" w:{}="{}""#,t.name(),esc(t.value()))).collect();let by=format!(r#"w:id="{REVISION}"{by}"#);for t in c.children().filter(|t|w(*t)==Some("tbl")){e.extend(marked(self.xml,t,kind,&by));}}
                self.out+=&apply(&self.xml[a..b],e.into_iter().map(|(r,s)|(r.start-a..r.end-a,s)).collect());}
            else if c.is_element()&&c.descendants().any(is){self.walk(c);}else{self.now+=&self.xml[c.range()];self.live|=c.is_element();}}
        if let Some(o)=self.open.pop(){self.now+=&o.1;}}
}
/// Put tables back where a paragraph stands for them; text around them gets paragraphs of its own.
pub fn unwrap(xml:String)->io::Result<String>{
    let mut x=xml;while x.contains(MARK){
        let next={let d=roxmltree::Document::parse(&x).map_err(invalid)?;let mut done=HashSet::new();let mut edits=vec![];
            for n in d.descendants().filter(|n|is(*n)&&!n.descendants().skip(1).any(is)){let Some(p)=n.ancestors().find(|a|w(*a)==Some("p")) else{return Err(invalid("A table has no place"))};if !done.insert(p.id()){continue;}if p.descendants().filter(|n|is(*n)).any(|n|n.descendants().skip(1).any(is)){continue;}
                let mut c=Cut{xml:&x,out:String::new(),now:String::new(),live:false,open:vec![]};c.walk(p);if c.live{c.out+=&c.now;}let last=p.next_sibling_element().is_none_or(|n|w(n)==Some("sectPr"));if last&&c.out.trim_end().ends_with("tbl>"){c.out+="<w:p/>";}edits.push((p.range(),c.out));}
            if edits.is_empty(){return Err(invalid("A table has no place"));}apply(&x,edits)};x=next;}
    Ok(x)
}
impl<'x> Merger<'x>{
    /// Markup of a changed or new table in a cell. What did not change keeps its markup.
    pub(super) fn nested(&mut self,g:Grid)->io::Result<String>{
        let new=doc(g.doc).ok_or_else(||invalid("A table in a cell is missing"))?;let from=source(g.raw).filter(|s|{let t=body_text(&s.0);!t.is_empty()&&self.xml.contains(t)});
        let (raw,base)=match from.as_deref(){Some((x,Some(d)))=>(x.clone(),d.clone()),_=>{let d=roxmltree::Document::parse(self.xml).map_err(invalid)?;let r=d.root_element();let head=&self.xml[r.range().start..r.first_child().map_or(r.range().start,|c|c.range().start)];(format!("{head}<w:body><w:p/></w:body></w:document>"),Arc::new(Document::from_text("")))}};
        let xml=again(&raw)?;let d=roxmltree::Document::parse(&xml).map_err(invalid)?;let body=body_of(&d)?;
        let mut m=Merger{track:None,untrackable:false,xml:&xml,ctx:self.ctx,pkg:std::mem::take(&mut self.pkg),edits:vec![],warnings:vec![],headings:self.headings.clone(),lists:HashMap::new(),plan:lists::plan(&new),looks:HashMap::new(),known:self.known.clone(),next_id:self.next_id};
        m.body(body,&base,&new);let edits=std::mem::take(&mut m.edits);self.pkg=std::mem::take(&mut m.pkg);self.next_id=m.next_id;let notes=std::mem::take(&mut m.warnings);drop(m);for n in &notes{self.warn(n);}
        let out=unwrap(apply(&xml,edits))?;let d=roxmltree::Document::parse(&out).map_err(invalid)?;let kids:Vec<Node>=body_of(&d)?.children().filter(|n|n.is_element()).collect();let mut end=kids.len();
        if end>1&&w(kids[end-1])==Some("p")&&!kids[end-1].descendants().any(visible){end-=1;}Ok(wrapped(&kids[..end].iter().map(|n|&out[n.range()]).collect::<String>()))
    }
}
fn body_text(raw:&str)->&str{let a=raw.find("<w:tbl");let b=raw.rfind("</w:tbl>");match (a,b){(Some(a),Some(b))=>&raw[a..b+8],_=>""}}
#[cfg(test)]mod tests{use super::*;use crate::docx::{encode_docx,Run,Style};
    fn put(d:&mut Document,g:u64,raw:u64){let i=crate::objects::image(object(g,raw).unwrap()).unwrap();d.tables[0].rows[0].cells[1].paragraphs[0].runs=vec![Run{text:"\u{fffc}".into(),style:Style{image:Some(i),..Style::default()}}];}
    fn sample()->Document{let word=|c:&mut super::super::super::Cell,t:&str|c.paragraphs[0].runs=vec![Run{text:t.into(),style:Style::default()}];let mut deep=blank(1,2,1800);word(&mut deep.tables[0].rows[0].cells[0],"deep");let mut small=blank(2,2,4000);for (r,row) in small.tables[0].rows.iter_mut().enumerate(){for (c,cell) in row.cells.iter_mut().enumerate(){word(cell,&format!("small {r}{c}"));}}
        let i=crate::objects::image(object(keep(&deep),0).unwrap()).unwrap();small.tables[0].rows[1].cells[1].paragraphs[0].runs.push(Run{text:"\u{fffc}".into(),style:Style{image:Some(i),..Style::default()}});
        let mut d=blank(2,2,9000);word(&mut d.tables[0].rows[0].cells[0],"big");d.paragraphs[0].runs=vec![Run{text:"After".into(),style:Style::default()}];put(&mut d,keep(&small),0);d}
    fn at(d:&Document)->Grid{grid(d.tables[0].rows[0].cells[1].paragraphs.iter().flat_map(|p|&p.runs).find_map(|r|r.style.image.as_ref()).expect("a table")).unwrap()}
    fn words(d:&Document)->String{let mut o=String::new();for t in &d.tables{for c in t.rows.iter().flat_map(|r|&r.cells){for r in c.paragraphs.iter().flat_map(|p|&p.runs){match r.style.image.as_ref().and_then(grid){Some(g)=>o+=&format!("[{}]",words(&doc(g.doc).unwrap())),None=>o+=&r.text}}o.push('|');}}o}
    fn xml(b:&[u8])->String{let mut z=ZipArchive::new(Cursor::new(b)).unwrap();part(&mut z,DOC).unwrap().unwrap()}
    #[test]fn tables_in_cells_are_read_changed_and_written(){
        let b=encode_docx(&sample()).unwrap();let x=xml(&b);assert_eq!(x.matches("<w:tbl>").count(),3);assert!(!x.contains("nested"));super::super::tests::dump(None,&b);let o=open(&b).unwrap();assert_eq!(o.placeholders,0);let base=o.document;let all="big|[small 00|small 01|small 10|small 11[deep||]|]|||";assert_eq!(words(&base),all);
        // Nothing around it changes the table: its markup stays as it is.
        let origin=Origin::new(b.clone(),base.clone()).unwrap();let mut d=base.clone();d.tables[0].rows[0].cells[0].paragraphs[0].runs[0].text="Bigger".into();let m=origin.merge(&d).unwrap();let y=xml(&m.bytes);let cut=|s:&str|{let a=s.match_indices("<w:tbl>").nth(1).unwrap().0;s[a..s.find("</w:tbl></w:tc></w:tr></w:tbl>").or(s.match_indices("</w:tbl>").nth(1).map(|v|v.0)).unwrap()].to_owned()};assert_eq!(cut(&x),cut(&y));assert_eq!(words(&open(&m.bytes).unwrap().document),all.replace("big","Bigger"));
        // One word in the inner table, and one in the table within that.
        let g=at(&base);let mut small=(*doc(g.doc).unwrap()).clone();small.tables[0].rows[0].cells[0].paragraphs[0].runs[0].text="changed".into();let p=&mut small.tables[0].rows[1].cells[1].paragraphs;let run=p.iter_mut().flat_map(|p|&mut p.runs).find(|r|r.style.image.is_some()).unwrap();let h=grid(run.style.image.as_ref().unwrap()).unwrap();let mut deep=(*doc(h.doc).unwrap()).clone();deep.tables[0].rows[0].cells[1].paragraphs[0].runs.push(Run{text:"new".into(),style:Style::default()});run.style.image=Some(crate::objects::image(object(keep(&deep),h.raw).unwrap()).unwrap());
        let mut d=base.clone();put(&mut d,keep(&small),g.raw);for track in [false,true]{let m=if track{origin.merge_tracked(&d,"Me","2026-01-01T00:00:00Z")}else{origin.merge(&d)}.unwrap();assert_eq!(m.warnings,Vec::<String>::new());super::super::tests::dump(Some(&b),&m.bytes);let y=xml(&m.bytes);assert!(!y.contains("nested"));let again=open(&m.bytes).unwrap().document;let want="big|[changed|small 01|small 10|small 11[deep|new|]|]|||";
            if track{assert!(y.contains("<w:trPr><w:del ")&&y.contains("<w:trPr><w:ins "));}assert_eq!(words(&again),want,"{track}");}
        // Words beside it get a paragraph of their own; without it the cell is as others.
        let mut d=base.clone();d.tables[0].rows[0].cells[1].paragraphs[0].runs.insert(0,Run{text:"Look: ".into(),style:Style::default()});let m=origin.merge(&d).unwrap();assert_eq!(words(&open(&m.bytes).unwrap().document),all.replace("[small 00","Look: [small 00"));super::super::tests::dump(Some(&b),&m.bytes);
        let mut d=base.clone();for p in &mut d.tables[0].rows[0].cells[1].paragraphs{p.runs.clear();}let m=origin.merge(&d).unwrap();assert_eq!(words(&open(&m.bytes).unwrap().document),"big||||");super::super::tests::dump(Some(&b),&m.bytes);
        let html=String::from_utf8(crate::docx::to_html(&base)).unwrap();assert_eq!(html.matches("<table>").count(),3);assert!(html.contains("deep"));
    }
}
