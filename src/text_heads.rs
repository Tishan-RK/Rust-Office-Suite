//! Headers and footers on their pages: how much room they take, and drawing them.
use crate::{docx::{Document,PageSetup,PageParts,preserve::heads::{self,Numbers}},text_control::with_shaper,text_pages::{self,Cache,Page,Pages,Section},text_paint::{self,Look},text_store::Store};
use std::{cell::RefCell,collections::HashMap,rc::Rc,sync::Arc};
/// A header laid out on its paper.
pub struct Strip{pub s:Store,pub pages:Pages,/// Upper and lower edge of its text.
    pub top:f32,pub low:f32,_doc:Arc<Document>}
type Key=(usize,[i32;5],bool,Numbers);
thread_local!{static STRIPS:RefCell<HashMap<Key,Rc<Strip>>>=RefCell::default();}
/// The paper on which a header or footer is laid out by itself.
pub fn paper(p:PageSetup,top:i32)->PageSetup{PageSetup{top,bottom:0,columns:1,start:0,heads:[0;6],first:false,border:false,..p}}
/// Upper and lower edge of everything in line on a page.
pub fn extent(p:&Page)->(f32,f32){p.lines.iter().map(|l|(l.top,l.bottom)).chain(p.boxes.iter().map(|b|(b.at[1],b.at[3]))).fold((f32::MAX,0.0f32),|a,b|(a.0.min(b.0),a.1.max(b.1)))}
pub fn strip(doc:&Arc<Document>,p:PageSetup,foot:bool,n:Numbers)->Rc<Strip>{
    let n=if heads::has_numbers(doc){n}else{Numbers::default()};let key=(Arc::as_ptr(doc) as usize,[p.width,p.height,p.left,p.right,if foot{p.down}else{p.up}],foot,n);
    if let Some(s)=STRIPS.with(|c|c.borrow().get(&key).cloned()){return s;}
    let d=heads::filled(doc,n);let s=Store::load(&d);let lay=|top:i32|with_shaper(|f|text_pages::layout(&s,&[Section{end:usize::MAX,setup:paper(p,top),..Default::default()}],f,&mut Cache::default()));let mut pages=lay(p.up);
    if foot{let (a,b)=extent(&pages.pages[0]);let high=(b-a).max(0.0).ceil() as i32;pages=lay((p.height-p.down-high).max(0));}let (top,low)=extent(&pages.pages[0]);let v=Rc::new(Strip{s,pages,top,low,_doc:doc.clone()});
    STRIPS.with(|c|{let mut c=c.borrow_mut();if c.len()>600{c.clear();}c.insert(key,v.clone());});v
}
/// Which of its headers a kind of page shows.
pub fn slot(p:&PageSetup,kind:u8,foot:bool)->usize{let _=p;kind as usize%3+if foot{3}else{0}}
pub fn shown<'a>(parts:&'a PageParts,p:&PageSetup,kind:u8,foot:bool)->Option<&'a Arc<Document>>{let i=p.heads[slot(p,kind,foot)] as usize;if i==0{None}else{parts.pool.get(i-1)}}
/// Top and bottom of the text on ordinary, first and even pages.
pub fn room(parts:&PageParts,p:PageSetup)->[(f32,f32);3]{
    let plain=(p.top as f32,(p.height-p.bottom).max(p.top+240) as f32);if parts.pool.is_empty(){return [plain;3];}
    std::array::from_fn(|k|{let n=Numbers{page:1,total:1,section:1,form:p.form};let blank=|d:&Document|d.tables.is_empty()&&d.paragraphs.iter().all(|p|p.runs.is_empty());
        let a=shown(parts,&p,k as u8,false).filter(|d|!blank(d)).map_or(plain.0,|d|plain.0.max(strip(d,p,false,n).low));let b=shown(parts,&p,k as u8,true).filter(|d|!blank(d)).map_or(plain.1,|d|plain.1.min(strip(d,p,true,n).top));
        // Something always stays for the text.
        if b-a<1440.0{let mid=((a+b)/2.0).clamp(720.0,(p.height as f32-720.0).max(720.0));(mid-720.0,mid+720.0)}else{(a,b)}})
}
pub fn numbers(p:&Page,total:usize)->Numbers{Numbers{page:p.number,total:total as i32,section:p.section as i32+1,form:p.setup.form}}
/// The words of a watermark behind the text of a page.
pub fn mark<'a>(parts:&'a PageParts,p:&Page)->&'a str{shown(parts,&p.setup,p.kind,false).map_or("",|d|d.parts.watermark.as_str())}
/// Draw header and footer of a page; `without` leaves out one of them.
#[allow(clippy::too_many_arguments)]pub fn draw(dc:windows_sys::Win32::Graphics::Gdi::HDC,parts:&PageParts,p:&Page,total:usize,x:f32,y:f32,k:f32,look:&Look,without:Option<bool>){
    for foot in [false,true]{if without==Some(foot){continue;}let Some(d)=shown(parts,&p.setup,p.kind,foot) else{continue};let s=strip(d,p.setup,foot,numbers(p,total));
        with_shaper(|f|unsafe{text_paint::page(dc,&s.s,f,&s.pages.pages[0],x,y,k,&Look{marked:None,skip:vec![],hints:false,number:None,..look.clone()})});}
}
/// All words of the headers, for the fonts of a file.
pub fn words(parts:&PageParts)->String{parts.pool.iter().flat_map(|d|d.paragraphs.iter().chain(d.tables.iter().flat_map(|t|&t.rows).flat_map(|r|&r.cells).flat_map(|c|&c.paragraphs))).flat_map(|p|&p.runs).map(|r|r.text.as_str()).chain(Some("0123456789ivxlcdmIVXLCDM")).collect()}
