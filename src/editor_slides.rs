//! Presentations. A slide is a page with nothing but objects on it, so everything the document
//! window knows about shapes, pictures, charts and undo works here as well. This module adds the
//! list of slides, layouts, designs, notes, transitions and the show itself.
use super::*;
use std::{collections::HashMap,sync::Arc};
use crate::{box_text::entry,objects::{self,*,Part},package::Pack,pptx::{self,Back,DESIGNS,EFFECTS,Slide,TURNS},shapes,text_control::{self as control,core},text_paint::Look};
use super::wide;use forms::Field;use extras::{CloseClipboard,IsClipboardFormatAvailable,OpenClipboard};
type Res<T>=io::Result<T>;
#[derive(Clone,Copy,PartialEq,Eq)]pub(super) enum Sl{Pick(usize),New,Copy,Delete,Up,Down,Layout,Design(usize),Back,Size,Footer,Notes,Show,ShowHere,Presenter,Turn(u8),TurnAll,Auto,Hide,Effect(u8),With,Earlier,Later,/// Sound and video.
    Clip(u8)}
#[path="editor_slides_media.rs"]pub(super) mod clips;
struct Thumb{bmp:HBITMAP,mark:u64,w:i32,h:i32}
impl Drop for Thumb{fn drop(&mut self){unsafe{DeleteObject(self.bmp);}}}
struct Drag{from:usize,start:i32,y:i32,moved:bool}
pub(super) struct Deck{pub pack:Pack,notes:HWND,pub notes_open:bool,/// The slide whose notes are in the box, and whether they were changed.
    noted:usize,typed:bool,scroll:i32,shown:usize,thumbs:HashMap<usize,Thumb>,drag:Option<Drag>,/// A frame drawn with the mouse to choose objects: start and end in the window.
    band:Option<(i32,i32,i32,i32)>,pub client:(i32,i32)}
#[derive(Clone)]enum Clip{Objects(Vec<Object>),Slides(Box<Pack>,Vec<(Slide,Vec<Object>)>)}
thread_local!{static CLIP:std::cell::RefCell<Option<(u32,Clip)>>=const{std::cell::RefCell::new(None)};}
#[link(name="user32")]unsafe extern "system"{fn GetClipboardSequenceNumber()->u32;fn EmptyClipboard()->i32;fn SetClipboardData(f:u32,h:*mut c_void)->*mut c_void;}
fn bad(s:&str)->io::Error{io::Error::other(s)}
fn ok()->Res<()>{std::result::Result::Ok(())}
pub(super) const WIDE:(i32,i32)=(19200,10800);const NOTES:i32=96;const LIST:i32=196;

// ---- the text behind the slides
fn para(l:Slide,objects:Vec<Object>)->Res<Paragraph>{let mut p=Paragraph{slide:Some(Arc::new(l)),page_break_before:true,..Paragraph::default()};let small=Style{size:2,..Style::default()};for mut o in objects{if !o.floats(){o.place.wrap=FRONT;}p.runs.push(Run{text:"\u{fffc}".into(),style:Style{image:Some(objects::image(o)?),..small.clone()}});}if p.runs.is_empty(){p.runs.push(Run{text:String::new(),style:small});}std::result::Result::Ok(p)}
fn parts(p:&Paragraph)->(Slide,Vec<Object>){(p.slide.as_deref().cloned().unwrap_or_default(),p.runs.iter().filter_map(|r|r.style.image.as_ref()?.object.as_deref().cloned()).collect())}
fn document(list:Vec<(Slide,Vec<Object>)>)->Res<Document>{let mut d=Document::from_text("");d.paragraphs.clear();for (l,o) in list{d.paragraphs.push(para(l,o)?);}if let Some(p)=d.paragraphs.first_mut(){p.page_break_before=false;}std::result::Result::Ok(d)}
unsafe fn all(s:&State)->Vec<(Arc<Slide>,Vec<Arc<Object>>)>{unsafe{core(s.edit).map_or(vec![],|c|c.s.document().paragraphs.iter().map(|p|(p.slide.clone().unwrap_or_default(),p.runs.iter().filter_map(|r|r.style.image.as_ref()?.object.clone()).collect())).collect())}}
/// Data of one slide.
pub(super) unsafe fn slide(s:&State,i:usize)->Option<Arc<Slide>>{unsafe{let c=core(s.edit)?;let q=c.s.para_at(s.pages.get(i)?.min.max(0) as usize);c.s.format(q.end).slide.clone()}}
/// Change slides one by one, without touching their objects.
unsafe fn alter(hwnd:HWND,s:&mut State,which:std::ops::Range<usize>,f:impl Fn(&mut Slide)){unsafe{
    let size=(s.setup.width,s.setup.height);let at:Vec<usize>=which.filter_map(|i|s.pages.get(i).map(|p|p.min.max(0) as usize)).collect();let Some(c)=core(s.edit) else{return};
    c.step(false,|c|for a in at{let q=c.s.para_at(a);c.s.reformat(q.start..q.start,|p|if let Some(l)=&p.slide{let mut l=(**l).clone();f(&mut l);l.dress(size.0,size.1);p.slide=Some(Arc::new(l));});});control::report(s.edit);s.dirty=true;InvalidateRect(hwnd,null(),0);InvalidateRect(s.edit,null(),0);
}}
/// Change the list of slides; `f` answers which one to show.
unsafe fn rebuild(hwnd:HWND,s:&mut State,f:impl FnOnce(&mut Vec<Paragraph>)->Res<usize>)->Res<()>{unsafe{
    things::end_text(hwnd,s,true);keep_notes(hwnd,s);let mut d=core(s.edit).ok_or_else(||bad("No slides"))?.s.document();let to=f(&mut d.paragraphs)?;if d.paragraphs.is_empty(){return Err(bad("A presentation needs at least one slide."));}
    for (i,p) in d.paragraphs.iter_mut().enumerate(){p.page_break_before=i>0;}let to=to.min(d.paragraphs.len()-1);let at:usize=d.paragraphs[..to].iter().map(|p|p.runs.iter().map(|r|r.text.encode_utf16().count()).sum::<usize>()+1).sum();
    things::change(hwnd,s,|s|{if let Some(c)=core(s.edit){c.refill(&d,at);}control::report(s.edit);ok()})?;s.pages.clear();ensure_pages(s);s.view.active=to;pages::place(hwnd,s);pages::sync(hwnd,s,false);follow(hwnd,s);ok()
}}
fn wipe(s:&mut State){s.origin=None;s.track=false;s.painter=None;clear_snapshot(s);s.encrypted=false;s.parts=PageParts::default();s.parts_panel=false;s.link_panel=false;s.search=false;s.outline=false;s.style_panel=false;s.outline_dirty=true;s.preview=false;s.page=0;s.pages.clear();s.protected=None;s.ruler=false;s.view.across=false;s.zoom=0;s.tab=0;s.gallery=false;}
unsafe fn take(s:&mut State,pack:Pack,size:(i32,i32),list:Vec<(Slide,Vec<Object>)>)->Res<()>{unsafe{
    let d=document(list)?;s.loading=true;let r=load_document(s.edit,&d);s.loading=false;r?;let had=s.deck.take();wipe(s);if let Some(d)=had&&!d.notes.is_null(){DestroyWindow(d.notes);}
    s.setup=PageSetup{width:size.0,height:size.1,left:0,right:0,top:0,bottom:0,..PageSetup::default()};let hwnd=GetParent(s.host);let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);
    let notes=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|WS_TABSTOP|WS_VSCROLL|(ES_MULTILINE|ES_AUTOVSCROLL|ES_WANTRETURN) as u32,0,0,100,50,hwnd,30usize as HMENU,GetModuleHandleW(null()),null());send(notes,WM_SETFONT,cached_font(13*GetDpiForWindow(hwnd).max(96) as i32/96,400) as usize,1);
    s.deck=Some(Deck{pack,notes,notes_open:false,noted:usize::MAX,typed:false,scroll:0,shown:usize::MAX,thumbs:HashMap::new(),drag:None,band:None,client:(r.right,r.bottom)});
    send(s.edit,EM_EMPTYUNDOBUFFER,0,0);send(s.edit,EM_SETMODIFY,0,0);select_range(s.edit,0,0);ensure_pages(s);count(s);s.dirty=false;follow(hwnd,s);ok()
}}
pub(super) fn leave(s:&mut State){if let Some(d)=s.deck.take(){unsafe{if !d.notes.is_null(){DestroyWindow(d.notes);}}s.ruler=true;s.zoom=100;if s.tab>8{s.tab=0;}}}
pub(super) unsafe fn open(s:&mut State,path:&Path)->Res<()>{unsafe{
    if fs::metadata(path)?.len()>300*1024*1024{return Err(bad("Presentations can be up to 300 MB."));}let mut d=pptx::open(&fs::read(path)?)?;
    if d.slides.is_empty(){let l=pptx::layouts(&d.pack);let first=l.first().ok_or_else(||bad("This presentation has no layouts."))?.0.clone();d.slides.push(pptx::fresh(&d.pack,&first,d.width,d.height)?);}
    // Templates and ready-made shows become a new presentation.
    let made=ext(path)!="pptx";if made{for t in d.pack.types.values_mut(){if t.ends_with("template.main+xml")||t.ends_with("slideshow.main+xml"){*t="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml".into();}}}
    take(s,d.pack,(d.width,d.height),d.slides)?;if made{s.path=None;s.protected=None;s.name=path.file_stem().map_or("Presentation".into(),|n|n.to_string_lossy().into_owned());s.status="A new presentation made from this file; the file itself stays as it is.".into();return ok();}s.path=Some(path.to_path_buf());s.protected=Some(path.to_path_buf());s.status=if d.kept>0{format!("{} item(s) can only be moved and sized here; they stay as they are in the file.",d.kept)}else{"Opened as a copy. Save asks for a new name, so the original stays as it is.".into()};ok()
}}
pub(super) unsafe fn blank(s:&mut State,design:usize)->Res<()>{unsafe{
    let made=design>=DESIGNS.len();if made{let (pack,list)=ready::build(design-DESIGNS.len(),usize::MAX)?;take(s,pack,WIDE,list)?;}else{
    let pack=pptx::skeleton(&DESIGNS[design.min(DESIGNS.len()-1)],WIDE.0,WIDE.1)?;let first=pptx::layouts(&pack).first().ok_or_else(||bad("No layouts"))?.0.clone();let one=pptx::fresh(&pack,&first,WIDE.0,WIDE.1)?;take(s,pack,WIDE,vec![one])?;}
    let used:Vec<String>=tabs::all().into_iter().map(|h|tabs::title(h)).collect();let base=if made{deck_name(design)}else{"Presentation"};s.dirty=made;s.name=(1..).map(|i|if i==1{base.to_owned()}else{format!("{base} {i}")}).find(|n|!used.contains(n)).unwrap();s.path=None;s.status="Click a box to write in it. Ctrl+M adds a slide, F5 starts the show.".into();ok()
}}
/// The file as it would be saved now.
pub(super) unsafe fn output(s:&mut State)->Res<Vec<u8>>{unsafe{keep_notes(GetParent(s.host),s);let list=all(s);let d=s.deck.as_ref().ok_or_else(||bad("No slides"))?;pptx::save(&d.pack,s.setup.width,s.setup.height,&list)}}
pub(super) unsafe fn save(hwnd:HWND,p:*mut State,force:bool)->bool{unsafe{
    let s=&mut *p;things::end_text(hwnd,s,true);let current=s.path.clone();let name=current.as_ref().and_then(|p|p.file_stem()).map(|n|if s.protected.is_some(){format!("{}-edited.pptx",n.to_string_lossy())}else{format!("{}.pptx",n.to_string_lossy())}).unwrap_or_else(||format!("{}.pptx",s.name));
    let path=if force||current.is_none()||s.protected.is_some(){let Some(p)=protect::pick(hwnd,true,&name,"pptx","PowerPoint presentation (*.pptx)\0*.pptx\0\0") else{return false};p}else{current.unwrap()};
    let stop=if s.protected.as_ref().is_some_and(|q|same_path(q,&path)){Some("Choose a different filename to protect the original.".to_owned())}else if ext(&path)!="pptx"{Some("Presentations are saved as .pptx files.".into())}else{output(s).and_then(|b|docx::atomic_write(&path,&b)).err().map(|e|format!("Save failed: {e}"))};
    let done=stop.is_none();if let Some(t)=stop{s.status=t;}else{clear_snapshot(s);s.path=Some(path.clone());s.protected=None;s.dirty=false;s.status="Saved".into();send(s.edit,EM_SETMODIFY,0,0);record(s.owner,&path);tabs::refresh();}InvalidateRect(hwnd,null(),0);done
}}

// ---- where things stand
pub(super) fn list_width(s:&State)->i32{if s.narrow{150}else{LIST}}
/// Pixels for each twip in a window of this size.
pub(super) fn scale(s:&State,cw:i32,ch:i32,dpi:i32)->f32{
    let px=|v:i32|(v*dpi/96) as f32;let wide=(cw as f32-px(list_width(s)+12+40)).max(80.0)/s.setup.width.max(1) as f32;let high=(ch as f32-px(content_top(s)+STATUS+below(s)+36)).max(60.0)/s.setup.height.max(1) as f32;
    if s.zoom==0{wide.min(high)}else{(s.zoom as f32/100.0*dpi as f32/1440.0).min(wide)}
}
/// Height of the notes under the slide.
pub(super) fn below(s:&State)->i32{if s.deck.as_ref().is_some_and(|d|d.notes_open){NOTES}else{0}}
pub(super) fn zoom(s:&State)->i32{let d=s.deck.as_ref().map_or((800,600),|d|d.client);let dpi=unsafe{GetDpiForWindow(s.edit)}.max(96) as i32;(scale(s,d.0,d.1,dpi)*144000.0/dpi as f32).round() as i32}
pub(super) unsafe fn layout(hwnd:HWND,s:&mut State){unsafe{
    let (w,h,dpi)=logical_size(hwnd);let show=pages::live(s);let left=list_width(s);let high=below(s);let Some(d)=&mut s.deck else{return};let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);d.client=(r.right,r.bottom);let on=d.notes_open&&show;
    if on{MoveWindow(d.notes,(left+18)*dpi/96,(h-STATUS-high+24)*dpi/96,(w-left-36).max(40)*dpi/96,(high-32)*dpi/96,1);}ShowWindow(d.notes,if on{SW_SHOWNA}else{SW_HIDE});
}}
/// The slide that is shown has changed.
pub(super) unsafe fn follow(hwnd:HWND,s:&mut State){unsafe{
    let now=s.view.active;let Some(d)=&s.deck else{return};if d.noted!=now||!d.typed{if d.typed{keep_notes(hwnd,s);}let text=slide(s,now).map_or(String::new(),|l|l.notes.replace('\n',"\r\n"));let d=s.deck.as_mut().unwrap();if d.noted!=now||{let n=GetWindowTextLengthW(d.notes).max(0) as usize;let mut b=vec![0u16;n+1];GetWindowTextW(d.notes,b.as_mut_ptr(),n as i32+1);b.truncate(n);String::from_utf16_lossy(&b)!=text}{d.noted=now;SetWindowTextW(d.notes,wide(&text).as_ptr());d.typed=false;}}
    if s.deck.as_ref().unwrap().shown!=now{s.deck.as_mut().unwrap().shown=now;let (_,h,_)=logical_size(hwnd);let (top,step)=(content_top(s),row(s));let view=h-STATUS-top;let d=s.deck.as_mut().unwrap();let y=now as i32*step;if y<d.scroll{d.scroll=y;}else if y+step+8>d.scroll+view{d.scroll=y+step+8-view;}InvalidateRect(hwnd,null(),0);}
}}
/// The notes box was typed into.
pub(super) fn noted(s:&mut State){if let Some(d)=&mut s.deck{d.typed=true;s.dirty=true;}}
unsafe fn keep_notes(hwnd:HWND,s:&mut State){unsafe{
    let Some(d)=&mut s.deck else{return};if !std::mem::take(&mut d.typed){return;}let i=d.noted;let n=GetWindowTextLengthW(d.notes).max(0) as usize;let mut b=vec![0u16;n+1];GetWindowTextW(d.notes,b.as_mut_ptr(),n as i32+1);b.truncate(n);let t=String::from_utf16_lossy(&b).replace("\r\n","\n");if slide(s,i).is_some_and(|l|l.notes!=t){alter(hwnd,s,i..i+1,|l|l.notes=t.clone());}
}}
fn thumb(s:&State)->(i32,i32){let w=list_width(s)-46;(w,(w as i64*s.setup.height as i64/s.setup.width.max(1) as i64) as i32)}
fn row(s:&State)->i32{thumb(s).1+14}
pub(super) unsafe fn draw(c:&Canvas,s:&mut State,h:i32,t:&Theme){unsafe{
    let top=content_top(s);let bottom=h-STATUS;let w=list_width(s);c.box_fill(0,top,w,bottom-top,t.ribbon,0);c.box_fill(w-1,top,1,bottom-top,t.line,0);let (tw,th)=thumb(s);let step=row(s);let n=s.pages.len();let max=(n as i32*step+10-(bottom-top)).max(0);
    let d=s.deck.as_mut().unwrap();d.scroll=d.scroll.clamp(0,max);let scroll=d.scroll;let target=d.drag.as_ref().filter(|d|d.moved).map(|d|drop_at(d.y*96/c.dpi,top,scroll,step,n));let keep=SaveDC(c.dc);IntersectClipRect(c.dc,0,c.s(top),c.s(w-1),c.s(bottom));
    d.thumbs.retain(|k,_|*k<n);for i in 0..n{let y=top+8+i as i32*step-scroll;if y>bottom||y+step<top{continue;}let on=i==s.view.active;let l=slide(s,i).unwrap_or_default();
        c.text(4,y,24,18,&(i+1).to_string(),12,if on{t.accent}else{t.muted},if on{600}else{400},DT_RIGHT);if l.hidden{c.line(8,y+9,28,y+9,t.muted,1);}let moves=l.turn>0||all_effects(s,i);if moves{c.icon(8,y+20,20,16,0xE734,9,t.muted);}
        let (pw,ph)=(c.s(tw),c.s(th));draw_thumb(c.dc,s,i,c.s(34),c.s(y),pw,ph);if l.hidden{c.outline(34,y,tw,th,0,t.muted);}if on{for g in 1..3{c.outline(34-g,y-g,tw+2*g,th+2*g,2,t.accent);}}else{c.outline(33,y-1,tw+2,th+2,1,if s.hover==Some(Cmd::Sl(Sl::Pick(i))){t.muted}else{t.edge});}
        let mut r=c.rect(0,y-4,w-2,step);r.top=r.top.max(c.s(top));r.bottom=r.bottom.min(c.s(bottom));if r.bottom>r.top{s.hits.push((r,Cmd::Sl(Sl::Pick(i))));}
        if target==Some(i){c.box_fill(30,y-8,tw+8,3,t.accent,1);}}
    if target==Some(n){c.box_fill(30,top+8+n as i32*step-scroll-8,tw+8,3,t.accent,1);}
    if max>0{let view=bottom-top;let len=(view*view/(view+max)).max(30);c.box_fill(w-6,top+(view-len)*scroll/max,4,len,blend(t.ribbon,t.ink,24),2);}RestoreDC(c.dc,keep);
    if s.deck.as_ref().unwrap().notes_open{let y=bottom-NOTES;let r=c.rect(w,y,0,0);let mut q:RECT=std::mem::zeroed();GetClientRect(GetParent(s.host),&mut q);let ww=q.right*96/c.dpi-w;let _=r;c.box_fill(w,y,ww,NOTES,t.ribbon,0);c.box_fill(w,y,ww,1,t.line,0);c.text(w+18,y+4,200,18,"Notes for the speaker",11,t.muted,400,DT_LEFT);}
}}
unsafe fn all_effects(s:&State,i:usize)->bool{unsafe{objects_on(s,i).iter().any(|o|o.1.tag.turn>0)}}
unsafe fn draw_thumb(dc:HDC,s:&mut State,i:usize,x:i32,y:i32,w:i32,h:i32){unsafe{
    let Some(p)=s.pages.get(i).copied() else{return};let mark={use std::hash::{Hash,Hasher};let Some(c)=core(s.edit) else{return};let q=c.s.para_at(p.min.max(0) as usize);let mut a=std::collections::hash_map::DefaultHasher::new();(c.s.print(q.clone()),c.s.format_id(q.end),i,w).hash(&mut a);a.finish()};
    if s.deck.as_ref().is_none_or(|d|d.thumbs.get(&i).is_none_or(|t|t.mark!=mark||t.w!=w)){let mem=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,w,h);let old=SelectObject(mem,bmp);PatBlt(mem,0,0,w,h,WHITENESS);pages::sheet_on(mem,s.edit,&s.parts,i,0.0,0.0,w as f32/s.setup.width.max(1) as f32,&Look::default());SelectObject(mem,old);DeleteDC(mem);if let Some(d)=&mut s.deck{d.thumbs.insert(i,Thumb{bmp,mark,w,h});}}
    if let Some(t)=s.deck.as_ref().and_then(|d|d.thumbs.get(&i)){let mem=CreateCompatibleDC(dc);let old=SelectObject(mem,t.bmp);BitBlt(dc,x,y,t.w,t.h,mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteDC(mem);}
}}
/// Objects of a slide, lowest first, with their place in the text.
unsafe fn objects_on(s:&State,i:usize)->Vec<(i32,Arc<Object>)>{unsafe{let Some(r)=s.pages.get(i).copied() else{return vec![]};let end=if i+1==s.pages.len(){i32::MAX}else{r.max};things::floats(s.edit).iter().filter(|f|f.cp>=r.min&&f.cp<end).map(|f|(f.cp,f.object.clone())).collect()}}

// ---- mouse and keyboard
fn drop_at(y:i32,top:i32,scroll:i32,step:i32,n:usize)->usize{(((y-top-8+scroll)+step/2).div_euclid(step)).clamp(0,n as i32) as usize}
unsafe fn on_list(hwnd:HWND,s:&State,x:i32,y:i32)->Option<usize>{unsafe{let (_,h,dpi)=logical_size(hwnd);let (x,y)=(x*96/dpi,y*96/dpi);let top=content_top(s);if !pages::live(s)||x<0||x>=list_width(s)||y<top||y>=h-STATUS{return None;}let i=(y-top-4+s.deck.as_ref()?.scroll).div_euclid(row(s));Some(if i>=0&&(i as usize)<s.pages.len(){i as usize}else{usize::MAX})}}
/// Mouse messages for the list and the choosing frame; true when they are used up.
pub(super) unsafe fn mouse(hwnd:HWND,p:*mut State,msg:u32,x:i32,y:i32)->bool{unsafe{
    let s=&mut *p;if s.deck.is_none(){return false;}
    match msg{
        WM_LBUTTONDOWN=>{let Some(i)=on_list(hwnd,s,x,y) else{return false};things::end_text(hwnd,s,true);if i<s.pages.len(){show_slide(hwnd,s,i);let d=s.deck.as_mut().unwrap();d.drag=Some(Drag{from:i,start:y,y,moved:false});SetCapture(hwnd);}SetFocus(s.edit);true}
        WM_MOUSEMOVE=>{let d=s.deck.as_mut().unwrap();if let Some(g)=&mut d.drag{g.y=y;if (y-g.start).abs()>6{g.moved=true;}if g.moved{let (_,h,dpi)=logical_size(hwnd);let ly=y*96/dpi;let top=content_top(s);let d=s.deck.as_mut().unwrap();if ly<top+20{d.scroll-=16;}else if ly>h-STATUS-20{d.scroll+=16;}InvalidateRect(hwnd,null(),0);}return true;}if let Some(b)=&mut d.band{b.2=x;b.3=y;InvalidateRect(s.edit,null(),0);return true;}false}
        WM_LBUTTONUP=>{let d=s.deck.as_mut().unwrap();if let Some(g)=d.drag.take(){ReleaseCapture();if g.moved{let (_,_,dpi)=logical_size(hwnd);let scroll=s.deck.as_ref().unwrap().scroll;let to=drop_at(y*96/dpi,content_top(s),scroll,row(s),s.pages.len());if to!=g.from&&to!=g.from+1{let r=rebuild(hwnd,s,|v|{let q=v.remove(g.from);let to=if to>g.from{to-1}else{to};v.insert(to,q);std::result::Result::Ok(to)});if let Err(e)=r{s.status=e.to_string();}}}InvalidateRect(hwnd,null(),0);return true;}
            if let Some((a,b,c,e))=d.band.take(){ReleaseCapture();let (l,t,r,z)=(a.min(c),b.min(e),a.max(c),b.max(e));let i=s.view.active;if let Some((left,top,k))=pages::sheet_place(hwnd,s,i)&&r-l>4{let v:Vec<i32>=objects_on(s,i).into_iter().filter(|(_,o)|{let (x,y)=(left+o.place.x as f32*k,top+o.place.y as f32*k);x>=l as f32&&y>=t as f32&&x+o.w as f32*k<=r as f32&&y+o.h as f32*k<=z as f32}).map(|v|v.0).collect();choose(hwnd,s,&v);}InvalidateRect(s.edit,null(),0);return true;}false}
        WM_CAPTURECHANGED=>{let d=s.deck.as_mut().unwrap();d.drag=None;d.band=None;false}
        WM_RBUTTONUP=>{let Some(i)=on_list(hwnd,s,x,y) else{return false};if i<s.pages.len(){show_slide(hwnd,s,i);}list_menu(hwnd,p);true}
        _=>false}
}}
/// A press beside all objects.
pub(super) unsafe fn empty_press(hwnd:HWND,s:&mut State,x:i32,y:i32){unsafe{let at=s.pages.get(s.view.active).map_or(0,|p|p.min);select_range(s.edit,at,at);SetFocus(s.edit);pages::sync(hwnd,s,false);if let Some(d)=&mut s.deck{d.band=Some((x,y,x,y));}SetCapture(hwnd);}}
pub(super) unsafe fn overlay(dc:HDC,s:&State,dx:i32,dy:i32){unsafe{if let Some((a,b,c,d))=s.deck.as_ref().and_then(|d|d.band)&&((a-c).abs()>4||(b-d).abs()>4){let pen=CreatePen(PS_DOT,1,rgb(0x2b6cd4));let old=SelectObject(dc,pen);let br=SelectObject(dc,GetStockObject(NULL_BRUSH));SetBkMode(dc,TRANSPARENT as i32);Rectangle(dc,a.min(c)-dx,b.min(d)-dy,a.max(c)-dx,b.max(d)-dy);SelectObject(dc,br);SelectObject(dc,old);DeleteObject(pen);}}}
pub(super) unsafe fn wheel(hwnd:HWND,s:&mut State,delta:i32,lp:LPARAM)->bool{unsafe{
    if s.deck.is_none(){return false;}let mut q=POINT{x:lp as i16 as i32,y:(lp>>16) as i16 as i32};ScreenToClient(hwnd,&mut q);if on_list(hwnd,s,q.x,q.y).is_some(){s.deck.as_mut().unwrap().scroll-=delta*2/3;InvalidateRect(hwnd,null(),0);return true;}
    if s.zoom==0&&things::text_edit(s).is_none(){let n=s.pages.len() as i32;let to=(s.view.active as i32-delta.signum()).clamp(0,n-1);if to!=s.view.active as i32{show_slide(hwnd,s,to as usize);}return true;}false
}}
pub(super) unsafe fn show_slide(hwnd:HWND,s:&mut State,i:usize){unsafe{things::end_text(hwnd,s,true);ensure_pages(s);let i=i.min(s.pages.len().saturating_sub(1));keep_notes(hwnd,s);pages::go_to_sheet(hwnd,s,i);pages::sync(hwnd,s,false);follow(hwnd,s);InvalidateRect(hwnd,null(),0);}}
pub(super) unsafe fn choose(hwnd:HWND,s:&mut State,v:&[i32]){unsafe{if s.book.is_some(){return sheets::choose(hwnd,s,v);}let Some(first)=v.first() else{return};select_range(s.edit,*first,*first+1);pages::sync(hwnd,s,false);things::refresh(hwnd,s);s.things.more=v[1..].to_vec();if v.len()>1{s.status=format!("{} objects selected",v.len());}things::repaint(hwnd,s);}}
pub(super) unsafe fn key(hwnd:HWND,p:*mut State,msg:u32,wp:usize)->bool{unsafe{
    let s=&mut *p;if s.deck.is_none(){return false;}let ctrl=GetKeyState(VK_CONTROL as i32)<0;let shift=GetKeyState(VK_SHIFT as i32)<0;let picked=s.things.pick.is_some();
    if msg==WM_CHAR{if !ctrl&&picked{things::key(hwnd,p,msg,wp);}return true;}if msg!=WM_KEYDOWN{return false;}
    let go=|c:Sl|{command(hwnd,p,Cmd::Sl(c));true};
    if ctrl{match wp as u8{b'M'|13=>return go(Sl::New),b'D'=>return if picked{double(hwnd,s);true}else{go(Sl::Copy)},b'A'=>{let v:Vec<i32>=objects_on(s,s.view.active).into_iter().map(|v|v.0).collect();choose(hwnd,s,&v);return true;},b'G'=>{command(hwnd,p,Cmd::Obj(if shift{things::Ob::Ungroup}else{things::Ob::Group}));return true;},_=>{}}
        if !picked{match wp as u16{VK_UP=>return go(Sl::Up),VK_DOWN=>return go(Sl::Down),VK_HOME=>{show_slide(hwnd,s,0);return true;},VK_END=>{show_slide(hwnd,s,usize::MAX);return true;},VK_LEFT|VK_RIGHT|VK_BACK|VK_DELETE=>return true,_=>{}}}else if matches!(wp as u16,VK_LEFT|VK_RIGHT|VK_UP|VK_DOWN){things::key(hwnd,p,msg,wp);return true;}
        return false;}
    let at=s.view.active;let n=s.pages.len();
    match wp as u16{VK_F5=>return go(if GetKeyState(VK_MENU as i32)<0{Sl::Presenter}else if shift{Sl::ShowHere}else{Sl::Show}),VK_PRIOR=>{show_slide(hwnd,s,at.saturating_sub(1));return true;},VK_NEXT=>{show_slide(hwnd,s,(at+1).min(n-1));return true;},
        VK_TAB=>{let v=objects_on(s,at);if !v.is_empty(){let k=s.things.pick.as_ref().and_then(|p|v.iter().position(|q|q.0==p.cp));let i=match k{None=>if shift{v.len()-1}else{0},Some(k)=>(k+if shift{v.len()-1}else{1})%v.len()};choose(hwnd,s,&[v[i].0]);}return true;},_=>{}}
    if picked{things::key(hwnd,p,msg,wp);return !matches!(wp as u16,VK_F3|VK_F4|VK_F11);}
    match wp as u16{VK_LEFT|VK_UP=>{show_slide(hwnd,s,at.saturating_sub(1));true},VK_RIGHT|VK_DOWN=>{show_slide(hwnd,s,(at+1).min(n-1));true},VK_HOME=>{show_slide(hwnd,s,0);true},VK_END=>{show_slide(hwnd,s,n-1);true},VK_DELETE|VK_BACK=>go(Sl::Delete),VK_RETURN=>go(Sl::New),VK_ESCAPE=>{things::key(hwnd,p,msg,wp);true},VK_F3|VK_F4|VK_F11=>false,_=>true}
}}
unsafe fn double(hwnd:HWND,s:&mut State){unsafe{let list=chosen(s);if let Err(e)=add(hwnd,s,list,true){s.status=e.to_string();}}}
unsafe fn chosen(s:&State)->Vec<Object>{unsafe{let Some(p)=&s.things.pick else{return vec![]};objects_on(s,s.view.active).into_iter().filter(|v|v.0==p.cp||s.things.more.contains(&v.0)).map(|v|(*v.1).clone()).collect()}}
unsafe fn list_menu(hwnd:HWND,p:*mut State){unsafe{
    let s=&*p;let hidden=slide(s,s.view.active).is_some_and(|l|l.hidden);let list=[("New slide",Cmd::Sl(Sl::New)),("Duplicate slide",Cmd::Sl(Sl::Copy)),("Cut",Cmd::Cut),("Copy",Cmd::Copy),("Paste",Cmd::PasteText),("Layout",Cmd::Sl(Sl::Layout)),(if hidden{"Show in the slide show"}else{"Hide in the slide show"},Cmd::Sl(Sl::Hide)),("Move up",Cmd::Sl(Sl::Up)),("Move down",Cmd::Sl(Sl::Down)),("Delete slide",Cmd::Sl(Sl::Delete))];
    if let Some(n)=dropdown::simple(hwnd,&list.map(|v|v.0),None,Some(Cmd::Tab(99))){let e=(*p).edit;let at=selection(e).min;if matches!(list[n].1,Cmd::Cut|Cmd::Copy){select_range(e,at,at);pages::sync(hwnd,&mut *p,false);}command(hwnd,p,list[n].1);}
}}

// ---- commands
/// Colours and letters of this design for a new shape.
pub(super) unsafe fn suit(s:&State,q:&mut Shape){unsafe{let Some(l)=slide(s,s.view.active) else{return};let t=&l.theme;q.text.font=t.body.clone();q.text.size=36;let line=shapes::connector(&q.preset)||shapes::open(&q.preset);if q.preset=="textBox"{q.text.color=t.color(0);q.fill.on=false;q.line.on=false;q.text.align=0;q.text.valign=0;}else if line{q.line.color=t.color(4);q.line.width=6;}else{q.fill=Fill{on:true,color:t.color(4),..Fill::default()};q.line.on=false;q.text.color=0xffffff;}}}
/// The colour behind words that are being written.
pub(super) unsafe fn ground(s:&State)->u32{unsafe{let Some(l)=slide(s,s.view.active) else{return WHITE};match l.shown(){Back::Color(c)=>c,Back::Shade(a,b,_)=>blend(a,b,50),Back::Picture(_)=>l.theme.color(1)}}}
/// Put objects on this slide, in the first empty box that is meant for them when there is one.
unsafe fn add(hwnd:HWND,s:&mut State,list:Vec<Object>,aside:bool)->Res<()>{unsafe{
    if list.is_empty(){return ok();}let at=s.pages.get(s.view.active).map_or(0,|p|p.min);let there=objects_on(s,s.view.active);let mut z=there.iter().map(|o|o.1.place.z).max().unwrap_or(0).max(1024);let mut d=Document::from_text("");let n=list.len() as i32;
    for mut o in list{z+=1024;o.place.wrap=FRONT;o.place.z=z;o.tag.turn=0;if aside{let same=|o:&Object|there.iter().any(|q|q.1.place.x==o.place.x&&q.1.place.y==o.place.y);while same(&o){o.place.x+=240;o.place.y+=240;}}d.paragraphs[0].runs.push(Run{text:"\u{fffc}".into(),style:Style{size:2,image:Some(objects::image(o)?),..Style::default()}});}
    // Behind the anchors that are already there.
    let end=there.iter().map(|v|v.0+1).max().unwrap_or(at);things::change(hwnd,s,|s|{select_range(s.edit,end,end);insert_doc(s.edit,&d)?;select_range(s.edit,end,end+1);ok()})?;let v:Vec<i32>=(end..end+n).collect();choose(hwnd,s,&v);ok()
}}
pub(super) unsafe fn insert(hwnd:HWND,s:&mut State,mut o:Object)->Res<()>{unsafe{
    let (w,h)=(s.setup.width,s.setup.height);let want:&[&str]=match &o.kind{Kind::Picture(_)=>&["pic","obj","body"],Kind::Chart(_)=>&["chart","obj","body"],Kind::Group{layout,..} if layout=="table"=>&["tbl","obj","body"],Kind::Group{..}=>&["dgm","obj","body"],_=>&[]};
    let home=objects_on(s,s.view.active).into_iter().find(|v|want.contains(&v.1.tag.ph.as_str())&&v.1.shape().is_some_and(|q|q.text.text.trim().is_empty()));let area=home.as_ref().map_or((w/10,h/5,w*8/10,h*7/10),|v|(v.1.place.x,v.1.place.y,v.1.w,v.1.h));
    if home.is_some()&&matches!(o.kind,Kind::Chart(_)){(o.w,o.h)=(area.2,area.3);}else if matches!(&o.kind,Kind::Group{layout,..} if layout=="table"){o.w=area.2;}else{let grow=matches!(o.kind,Kind::Chart(_)|Kind::Group{..})||home.is_some();let k=(area.2 as f64/o.w as f64).min(area.3 as f64/o.h as f64);let k=if grow{k}else{k.min(1.0)};o.w=((o.w as f64*k) as i32).max(20);o.h=((o.h as f64*k) as i32).max(20);}
    o.place=Place{wrap:FRONT,x:area.0+(area.2-o.w)/2,y:if matches!(&o.kind,Kind::Group{layout,..} if layout=="table"){area.1}else{area.1+(area.3-o.h)/2},..Place::default()};
    if let Some((cp,old))=home{o.place.z=old.place.z;if !matches!(o.kind,Kind::Picture(_)){o.tag.ph=old.tag.ph.clone();o.tag.idx=old.tag.idx;if o.tag.ph=="body"{o.tag=Tag::default();}}return things::put(hwnd,s,cp,o);}add(hwnd,s,vec![o],true)
}}
fn picture(png:&[u8])->Res<Object>{let png=objects::to_png(png)?;let (w,h)=docx::pictures::dimensions(&png)?;std::result::Result::Ok(Object::new((w as i32*15).clamp(20,31000),(h as i32*15).clamp(20,31000),Kind::Picture(Picture{source:objects::keep(&png),crop:[0;4],light:0,contrast:0,gray:false,line:Line{on:false,..Line::default()},shape:String::new(),shadow:false})))}
pub(super) unsafe fn insert_file(hwnd:HWND,s:&mut State,path:&Path)->Res<()>{unsafe{if fs::metadata(path)?.len()>60*1024*1024{return Err(bad("Pictures can be up to 60 MB."));}let o=picture(&fs::read(path)?)?;insert(hwnd,s,o)}}
pub(super) unsafe fn paste(hwnd:HWND,s:&mut State)->Res<()>{unsafe{
    let n=GetClipboardSequenceNumber();let own=CLIP.with(|c|c.borrow().as_ref().filter(|v|v.0==n).map(|v|v.1.clone()));
    match own{Some(Clip::Objects(list))=>return add(hwnd,s,list,true),Some(Clip::Slides(from,list))=>{let d=s.deck.as_ref().ok_or_else(||bad("No slides"))?;let size=(s.setup.width,s.setup.height);let mut new=vec![];for (l,o) in list{new.push(if from.id==d.pack.id{(l,o)}else{moved(&from,&d.pack,size,l,o)?});}let at=s.view.active+1;return rebuild(hwnd,s,|v|{for (i,(l,o)) in new.into_iter().enumerate(){v.insert(at+i,para(l,o)?);}std::result::Result::Ok(at)});},None=>{}}
    if IsClipboardFormatAvailable(13)==0{let png=extras::clipboard_picture(s.edit)?;let o=picture(&png)?;return insert(hwnd,s,o);}
    let t=extras::clipboard_text(hwnd).unwrap_or_default().replace("\r\n","\n").replace('\r',"\n");let t=t.trim_end_matches('\n');if t.trim().is_empty(){return Err(bad("There is nothing to paste."));}let t:String=t.chars().take(20000).collect();
    if let Some((cp,o))=objects_on(s,s.view.active).into_iter().find(|v|matches!(v.1.tag.ph.as_str(),"obj"|"body")&&v.1.shape().is_some_and(|q|q.text.text.is_empty())){let mut o=(*o).clone();let mark=entry(&o.tag.hint).map_or(String::new(),|e|o.tag.hint.chars().take(e.0+e.1).collect());if let Some(q)=o.shape_mut(){q.text.text=t.lines().map(|l|if l.is_empty(){String::new()}else{format!("{mark}{l}")}).collect::<Vec<_>>().join("\n");}settle(&mut o);return things::put(hwnd,s,cp,o);}
    let mut q=Shape::named("textBox");suit(s,&mut q);q.text.text=t;q.text.grow=true;let mut o=Object::new(s.setup.width*6/10,400,Kind::Shape(q));o.h=crate::box_text::needed(&o).min(31680);o.place.x=(s.setup.width-o.w)/2;o.place.y=((s.setup.height-o.h)/2).max(0);add(hwnd,s,vec![o],true)
}}
/// Remember objects or a slide beside what the text control put on the clipboard.
unsafe fn copy(hwnd:HWND,s:&mut State){unsafe{
    let clip=if s.things.pick.is_some(){Clip::Objects(chosen(s))}else{let c=core(s.edit).unwrap().s.document();let one=parts(&c.paragraphs[s.view.active.min(c.paragraphs.len()-1)]);Clip::Slides(Box::new(s.deck.as_ref().unwrap().pack.clone()),vec![one])};
    let words=match &clip{Clip::Objects(v)=>v.iter().map(text_of).collect::<Vec<_>>().join("\n"),Clip::Slides(_,v)=>v.iter().flat_map(|v|v.1.iter().map(text_of)).filter(|t|!t.is_empty()).collect::<Vec<_>>().join("\n")};
    if !cfg!(test)&&OpenClipboard(hwnd)!=0{use windows_sys::Win32::System::Memory::*;EmptyClipboard();let v=wide(&if words.is_empty(){"\u{a0}".to_owned()}else{words.replace('\u{b}',"\n").replace('\n',"\r\n")});let m=GlobalAlloc(GMEM_MOVEABLE,v.len()*2);if !m.is_null(){let q=GlobalLock(m) as *mut u16;std::ptr::copy_nonoverlapping(v.as_ptr(),q,v.len());GlobalUnlock(m);if SetClipboardData(13,m).is_null(){GlobalFree(m);}}CloseClipboard();}
    let n=GetClipboardSequenceNumber();CLIP.with(|c|*c.borrow_mut()=Some((n,clip)));
}}
fn text_of(o:&Object)->String{match &o.kind{Kind::Shape(s)=>s.text.text.clone(),Kind::Group{parts,..}=>parts.iter().map(|p|p.shape.text.text.as_str()).filter(|t|!t.is_empty()).collect::<Vec<_>>().join("\n"),Kind::Equation(e)=>e.text.clone(),_=>String::new()}}
/// A slide from another file takes on the design of this one.
fn moved(from:&Pack,to:&Pack,size:(i32,i32),l:Slide,o:Vec<Object>)->Res<(Slide,Vec<Object>)>{
    let kind=pptx::layouts(from).into_iter().find(|v|v.0==l.layout).map_or((String::new(),String::new()),|v|(v.1,v.2));let list=pptx::layouts(to);let layout=list.iter().find(|v|v.1==kind.0).or_else(||list.iter().find(|v|!kind.1.is_empty()&&v.2==kind.1)).or_else(||list.iter().find(|v|v.2=="obj")).or(list.first()).ok_or_else(||bad("This presentation has no layouts."))?.0.clone();
    relaid(from,to,size,(Slide{part:String::new(),..l},o),&layout,true)
}
fn recolored(c:u32,a:&pptx::Theme,b:&pptx::Theme)->u32{(0..12).find(|i|a.color(*i)==c).map_or(c,|i|b.color(i))}
fn repaint_object(o:&mut Object,a:&pptx::Theme,b:&pptx::Theme){
    let one=|s:&mut Shape|{s.fill.color=recolored(s.fill.color,a,b);s.fill.to=s.fill.to.map(|c|recolored(c,a,b));s.line.color=recolored(s.line.color,a,b);s.text.restyle(|t|{t.color=recolored(t.color,a,b);if t.font==a.head{t.font=b.head.clone();}else if t.font==a.body{t.font=b.body.clone();}});};
    match &mut o.kind{Kind::Shape(s)=>one(s),Kind::Group{parts,..}=>for p in parts{one(&mut p.shape);if let Some(i)=&mut p.inner{repaint_object(i,a,b);}},Kind::Picture(p)=>p.line.color=recolored(p.line.color,a,b),Kind::Equation(e)=>e.color=recolored(e.color,a,b),_=>{}}
}
/// The same slide on another layout.
fn relaid(from:&Pack,to:&Pack,size:(i32,i32),(l,mut objects):(Slide,Vec<Object>),layout:&str,design:bool)->Res<(Slide,Vec<Object>)>{
    let old=pptx::stage(from,&l.layout,size.0,size.1)?;let new=pptx::stage(to,layout,size.0,size.1)?;let mut free:Vec<Object>=new.holders.clone();
    if design{for o in &mut objects{repaint_object(o,&l.theme,&new.theme);}}
    let mut out=vec![];for mut o in objects{let k=pptx::kind_name(&o.tag.ph);if o.tag.ph.is_empty(){out.push(o);continue;}let empty=o.shape().is_some_and(|s|s.text.text.trim().is_empty());
        let i=free.iter().position(|h|h.tag.ph==o.tag.ph&&h.tag.idx==o.tag.idx).or_else(||free.iter().position(|h|pptx::kind_name(&h.tag.ph)==k));let Some(i)=i else{if !empty{o.tag.ph.clear();o.tag.idx=0;o.tag.hint.clear();out.push(o);}continue};
        let h=free.remove(i);if empty{out.push(Object{place:Place{z:o.place.z,..h.place.clone()},..h});continue;}
        let was=old.holders.iter().find(|h|h.tag.ph==o.tag.ph&&h.tag.idx==o.tag.idx);if let (Some(a),Some(b))=(was.and_then(|h|h.shape()),h.shape()){let (a,b)=(a.text.clone(),b.text.clone());let (af,ac)=if design{(new.theme.head.clone(),recolored(a.color,&l.theme,&new.theme))}else{(a.font.clone(),a.color)};let _=af;let now=if o.tag.full>0{o.shape().map_or(1.0,|s|s.text.size as f32/o.tag.full as f32)}else{1.0};let k=b.size as f32/a.size.max(1) as f32/if now<1.0{now}else{1.0};
            if let Some(s)=o.shape_mut(){s.text.restyle(|t|{t.size=((t.size as f32*k).round() as u16).clamp(2,1600);if t.color==ac||t.color==a.color{t.color=b.color;}if design||t.font==a.font{t.font=b.font.clone();}});s.text.valign=b.valign;if s.text.paras.is_empty()&&(s.text.align==a.align){s.text.align=b.align;}}}
        let chart=!matches!(o.kind,Kind::Shape(_));if chart{let k=(h.w as f64/o.w as f64).min(h.h as f64/o.h as f64);if matches!(o.kind,Kind::Chart(_)){(o.w,o.h)=(h.w,h.h);}else{o.w=(o.w as f64*k) as i32;o.h=(o.h as f64*k) as i32;}}else{(o.w,o.h)=(h.w,h.h);}
        o.place=Place{z:o.place.z,..h.place.clone()};o.tag.ph=h.tag.ph.clone();o.tag.idx=h.tag.idx;o.tag.hint=h.tag.hint.clone();o.tag.full=h.tag.full;settle(&mut o);out.push(o);}
    let mut z=out.iter().map(|o|o.place.z).max().unwrap_or(0);for mut h in free.into_iter().filter(|h|!matches!(h.tag.ph.as_str(),"dt"|"ftr"|"sldNum")){z+=1024;h.place.z=z;out.push(h);}
    let mut l=Slide{layout:layout.into(),back:new.back,art:new.art.clone(),theme:new.theme.clone(),..l};l.dress(size.0,size.1);std::result::Result::Ok((l,out))
}
/// Words of a box that must not grow become smaller until they fit.
pub(super) fn settle(o:&mut Object){let full=o.tag.full as f32;if full<=0.0{return;}let Some(t)=o.shape().map(|s|s.text.clone()) else{return};if t.text.is_empty(){if let Some(s)=o.shape_mut(){s.text.size=o_full(full);}return;}let first=t.looks()[0].size.max(1) as f32;let up=if (t.size as f32)<full&&first<=t.size as f32{full/t.size as f32}else{1.0};let mut k=1.0f32;loop{let mut q=t.clone();q.restyle(|s|s.size=((s.size as f32*up*k).round() as u16).max(8));if let Some(s)=o.shape_mut(){s.text=q;}if k<0.35||crate::box_text::needed(o)<=o.h{return;}k-=0.05;}}
fn o_full(v:f32)->u16{v as u16}
unsafe fn pick_layout(hwnd:HWND,s:&State,cmd:Cmd)->Option<String>{unsafe{
    let d=s.deck.as_ref()?;let all=pptx::layouts(&d.pack);let now=slide(s,s.view.active)?.layout.clone();let master=pptx::master_of(&d.pack,&now);let list:Vec<_>=all.iter().filter(|v|pptx::master_of(&d.pack,&v.0)==master).collect();let list=if list.is_empty(){all.iter().collect()}else{list};let names:Vec<&str>=list.iter().map(|v|v.1.as_str()).collect();dropdown::simple(hwnd,&names,list.iter().position(|v|v.0==now),Some(cmd)).map(|n|list[n].0.clone())
}}
/// The layout a new slide after this one should have.
unsafe fn next_layout(s:&State)->Option<String>{unsafe{let d=s.deck.as_ref()?;let now=slide(s,s.view.active)?.layout.clone();let all=pptx::layouts(&d.pack);let kind=all.iter().find(|v|v.0==now).map_or("",|v|v.2.as_str());if !matches!(kind,"title"|"secHead"){return Some(now);}let m=pptx::master_of(&d.pack,&now);all.iter().find(|v|v.2=="obj"&&pptx::master_of(&d.pack,&v.0)==m).map(|v|v.0.clone()).or(Some(now))}}
/// The shape of the slide: every place on layouts and masters is stretched along.
unsafe fn resize(hwnd:HWND,s:&mut State,to:(i32,i32))->Res<()>{unsafe{
    let was=(s.setup.width,s.setup.height);if was==to{return ok();}let (kx,ky)=(to.0 as f64/was.0 as f64,to.1 as f64/was.1 as f64);let k=kx.min(ky);things::end_text(hwnd,s,true);keep_notes(hwnd,s);let list:Vec<(Slide,Vec<Object>)>=core(s.edit).unwrap().s.document().paragraphs.iter().map(parts).collect();let mut pack=s.deck.as_ref().unwrap().pack.clone();pptx::stretch(&mut pack,kx,ky)?;
    let mut out=vec![];for (mut l,mut v) in list{let st=pptx::stage(&pack,&l.layout,to.0,to.1)?;l.back=st.back;if !l.art.is_empty(){l.art=st.art.clone();}l.dress(to.0,to.1);for o in &mut v{let free=o.tag.ph.is_empty();let (w,h)=(o.w,o.h);if free&&!matches!(o.kind,Kind::Shape(_))||o.rot!=0.0||!matches!(o.kind,Kind::Shape(_)|Kind::Chart(_)){o.w=((w as f64*k) as i32).max(1);o.h=((h as f64*k) as i32).max(1);}else{o.w=((w as f64*kx) as i32).max(1);o.h=((h as f64*ky) as i32).max(1);}o.place.x=(((o.place.x as f64+w as f64/2.0)*kx)-o.w as f64/2.0) as i32;o.place.y=(((o.place.y as f64+h as f64/2.0)*ky)-o.h as f64/2.0) as i32;settle(o);}out.push((l,v));}
    let d=document(out)?;s.setup.width=to.0;s.setup.height=to.1;s.deck.as_mut().unwrap().pack=pack;s.deck.as_mut().unwrap().thumbs.clear();let at=s.view.active;things::change(hwnd,s,|s|{if let Some(c)=core(s.edit){c.refill(&d,0);}control::report(s.edit);ok()})?;send(s.edit,EM_EMPTYUNDOBUFFER,0,0);s.pages.clear();show_slide(hwnd,s,at);ok()
}}
unsafe fn footer(hwnd:HWND,s:&mut State)->Res<()>{unsafe{
    let now=|k:&str|{let v=(0..s.pages.len()).flat_map(|i|objects_on(s,i)).find(|o|o.1.tag.ph==k);v.map(|o|text_of(&o.1))};let Some(v)=forms::ask(hwnd,"Footer and slide numbers","On every slide of this presentation. Leave a line empty to remove it.",&[Field::Line("Footer",now("ftr").unwrap_or_default()),Field::Line("Date",now("dt").unwrap_or_default()),Field::Check("Slide numbers",now("sldNum").is_some()),Field::Check("Not on title slides",true)]) else{return ok()};
    let pack=s.deck.as_ref().unwrap().pack.clone();let size=(s.setup.width,s.setup.height);let titles:Vec<String>=pptx::layouts(&pack).into_iter().filter(|l|l.2=="title").map(|l|l.0).collect();let at=s.view.active;let mut missing=false;
    rebuild(hwnd,s,|list|{for p in list.iter_mut(){let (l,mut o)=parts(p);o.retain(|o|!matches!(o.tag.ph.as_str(),"ftr"|"dt"|"sldNum"));if !(v[3]=="1"&&titles.contains(&l.layout)){let st=pptx::stage(&pack,&l.layout,size.0,size.1)?;let mut z=o.iter().map(|o|o.place.z).max().unwrap_or(0);
        for (k,t) in [("ftr",v[0].trim()),("dt",v[1].trim()),("sldNum",if v[2]=="1"{"1"}else{""})]{if t.is_empty(){continue;}let Some(h)=st.holders.iter().find(|h|h.tag.ph==k) else{missing=true;continue};let mut h=h.clone();if let Some(q)=h.shape_mut(){q.text.text=t.into();}z+=1024;h.place.z=z;o.push(h);}}*p=para(l,o)?;}std::result::Result::Ok(at)})?;
    s.status=if missing{"Some layouts of this file have no place for a footer; those slides stay as they are.".into()}else{"Footer updated on all slides.".into()};ok()
}}
unsafe fn background(hwnd:HWND,s:&mut State)->Res<()>{unsafe{
    let cmd=Cmd::Sl(Sl::Back);let i=s.view.active;let Some(l)=slide(s,i) else{return ok()};let now=match l.shown(){Back::Color(c)=>Some(c),Back::Shade(a,..)=>Some(a),_=>None};let all=s.pages.len();
    let own=match dropdown::tint(hwnd,cmd,"As in the design",now,&["Gradient","Picture","Use this for all slides"]){None=>return ok(),Some(dropdown::Tint::None)=>None,Some(dropdown::Tint::Color(c))=>Some(Back::Color(c)),
        Some(dropdown::Tint::Extra(0))=>{let from=now.unwrap_or(l.theme.color(4));let Some(n)=dropdown::simple(hwnd,&["Lighter downwards","Darker downwards","Darker to the right","Into the main colour"],None,Some(cmd)) else{return ok()};Some(match n{0=>Back::Shade(from,blend(from,WHITE,45),90),1=>Back::Shade(from,blend(from,0,35),90),2=>Back::Shade(from,blend(from,0,35),0),_=>Back::Shade(from,l.theme.color(4),45)})},
        Some(dropdown::Tint::Extra(1))=>{let Some(path)=picture_dialog(hwnd) else{return ok()};Some(Back::Picture(objects::keep(&objects::to_png(&fs::read(path)?)?)))},
        Some(_)=>{let own=l.own;alter(hwnd,s,0..all,|q|q.own=own);s.status="Every slide has this background now.".into();return ok();}};
    alter(hwnd,s,i..i+1,|q|q.own=own);ok()
}}
/// Pictures of the ready-made designs, side by side in a menu.
unsafe fn restyle(hwnd:HWND,s:&mut State,n:usize)->Res<()>{unsafe{
    let size=(s.setup.width,s.setup.height);let old=s.deck.as_ref().unwrap().pack.clone();let mut pack=old.clone();let new=pptx::add_design(&mut pack,&DESIGNS[n.min(DESIGNS.len()-1)],size.0,size.1)?;let kinds:HashMap<String,String>=pptx::layouts(&old).into_iter().map(|l|(l.0,l.2)).collect();let at=s.view.active;
    let part=|k:&str|new.iter().find(|v|v.0==k).or_else(||new.iter().find(|v|v.0=="obj")).map(|v|v.1.clone()).unwrap_or_default();let to=pack.clone();
    s.deck.as_mut().unwrap().pack=pack;rebuild(hwnd,s,|list|{for p in list.iter_mut(){let one=parts(p);let k=kinds.get(&one.0.layout).cloned().unwrap_or_default();let (mut l,o)=relaid(&old,&to,size,one,&part(&k),true)?;if matches!(l.own,Some(Back::Color(_)|Back::Shade(..))){l.own=None;l.dress(size.0,size.1);}*p=para(l,o)?;}std::result::Result::Ok(at)})?;
    s.status=format!("Design \u{201c}{}\u{201d} is used for every slide.",DESIGNS[n].name);ok()
}}
/// Bullets, numbers and depth for whole boxes.
fn relist(t:&mut Text,how:usize){
    let looks=t.looks();let mut each=looks.iter().flat_map(|s|std::iter::repeat_n(s.clone(),s.len));let mut last=looks[0].clone();let mut spans:Vec<Span>=vec![];let mut text=String::new();let mut no=[0u32;10];let lines:Vec<String>=t.text.split('\n').map(str::to_owned).collect();
    for (n,l) in lines.iter().enumerate(){let e=entry(l);let (lvl,skip)=e.map_or((0,0),|e|(e.0,e.0+e.1));let old:String=l.chars().take(skip).collect();let all:Vec<(char,Span)>=l.chars().map(|c|{let s=each.next().unwrap_or_else(||last.clone());last=s.clone();(c,s)}).collect();each.next();let body:Vec<_>=all.into_iter().skip(skip).collect();
        let lvl=match how{3=>if e.is_some(){(lvl+1).min(8)}else{0},4=>lvl.saturating_sub(1),_=>lvl};let mark=if body.is_empty(){String::new()}else{match how{0=>format!("{}\u{2022}\t","\t".repeat(lvl)),1=>{no[lvl]+=1;for x in &mut no[lvl+1..]{*x=0;}format!("{}{}.\t","\t".repeat(lvl),no[lvl])},2=>String::new(),_=>{let m=old.trim_start_matches('\t');if m.is_empty(){"\u{2022}\t".to_owned()}else{format!("{}{m}","\t".repeat(lvl))}}}};
        let first=body.first().map_or(last.clone(),|b|b.1.clone());if n>0{text.push('\n');spans.push(Span{len:1,..first.clone()});}if !mark.is_empty(){spans.push(Span{len:mark.chars().count(),underline:false,strike:false,..first});text+=&mark;}for (c,s) in body{text.push(c);spans.push(Span{len:1,..s});}}
    t.text=text;if !t.text.is_empty(){t.set_looks(spans);}t.raw.clear();
}
unsafe fn shape_text(hwnd:HWND,s:&mut State,f:impl Fn(&mut Text)){unsafe{let Some(k)=s.things.pick.clone() else{s.status="Select a text box first.".into();return};let mut o=(*k.object).clone();match &mut o.kind{Kind::Shape(q)=>f(&mut q.text),Kind::Group{parts,..}=>for p in parts{f(&mut p.shape.text);},_=>{}}settle(&mut o);if let Err(e)=things::put(hwnd,s,k.cp,o){s.status=e.to_string();}}}
fn effects(s:&[(i32,Arc<Object>)])->Vec<Vec<(i32,Arc<Object>)>>{let mut v:Vec<_>=s.iter().filter(|o|o.1.tag.turn>0&&o.1.tag.effect>0).cloned().collect();v.sort_by_key(|o|o.1.tag.turn);let mut out:Vec<Vec<_>>=vec![];for q in v{if q.1.tag.with&&!out.is_empty(){out.last_mut().unwrap().push(q);}else{out.push(vec![q]);}}out}
/// Change how the chosen objects appear. `f` gets the order of all objects that do.
unsafe fn appear(hwnd:HWND,s:&mut State,f:impl FnOnce(&mut Vec<(i32,Tag)>,&[i32])){unsafe{
    let Some(k)=s.things.pick.as_ref() else{s.status="Select the object that should appear first.".into();return};let mut chosen=vec![k.cp];chosen.extend(&s.things.more);let here=objects_on(s,s.view.active);let mut order:Vec<(i32,Tag)>=here.iter().filter(|o|o.1.tag.turn>0).map(|o|(o.0,o.1.tag.clone())).collect();order.sort_by_key(|o|o.1.turn);f(&mut order,&chosen);if let Some(o)=order.first_mut(){o.1.with=false;}
    let first=chosen[0];let held=chosen.clone();let r=many(hwnd,s,here.iter().filter_map(|(cp,o)|{let at=order.iter().position(|q|q.0==*cp);let (turn,effect,with)=at.map_or((0,0,false),|i|(i as u16+1,order[i].1.effect,order[i].1.with));if (o.tag.turn,o.tag.effect,o.tag.with)==(turn,effect,with){return None;}let mut o=(**o).clone();(o.tag.turn,o.tag.effect,o.tag.with)=(turn,effect,with);Some((*cp,o))}).collect());
    let _=first;choose(hwnd,s,&held);if let Err(e)=r{s.status=e.to_string();}
}}
/// Replace several objects as one step.
pub(super) unsafe fn many(hwnd:HWND,s:&mut State,list:Vec<(i32,Object)>)->Res<()>{unsafe{
    if list.is_empty(){return ok();}if s.book.is_some(){return sheets::put(hwnd,s,list);}let mut v=vec![];for (cp,o) in list{v.push((cp,objects::image(o)?));}things::change(hwnd,s,|s|{if let Some(c)=core(s.edit){let sel=(c.anchor,c.active);c.step(false,|c|for (cp,i) in v{if c.s.units.get(cp as usize)==Some(&65532){c.replace_object(cp as usize,i);}});(c.anchor,c.active)=sel;}control::report(s.edit);ok()})
}}
unsafe fn act(hwnd:HWND,p:*mut State,c:Sl)->Res<()>{unsafe{
    let s=&mut *p;let i=s.view.active;let n=s.pages.len();let size=(s.setup.width,s.setup.height);
    match c{
        Sl::Pick(i)=>show_slide(hwnd,s,i),
        Sl::New=>{let l=next_layout(s).ok_or_else(||bad("No layout"))?;let one=pptx::fresh(&s.deck.as_ref().unwrap().pack,&l,size.0,size.1)?;rebuild(hwnd,s,|v|{v.insert(i+1,para(one.0,one.1)?);std::result::Result::Ok(i+1)})?;}
        Sl::Copy=>rebuild(hwnd,s,|v|{let q=v[i].clone();v.insert(i+1,q);std::result::Result::Ok(i+1)})?,
        Sl::Delete=>{if n<2{return Err(bad("A presentation needs at least one slide."));}rebuild(hwnd,s,|v|{v.remove(i);std::result::Result::Ok(i.min(v.len()-1))})?;s.status="Slide deleted. Ctrl+Z brings it back.".into();}
        Sl::Up|Sl::Down=>{let to=if c==Sl::Up{i.wrapping_sub(1)}else{i+1};if to<n{rebuild(hwnd,s,|v|{v.swap(i,to);std::result::Result::Ok(to)})?;}}
        Sl::Layout=>{let Some(l)=pick_layout(hwnd,s,Cmd::Sl(c)) else{return ok()};let pack=s.deck.as_ref().unwrap().pack.clone();rebuild(hwnd,s,|v|{let (l,o)=relaid(&pack,&pack,size,parts(&v[i]),&l,false)?;v[i]=para(l,o)?;std::result::Result::Ok(i)})?;}
        Sl::Design(d)=>restyle(hwnd,s,d)?,Sl::Back=>background(hwnd,s)?,Sl::Footer=>footer(hwnd,s)?,
        Sl::Size=>{const Z:[(i32,i32);5]=[(19200,10800),(14400,10800),(16838,11906),(11906,16838),(17280,10800)];if let Some(n)=dropdown::simple(hwnd,&["Wide screen (16:9)","Standard (4:3)","A4 landscape","A4 portrait","16:10"],Z.iter().position(|z|*z==size),Some(Cmd::Sl(c))){resize(hwnd,s,Z[n])?;s.status="Slide size changed. The undo history starts again from here.".into();}}
        Sl::Notes=>{let d=s.deck.as_mut().unwrap();d.notes_open=!d.notes_open;let (on,e)=(d.notes_open,d.notes);super::layout(hwnd,s);follow(hwnd,s);if on{SetFocus(e);}else{SetFocus(s.edit);}}
        Sl::Show|Sl::ShowHere=>{keep_notes(hwnd,s);things::end_text(hwnd,s,true);show::start(hwnd,s,if c==Sl::Show{0}else{i});}
        Sl::Presenter=>{keep_notes(hwnd,s);things::end_text(hwnd,s,true);show::present(hwnd,s,i);}
        Sl::Turn(k)=>{alter(hwnd,s,i..i+1,|l|l.turn=k);s.status=if k==0{"This slide comes at once.".into()}else{format!("This slide comes with \u{201c}{}\u{201d}.",TURNS[k as usize%6])};show::sample(hwnd,s,i);}
        Sl::TurnAll=>{let Some(l)=slide(s,i) else{return ok()};alter(hwnd,s,0..n,|q|{q.turn=l.turn;q.auto=l.auto;});s.status="Used for every slide.".into();}
        Sl::Auto=>{let now=slide(s,i).map_or(0,|l|l.auto);let Some(v)=forms::ask(hwnd,"Go on by itself","Seconds until the next slide. Leave empty to wait for a click.",&[Field::Line("Seconds",if now>0{format!("{}",now as f32/1000.0)}else{String::new()})]) else{return ok()};let t=v[0].trim().replace(',',".");let ms=if t.is_empty(){0}else{(t.parse::<f32>().ok().filter(|v|(0.5..=3600.0).contains(v)).ok_or_else(||bad("Enter seconds from 0.5 to 3600."))?*1000.0) as u32};alter(hwnd,s,i..i+1,|l|l.auto=ms);}
        Sl::Hide=>{let off=!slide(s,i).is_some_and(|l|l.hidden);alter(hwnd,s,i..i+1,|l|l.hidden=off);s.status=if off{"Left out of the slide show."}else{"Part of the slide show again."}.into();}
        Sl::Effect(e)=>appear(hwnd,s,|v,k|{if e==0{v.retain(|q|!k.contains(&q.0));}else{for cp in k{match v.iter_mut().find(|q|q.0==*cp){Some(q)=>q.1.effect=e,None=>v.push((*cp,Tag{turn:1,effect:e,..Tag::default()}))}}}}),
        Sl::Clip(n)=>clips::act(hwnd,p,n)?,Sl::With=>appear(hwnd,s,|v,k|for q in v.iter_mut().filter(|q|k.contains(&q.0)){q.1.with=!q.1.with;}),
        Sl::Earlier=>appear(hwnd,s,|v,k|if let Some(i)=v.iter().position(|q|q.0==k[0]).filter(|i|*i>0){v.swap(i,i-1);}),Sl::Later=>appear(hwnd,s,|v,k|if let Some(i)=v.iter().position(|q|q.0==k[0]).filter(|i|*i+1<v.len()){v.swap(i,i+1);}),
    }ok()
}}
/// Commands that mean something else for slides. False leaves them to the document window.
pub(super) unsafe fn command_for(hwnd:HWND,p:*mut State,cmd:Cmd)->bool{unsafe{
    let s=&mut *p;let r=match cmd{
        Cmd::Sl(c)=>act(hwnd,p,c),Cmd::PageBreak|Cmd::BlankPage=>act(hwnd,p,Sl::New),Cmd::PageSetup=>act(hwnd,p,Sl::Size),Cmd::Header|Cmd::Footer|Cmd::PageParts=>act(hwnd,p,Sl::Footer),Cmd::Preview=>act(hwnd,p,Sl::ShowHere),
        Cmd::Copy=>{copy(hwnd,s);ok()}Cmd::Cut=>{copy(hwnd,s);if s.things.pick.is_some(){things::act(hwnd,p,things::Ob::Delete);ok()}else{act(hwnd,p,Sl::Delete)}}Cmd::PasteText=>paste(hwnd,s),
        Cmd::TextBox=>{things::new_shape(hwnd,p,"textBox");ok()}
        Cmd::Table=>match dropdown::table(hwnd){Some((r,c)) if r>0=>{let t=slide(s,s.view.active).unwrap_or_default();let o=table(&vec![vec![String::new();c as usize];r as usize],&t.theme,s.setup.width*8/10);insert(hwnd,s,o).map(|_|{s.status="Double-click the table to fill it in.".into();})},Some(_)=>Err(bad("Paste the text on the slide, or start with a new table.")),None=>ok()},
        Cmd::Picture=>match dropdown::picture(hwnd){Some(0)=>match picture_dialog(hwnd){Some(path)=>insert_file(hwnd,s,&path),None=>ok()},Some(_)=>extras::clipboard_picture(s.edit).and_then(|b|picture(&b)).and_then(|o|insert(hwnd,s,o)),None=>ok()},
        Cmd::Obj(things::Ob::Items) if s.things.pick.as_ref().is_some_and(|k|is_table(&k.object))=>edit_table(hwnd,s),
        Cmd::List=>{if s.things.pick.is_none(){Err(bad("Select a text box first."))}else{if let Some(n)=dropdown::simple(hwnd,&["Bullets","Numbers","No list","One level deeper","One level up"],None,Some(cmd)){shape_text(hwnd,s,|t|relist(t,n));}ok()}}
        Cmd::Spacing=>{if s.things.pick.is_none(){Err(bad("Select a text box first."))}else{if let Some(n)=dropdown::simple(hwnd,&["Lines at 90%","Single lines","1.15 lines","1.5 lines","Double lines","No space between paragraphs","6 pt between paragraphs","12 pt between paragraphs"],None,Some(cmd)){shape_text(hwnd,s,|t|if n<5{t.lead=[90,100,115,150,200][n]}else{t.gap=[0,120,240][n-5]});}ok()}}
        Cmd::FindNext|Cmd::ReplaceOne|Cmd::ReplaceAll=>{search(hwnd,s,cmd);ok()}Cmd::Find=>return false,
        Cmd::GoTo=>{let n=s.pages.len();if let Some(v)=forms::ask(hwnd,"Go to slide",&format!("1 to {n}"),&[Field::Line("Slide",(s.view.active+1).to_string())]){match v[0].trim().parse::<usize>(){std::result::Result::Ok(k) if (1..=n).contains(&k)=>{show_slide(hwnd,s,k-1);ok()},_=>Err(bad(&format!("Enter a slide from 1 to {n}.")))}}else{ok()}}
        Cmd::PrevPage=>{let i=s.view.active;show_slide(hwnd,s,i.saturating_sub(1));ok()}Cmd::NextPage=>{let i=s.view.active;show_slide(hwnd,s,i+1);ok()}
        Cmd::Spell|Cmd::Grammar=>proof(hwnd,s,cmd==Cmd::Spell),
        Cmd::Symbol=>{if let Some(e)=things::text_edit(s){if let Some(n)=popup(hwnd,review::SYMBOLS){review::symbol(e,n);}ok()}else{Err(bad("Click into a text box first."))}}
        Cmd::Pdf=>{things::end_text(hwnd,s,true);return false;}Cmd::Print|Cmd::Save|Cmd::SaveAs|Cmd::Undo|Cmd::Redo=>{things::end_text(hwnd,s,true);return false;}
        Cmd::Bold|Cmd::Italic|Cmd::Underline|Cmd::Strike|Cmd::Font|Cmd::Size|Cmd::Color|Cmd::Left|Cmd::Center|Cmd::Right|Cmd::Justify=>Err(bad("Select a text box first, or click into its words.")),
        Cmd::Para(_)|Cmd::Head(_)|Cmd::Across|Cmd::Ruler|Cmd::Outline|Cmd::StylePanel|Cmd::StylePick(_)|Cmd::StyleCapture|Cmd::StyleReset|Cmd::Columns|Cmd::Breaks|Cmd::Contents|Cmd::Note|Cmd::Citation|Cmd::Caption|Cmd::Comment|Cmd::Track|Cmd::TrackAccept|Cmd::TrackReject|Cmd::Changes|Cmd::Compare|Cmd::MailMerge|Cmd::Envelope|Cmd::Watermark|Cmd::Form|Cmd::Tick|Cmd::DateTime|Cmd::SortText|Cmd::Case|Cmd::Flow|Cmd::Indent|Cmd::Position|Cmd::Effects|Cmd::ClearFormat|Cmd::Painter|Cmd::Link|Cmd::LinkApply|Cmd::LinkOpen|Cmd::WordCount|Cmd::Grid(_)|Cmd::Aloud|Cmd::TemplateSave=>Err(bad("This tool is for documents.")),
        _=>return false};
    if let Err(e)=r{(*p).status=e.to_string();}if IsWindow(hwnd)!=0{InvalidateRect(hwnd,null(),0);InvalidateRect((*p).edit,null(),0);}true
}}
/// The words of a slide, box by box.
unsafe fn words_on(s:&State,i:usize)->Vec<(i32,usize,String)>{unsafe{let mut v=vec![];for (cp,o) in objects_on(s,i){match &o.kind{Kind::Shape(q)=>v.push((cp,0,q.text.text.clone())),Kind::Group{parts,..}=>v.extend(parts.iter().enumerate().map(|(k,p)|(cp,k,p.shape.text.text.clone()))),_=>{}}}v.retain(|t|!t.2.trim().is_empty());v}}
pub(super) unsafe fn plain(s:&State)->String{unsafe{let mut o=String::new();for i in 0..s.pages.len(){o+=&format!("Slide {}\r\n",i+1);for (_,_,t) in words_on(s,i){o+=&t.replace(['\n','\u{b}'],"\r\n");o+="\r\n";}o+="\r\n";}o}}
/// Check the words of all slides and offer corrections.
unsafe fn proof(hwnd:HWND,s:&mut State,spell:bool)->Res<()>{unsafe{
    let mut all:Vec<u16>=vec![];let mut places=vec![];for i in 0..s.pages.len(){for (cp,part,t) in words_on(s,i){let u:Vec<u16>=t.encode_utf16().map(|u|if u==10||u==11{13}else{u}).collect();places.push((all.len(),u.len(),i,cp,part));all.extend(u);all.extend([13,13]);}}
    let found=if spell{let Some(n)=popup(hwnd,&["English (Australia)","English (United Kingdom)","English (United States)"]) else{return ok()};advanced::spelling(&all,["en-AU","en-GB","en-US"][n])?}else{advanced::grammar(&all)};
    let found:Vec<_>=found.into_iter().filter_map(|i|places.iter().find(|p|i.start>=p.0&&i.start+i.len<=p.0+p.1).copied().map(|p|(i,p))).collect();if found.is_empty(){s.status=if spell{"No spelling issues found."}else{"No repeated words or spaces found."}.into();return ok();}
    let Some(n)=popup(hwnd,&found.iter().map(|v|v.0.label.as_str()).collect::<Vec<_>>()) else{return ok()};let (issue,(from,len,i,cp,part))=&found[n];if *i!=s.view.active{show_slide(hwnd,s,*i);}choose(hwnd,s,&[*cp]);
    let mut list:Vec<String>=issue.suggestions.iter().map(|v|if v.is_empty(){"Delete it".into()}else{format!("Replace with: {v}")}).collect();list.push("Leave unchanged".into());let Some(n)=popup(hwnd,&list.iter().map(String::as_str).collect::<Vec<_>>()) else{return ok()};let Some(to)=issue.suggestions.get(n) else{return ok()};
    let chars=|a:usize,b:usize|String::from_utf16_lossy(&all[a..b]).chars().count();let (a,b)=(chars(*from,issue.start),chars(issue.start,issue.start+issue.len));let _=len;let Some(k)=s.things.pick.clone() else{return ok()};let mut o=(*k.object).clone();
    match &mut o.kind{Kind::Shape(q)=>swap(&mut q.text,a,b,to),Kind::Group{parts,..}=>if let Some(p)=parts.get_mut(*part){swap(&mut p.shape.text,a,b,to)},_=>{}}settle(&mut o);things::put(hwnd,s,k.cp,o)?;s.status="Correction applied. Run the check again for the rest.".into();ok()
}}
/// Other words in place of some characters, in the look of the first of them.
fn swap(t:&mut Text,at:usize,len:usize,to:&str){
    let looks=t.looks();let mut each=looks.iter().flat_map(|s|std::iter::repeat_n(s,s.len));let mut v:Vec<(char,Span)>=t.text.chars().map(|c|(c,Span{len:1,..each.next().unwrap_or(&looks[0]).clone()})).collect();if at+len>v.len(){return;}let look=v.get(at).map_or_else(||Span{len:1,..looks[0].clone()},|v|v.1.clone());
    v.splice(at..at+len,to.chars().map(|c|(c,look.clone())));t.text=v.iter().map(|v|v.0).collect();if !v.is_empty(){t.set_looks(v.into_iter().map(|v|v.1).collect());}t.raw.clear();
}
/// Find words in all boxes, starting behind the selected one.
unsafe fn search(hwnd:HWND,s:&mut State,cmd:Cmd){unsafe{
    let read=|h|{let q=query(h);String::from_utf16_lossy(&q[..q.len()-1])};let (q,to)=(read(s.find),read(s.replace));if q.is_empty(){s.status="Enter text to find.".into();return;}let case=s.find_flags&4!=0;let whole=s.find_flags&2!=0;
    let places=|t:&str|->Vec<usize>{let low=|c:char|if case{c}else{c.to_lowercase().next().unwrap_or(c)};let t:Vec<char>=t.chars().map(low).collect();let q:Vec<char>=q.chars().map(low).collect();let mut v=vec![];let mut i=0;while i+q.len()<=t.len(){let edge=|k:Option<&char>|k.is_none_or(|c|!c.is_alphanumeric());if t[i..i+q.len()]==q[..]&&(!whole||edge(i.checked_sub(1).and_then(|k|t.get(k)))&&edge(t.get(i+q.len()))){v.push(i);i+=q.len();}else{i+=1;}}v};
    let count=|o:&Object|match &o.kind{Kind::Shape(q)=>places(&q.text.text).len(),Kind::Group{parts,..}=>parts.iter().map(|p|places(&p.shape.text.text).len()).sum(),_=>0};let list:Vec<(i32,Arc<Object>,usize)>=(0..s.pages.len()).flat_map(|i|objects_on(s,i).into_iter().map(move|o|(o.0,o.1,i))).filter(|o|count(&o.1)>0).collect();
    let put=|o:&Object|{let len=q.chars().count();let one=|t:&mut Text|{let at=places(&t.text);if at.is_empty(){return;}let looks=t.looks();let mut each=looks.iter().flat_map(|s|std::iter::repeat_n(s,s.len));let chars:Vec<(char,Span)>=t.text.chars().map(|c|(c,Span{len:1,..each.next().unwrap_or(&looks[0]).clone()})).collect();let mut out=vec![];let mut i=0;while i<chars.len(){if at.contains(&i){out.extend(to.chars().map(|c|(c,chars[i].1.clone())));i+=len;}else{out.push(chars[i].clone());i+=1;}}t.text=out.iter().map(|v|v.0).collect();if !out.is_empty(){t.set_looks(out.into_iter().map(|v|v.1).collect());}t.raw.clear();};let mut o=o.clone();match &mut o.kind{Kind::Shape(q)=>one(&mut q.text),Kind::Group{parts,..}=>for p in parts{one(&mut p.shape.text);},_=>{}}settle(&mut o);o};
    if list.is_empty(){s.status="No matches found.".into();return;}
    if cmd==Cmd::ReplaceAll{let n:usize=list.iter().map(|o|count(&o.1)).sum();let r=many(hwnd,s,list.iter().map(|o|(o.0,put(&o.1))).collect());s.status=match r{std::result::Result::Ok(())=>format!("Replaced {n} matches"),Err(e)=>e.to_string()};return;}
    let here=s.things.pick.as_ref().map(|k|k.cp);let from=here.unwrap_or_else(||s.pages.get(s.view.active).map_or(0,|p|p.min)-1);if cmd==Cmd::ReplaceOne&&let Some(o)=list.iter().find(|o|Some(o.0)==here){let new=put(&o.1);if let Err(e)=things::put(hwnd,s,o.0,new){s.status=e.to_string();return;}}
    let next=list.iter().filter(|o|cmd!=Cmd::ReplaceOne||Some(o.0)!=here).find(|o|o.0>from).or(list.first());if let Some(o)=next{if o.2!=s.view.active{show_slide(hwnd,s,o.2);}choose(hwnd,s,&[o.0]);s.status=format!("Found on slide {}.",o.2+1);}
}}

// ---- tables
pub(super) fn is_table(o:&Object)->bool{matches!(&o.kind,Kind::Group{layout,..} if layout=="table")}
/// A new table with a heading row in the colour of the design.
fn table(v:&[Vec<String>],t:&pptx::Theme,w:i32)->Object{
    let (rows,cols)=(v.len() as i32,v[0].len() as i32);let cw=w/cols;let rh=if rows>8{440}else{580};let mut parts=vec![];for (i,r) in v.iter().enumerate(){for (j,x) in r.iter().enumerate(){let mut q=Shape::named("rect");q.fill=Fill{on:true,color:if i==0{t.color(4)}else if i%2==1{blend(t.color(4),t.color(1),80)}else{blend(t.color(4),t.color(1),90)},..Fill::default()};q.line=Line{color:t.color(1),width:4,..Line::default()};q.text=Text{text:x.clone(),font:t.body.clone(),size:if rows>8{28}else{36},color:if i==0{WHITE}else{t.color(0)},bold:i==0,align:0,valign:1,lead:100,..Text::default()};parts.push(Part{x:j as i32*cw,y:i as i32*rh,w:cw,h:rh,rot:0.0,fh:false,fv:false,shape:q,inner:None});}}
    Object::new(cw*cols,rh*rows,Kind::Group{w:cw*cols,h:rh*rows,parts,layout:"table".into()})
}
fn lines_of(parts:&[Part])->(Vec<i32>,Vec<i32>){let f=|g:&dyn Fn(&Part)->[i32;2]|{let mut v:Vec<i32>=parts.iter().flat_map(g).collect();v.sort();v.dedup_by(|a,b|(*a-*b).abs()<8);v};(f(&|p|[p.x,p.x+p.w]),f(&|p|[p.y,p.y+p.h]))}
fn cell(x:&[i32],v:i32)->usize{(0..x.len()).min_by_key(|i|(x[*i]-v).abs()).unwrap_or(0)}
/// Rows as high as their words need.
pub(super) fn fit_table(o:&mut Object){
    let Kind::Group{w,h,parts,layout}=&mut o.kind else{return};if layout!="table"{return;}let (_,ys)=lines_of(parts);let mut high:Vec<i32>=ys.windows(2).map(|v|v[1]-v[0]).collect();
    for p in parts.iter(){let (a,b)=(cell(&ys,p.y),cell(&ys,p.y+p.h));if b==a+1{let q=Object::new(p.w,1,Kind::Shape(p.shape.clone()));high[a]=high[a].max(crate::box_text::needed(&q));}}
    let mut to=vec![0];for v in &high{to.push(to.last().unwrap()+v);}for p in parts.iter_mut(){let (a,b)=(cell(&ys,p.y),cell(&ys,p.y+p.h));p.y=to[a];p.h=to[b]-to[a];}let k=o.h as f64/(*h).max(1) as f64;*h=(*to.last().unwrap()).max(20);let _=w;o.h=((*h as f64*k) as i32).max(20);
}
unsafe fn edit_table(hwnd:HWND,s:&mut State)->Res<()>{unsafe{
    let k=s.things.pick.clone().ok_or_else(||bad("Select a table first."))?;let Kind::Group{w,parts,..}=&k.object.kind else{return ok()};let (xs,ys)=lines_of(parts);let (cols,rows)=(xs.len()-1,ys.len()-1);let mut data=vec![vec![String::new();cols];rows];let mut whole=true;for p in parts{let (i,j)=(cell(&ys,p.y),cell(&xs,p.x));data[i][j]=p.shape.text.text.replace(['\n','\u{b}']," ");whole&=cell(&ys,p.y+p.h)==i+1&&cell(&xs,p.x+p.w)==j+1;}
    let Some(new)=forms::sheet(hwnd,"Table",data.clone()) else{return ok()};let r=new.iter().rposition(|r|r.iter().any(|c|!c.trim().is_empty())).map_or(rows,|i|i+1);let c=new.iter().filter_map(|r|r.iter().rposition(|c|!c.trim().is_empty())).max().map_or(cols,|i|i+1);let (r,c)=(r.max(1),c.max(1));let (r,c)=(if r<rows&&new.len()>=rows{rows}else{r},if c<cols&&new.iter().any(|v|v.len()>=cols){cols}else{c});
    let text=|i:usize,j:usize|new.get(i).and_then(|v|v.get(j)).map_or("",|v|v.trim()).to_owned();let mut o=(*k.object).clone();
    if (r,c)==(rows,cols){if let Kind::Group{parts,..}=&mut o.kind{for p in parts{let (i,j)=(cell(&ys,p.y),cell(&xs,p.x));if text(i,j)!=data[i][j].trim(){let l=p.shape.text.looks().remove(0);p.shape.text.text=text(i,j);p.shape.text.spans.clear();p.shape.text.size=l.size;p.shape.text.color=l.color;p.shape.text.bold=l.bold;p.shape.text.font=l.font;}}}}
    else{if !whole{return Err(bad("Rows and columns of a table with merged cells cannot be added here."));}let find=|i:usize,j:usize|parts.iter().find(|p|cell(&ys,p.y)==i&&cell(&xs,p.x)==j);let cw=*w/c as i32;let mut list=vec![];for i in 0..r{for j in 0..c{let from=if i<rows{i}else{let back=rows-1-(i-rows+1)%2.min(rows.saturating_sub(1)).max(1);back.max((rows>1) as usize)};let Some(p)=find(from,j.min(cols-1)) else{continue};let mut p=p.clone();if i>=rows||j>=cols||text(i,j)!=data[i][j].trim(){let l=p.shape.text.looks().remove(0);p.shape.text.text=text(i,j);p.shape.text.spans.clear();p.shape.text.size=l.size;p.shape.text.color=l.color;p.shape.text.bold=l.bold;p.shape.text.font=l.font;}
            let rh=ys[1]-ys[0];p.x=if c==cols{xs[j]}else{j as i32*cw};p.w=if c==cols{xs[j+1]-xs[j]}else{cw};p.h=if i<rows{ys[i+1]-ys[i]}else{rh};p.y=if i<rows{ys[i]}else{ys[rows]+(i-rows) as i32*rh};list.push(p);}}
        let high=list.iter().map(|p|p.y+p.h).max().unwrap_or(20);let k=o.w as f64/(*w).max(1) as f64;let wide_=list.iter().map(|p|p.x+p.w).max().unwrap_or(20);o.w=(wide_ as f64*k) as i32;o.h=(high as f64*k) as i32;o.kind=Kind::Group{w:wide_,h:high,parts:list,layout:"table".into()};}
    fit_table(&mut o);things::put(hwnd,s,k.cp,o)
}}

// ---- pictures without a window
/// One slide as a picture, for the start screen and the list of designs.
pub(in crate::ui) unsafe fn cover(c:&Canvas,design:usize,x:i32,y:i32,w:i32,h:i32){unsafe{
    thread_local!{static KNOWN:std::cell::RefCell<HashMap<(usize,i32),Thumb>>=std::cell::RefCell::default();}let (pw,ph)=(c.s(w),c.s(h));
    KNOWN.with(|k|{let mut k=k.borrow_mut();if k.len()>60{k.clear();}if !k.contains_key(&(design,pw)){let Some((l,o))=cover_slide(design) else{return};let mem=CreateCompatibleDC(c.dc);let bmp=CreateCompatibleBitmap(c.dc,pw,ph);let old=SelectObject(mem,bmp);PatBlt(mem,0,0,pw,ph,WHITENESS);paint_slide(mem,l,o,WIDE,pw as f32/WIDE.0 as f32);SelectObject(mem,old);DeleteDC(mem);k.insert((design,pw),Thumb{bmp,mark:0,w:pw,h:ph});}
        if let Some(t)=k.get(&(design,pw)){let mem=CreateCompatibleDC(c.dc);let old=SelectObject(mem,t.bmp);BitBlt(c.dc,c.s(x),c.s(y),pw,ph,mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteDC(mem);}});
}}
fn cover_slide(design:usize)->Option<(Slide,Vec<Object>)>{if design>=DESIGNS.len(){return ready::build(design-DESIGNS.len(),1).ok()?.1.pop();}let d=&DESIGNS[design];let pack=pptx::skeleton(d,WIDE.0,WIDE.1).ok()?;let first=pptx::layouts(&pack).first()?.0.clone();let (l,mut o)=pptx::fresh(&pack,&first,WIDE.0,WIDE.1).ok()?;for (o,t) in o.iter_mut().zip([d.name,"Subtitle"]){if let Some(s)=o.shape_mut(){s.text.text=t.into();}}Some((l,o))}
unsafe fn paint_slide(dc:HDC,l:Slide,o:Vec<Object>,size:(i32,i32),k:f32){unsafe{
    let std::result::Result::Ok(d)=document(vec![(l,o)]) else{return};let st=crate::text_store::Store::load(&d);let set=PageSetup{width:size.0,height:size.1,left:0,right:0,top:0,bottom:0,..PageSetup::default()};
    control::with_shaper(|f|{let p=crate::text_pages::layout(&st,&[crate::text_pages::Section{end:usize::MAX,setup:set,..Default::default()}],f,&mut Default::default());if let Some(p)=p.pages.first(){crate::text_paint::page(dc,&st,f,p,0.0,0.0,k,&Look::default());}});
}}

// ---- the show
pub(super) mod show{
    use super::*;
    const FRAME:usize=1;const NEXT:usize=2;const IDLE:usize=3;
    struct Pic{bmp:HBITMAP}impl Drop for Pic{fn drop(&mut self){unsafe{DeleteObject(self.bmp);}}}
    enum Change{Slide(u8),Things(Vec<(u8,RECT,Pixels,(i32,i32))>)}
    struct Show{deck:HWND,at:usize,step:usize,/// Black or white instead of the slide.
        blind:Option<u32>,over:bool,number:usize,size:(i32,i32),now:Option<Pic>,old:Option<Pic>,change:Option<(Change,std::time::Instant)>,sample:bool,mouse:(i32,i32),pointer:bool,/// The window of the speaker.
        mate:HWND,/// Sounds and videos that play: place in the text, slide, bar. And those that had their turn.
        clips:Vec<(i32,usize,HWND)>,begun:Vec<i32>}
    fn fitted(size:(i32,i32),s:&State)->(f32,f32,f32){let (w,h)=(size.0 as f32,size.1 as f32);let k=(w/s.setup.width as f32).min(h/s.setup.height as f32);((w-s.setup.width as f32*k)/2.0,(h-s.setup.height as f32*k)/2.0,k)}
    impl Show{
        unsafe fn state(&self)->Option<&mut State>{unsafe{if IsWindow(self.deck)==0{return None;}let p=tabs::state(self.deck);if p.is_null()||(*p).deck.is_none(){None}else{Some(&mut *p)}}}
        unsafe fn picture(&self,at:usize,step:usize)->Option<Pic>{unsafe{self.picture_in(self.size,at,step)}}
        unsafe fn picture_in(&self,size:(i32,i32),at:usize,step:usize)->Option<Pic>{unsafe{
            let s=self.state()?;let (w,h)=size;let screen=GetDC(null_mut());let mem=CreateCompatibleDC(screen);let bmp=CreateCompatibleBitmap(screen,w,h);let old=SelectObject(mem,bmp);PatBlt(mem,0,0,w,h,BLACKNESS);let (x,y,k)=fitted(size,s);
            let skip=effects(&objects_on(s,at)).into_iter().skip(step).flatten().chain(objects_on(s,at).into_iter().filter(|o|!self.sample&&o.1.tag.media.as_ref().is_some_and(|m|m.hide))).map(|v|v.0 as usize).collect();let r=RECT{left:x as i32,top:y as i32,right:(x+s.setup.width as f32*k).round() as i32,bottom:(y+s.setup.height as f32*k).round() as i32};IntersectClipRect(mem,r.left,r.top,r.right,r.bottom);pages::sheet_on(mem,s.edit,&s.parts,at,x.floor(),y.floor(),k,&Look{skip,..Look::default()});SelectObject(mem,old);DeleteDC(mem);ReleaseDC(null_mut(),screen);Some(Pic{bmp})}}
        fn place(&self,s:&State)->(f32,f32,f32){fitted(self.size,s)}
        unsafe fn seen(&self,from:usize,by:i32)->Option<usize>{unsafe{let s=self.state()?;let mut i=from as i32;loop{i+=by;if i<0||i>=s.pages.len() as i32{return None;}if !slide(s,i as usize).is_some_and(|l|l.hidden){return Some(i as usize);}}}}
        unsafe fn go(&mut self,h:HWND,at:usize,step:usize,change:Option<Change>){unsafe{
            if self.at!=at{self.leave();}self.over=false;self.blind=None;self.number=0;let new=self.picture(at,step);self.old=std::mem::replace(&mut self.now,new);self.at=at;self.step=step;self.change=change.map(|c|(c,std::time::Instant::now()));if self.change.is_some(){SetTimer(h,FRAME,15,None);}
            KillTimer(h,NEXT);if !self.sample&&let Some(s)=self.state(){let auto=slide(s,at).map_or(0,|l|l.auto);if auto>0&&step>=effects(&objects_on(s,at)).len(){SetTimer(h,NEXT,auto,None);}}if self.change.is_none(){self.start_clips(h);}InvalidateRect(h,null(),0);if !self.mate.is_null(){InvalidateRect(self.mate,null(),0);}}}
        /// The clips of the slide that can be seen by now.
        unsafe fn clips_on(&self)->Vec<(i32,Arc<Object>)>{unsafe{let Some(s)=self.state() else{return vec![]};let all=objects_on(s,self.at);let later:Vec<i32>=effects(&all).into_iter().skip(self.step).flatten().map(|v|v.0).collect();all.into_iter().filter(|o|o.1.tag.media.is_some()&&!later.contains(&o.0)).collect()}}
        unsafe fn start_clips(&mut self,h:HWND){unsafe{if self.sample||self.over||self.blind.is_some(){return;}for (cp,o) in self.clips_on(){if o.tag.media.as_ref().is_some_and(|m|m.how==1)&&!self.begun.contains(&cp){self.clip(h,cp,&o);}}}}
        /// Start a clip, or stop and go on when it is there already.
        unsafe fn clip(&mut self,h:HWND,cp:i32,o:&Object){unsafe{
            if !self.begun.contains(&cp){self.begun.push(cp);}self.clips.retain(|c|IsWindow(c.2)!=0);if let Some(c)=self.clips.iter().find(|c|c.0==cp){clips::toggle(c.2);return;}let (Some(s),Some(m))=(self.state(),&o.tag.media) else{return};let (x,y,k)=self.place(s);let at=|v:f32|v.round() as i32;let r=RECT{left:at(x+o.place.x as f32*k),top:at(y+o.place.y as f32*k),right:at(x+(o.place.x+o.w) as f32*k),bottom:at(y+(o.place.y+o.h) as f32*k)};
            match clips::begin(h,self.deck,cp,m,r,true,true){std::result::Result::Ok(b)=>self.clips.push((cp,self.at,b)),Err(e)=>s.status=e.to_string()}}}
        /// Everything that belongs to the slide ends with it.
        unsafe fn leave(&mut self){unsafe{self.begun.clear();let list=std::mem::take(&mut self.clips);let s=self.state();let mut stay=vec![];for c in list{if IsWindow(c.2)==0{continue;}let across=s.as_ref().is_some_and(|s|objects_on(s,c.1).iter().any(|o|o.0==c.0&&o.1.tag.media.as_ref().is_some_and(|m|m.across&&!m.video)));if across{stay.push(c);}else{DestroyWindow(c.2);}}self.clips=stay;}}
        unsafe fn hit(&self,x:i32,y:i32)->Option<(i32,Arc<Object>)>{unsafe{if self.over||self.blind.is_some(){return None;}let s=self.state()?;let (a,b,k)=self.place(s);let (x,y)=((x as f32-a)/k,(y as f32-b)/k);self.clips_on().into_iter().rev().find(|o|{let q=&o.1;let shown=!q.tag.media.as_ref().is_some_and(|m|m.hide)||self.clips.iter().any(|c|c.0==o.0);let p=(x-q.place.x as f32,y-q.place.y as f32);shown&&p.0>=0.0&&p.1>=0.0&&p.0<q.w as f32&&p.1<q.h as f32})}}
        unsafe fn forward(&mut self,h:HWND){unsafe{
            if self.over{DestroyWindow(h);return;}if self.blind.take().is_some(){InvalidateRect(h,null(),0);return;}let Some(s)=self.state() else{DestroyWindow(h);return};let list=effects(&objects_on(s,self.at));
            if self.step<list.len(){let (x,y,k)=self.place(s);let mut v=vec![];for (_,o) in &list[self.step]{let b=objects::bounds(o);let at=((x.floor()+(o.place.x as f32+b.0)*k).round() as i32,(y.floor()+(o.place.y as f32+b.1)*k).round() as i32);if let std::result::Result::Ok(mut p)=objects::pixels(o,k){p.data=p.premultiplied();let r=RECT{left:at.0,top:at.1,right:at.0+p.w,bottom:at.1+p.h};v.push((o.tag.effect,r,p,at));}}let (at,step)=(self.at,self.step+1);self.go(h,at,step,Some(Change::Things(v)));return;}
            if let Some((cp,o))=self.clips_on().into_iter().find(|o|o.1.tag.media.as_ref().is_some_and(|m|m.how==2)&&!self.begun.contains(&o.0)){self.clip(h,cp,&o);return;}
            match self.seen(self.at,1){Some(n)=>{let t=slide(s,n).map_or(0,|l|l.turn);self.go(h,n,0,(t>0).then_some(Change::Slide(t)));},None=>{self.leave();for c in std::mem::take(&mut self.clips){DestroyWindow(c.2);}self.over=true;KillTimer(h,NEXT);InvalidateRect(h,null(),0);}}}}
        unsafe fn back(&mut self,h:HWND){unsafe{if self.over||self.blind.is_some(){let (a,s)=(self.at,self.step);self.go(h,a,s,None);}else if self.step>0{let (a,s)=(self.at,self.step-1);self.go(h,a,s,None);}else if let Some(n)=self.seen(self.at,-1){let k=self.state().map_or(0,|s|effects(&objects_on(s,n)).len());self.go(h,n,k,None);}}}
        unsafe fn paint(&mut self,dc:HDC){unsafe{
            let (w,h)=self.size;let mem=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,w,h);let keep=SelectObject(mem,bmp);PatBlt(mem,0,0,w,h,BLACKNESS);let src=CreateCompatibleDC(dc);let first=SelectObject(src,if let Some(p)=&self.now{p.bmp}else{bmp} as HGDIOBJ);let _=first;
            let show=|p:&Option<Pic>,x:i32,y:i32,ww:i32,hh:i32,sx:i32,sy:i32|{if let Some(p)=p{SelectObject(src,p.bmp);BitBlt(mem,x,y,ww,hh,src,sx,sy,SRCCOPY);}};let fade=|p:&Option<Pic>,r:&RECT,a:u8|{if let Some(p)=p{SelectObject(src,p.bmp);let l=r.left.max(0);let t=r.top.max(0);let (ww,hh)=(r.right.min(w)-l,r.bottom.min(h)-t);if ww>0&&hh>0{GdiAlphaBlend(mem,l,t,ww,hh,src,l,t,ww,hh,BLENDFUNCTION{BlendOp:0,BlendFlags:0,SourceConstantAlpha:a,AlphaFormat:0});}}};
            if self.over||self.blind.is_some(){if self.blind==Some(WHITE){PatBlt(mem,0,0,w,h,WHITENESS);}if self.over{let f=CreateFontW(-(h/40).max(14),0,0,0,400,0,0,0,1,0,0,4,0,wide("Segoe UI").as_ptr());let o=SelectObject(mem,f);SetBkMode(mem,TRANSPARENT as i32);SetTextColor(mem,rgb(0xa8adb8));let t=wide("End of the slide show. Click to leave.");let mut r=RECT{left:0,top:h/30,right:w,bottom:h/10};DrawTextW(mem,t.as_ptr(),-1,&mut r,DT_CENTER|DT_SINGLELINE|DT_NOPREFIX);SelectObject(mem,o);DeleteObject(f);}}
            else if let Some((c,start))=&self.change{let t=(start.elapsed().as_secs_f32()/0.5).min(1.0);let e=1.0-(1.0-t).powi(3);let part=|v:i32|(v as f32*e).round() as i32;
                match c{Change::Slide(k)=>{let x=part(w);match k{2=>{show(&self.old,-x,0,w,h,0,0);show(&self.now,w-x,0,w,h,0,0);}3=>{show(&self.old,0,0,w,h,0,0);show(&self.now,0,0,x,h,0,0);}4=>{show(&self.old,0,0,w,h,0,0);show(&self.now,w-x,0,w,h,0,0);}5=>{show(&self.old,0,0,w,h,0,0);let a=(w-x)/2;show(&self.now,a,0,x,h,a,0);}_=>{show(&self.old,0,0,w,h,0,0);fade(&self.now,&RECT{left:0,top:0,right:w,bottom:h},(t*255.0) as u8);}}}
                    Change::Things(v)=>{show(&self.old,0,0,w,h,0,0);for (k,r,p,at) in v{match k{2=>fade(&self.now,r,(t*255.0) as u8),3=>things::blit(mem,at.0,at.1+((h-at.1) as f32*(1.0-e)) as i32,p,false),4=>show(&self.now,r.left,r.top,part(r.right-r.left),r.bottom-r.top,r.left,r.top),_=>show(&self.now,r.left,r.top,r.right-r.left,r.bottom-r.top,r.left,r.top)}}}}}
            else{show(&self.now,0,0,w,h,0,0);}
            if !self.mate.is_null(){InvalidateRect(self.mate,null(),0);}BitBlt(dc,0,0,w,h,mem,0,0,SRCCOPY);SelectObject(src,GetStockObject(BLACK_BRUSH));DeleteDC(src);SelectObject(mem,keep);DeleteObject(bmp);DeleteDC(mem);
        }}
    }
    unsafe extern "system" fn proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{
        if msg==WM_NCCREATE{SetWindowLongPtrW(h,GWLP_USERDATA,(*(lp as *const CREATESTRUCTW)).lpCreateParams as isize);return DefWindowProcW(h,msg,wp,lp);}let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Show;if p.is_null(){return DefWindowProcW(h,msg,wp,lp);}let s=&mut *p;
        match msg{
            WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();let dc=BeginPaint(h,&mut ps);s.paint(dc);EndPaint(h,&ps);0}WM_ERASEBKGND=>1,
            WM_TIMER=>{match wp{FRAME=>{if s.change.as_ref().is_some_and(|c|c.1.elapsed().as_millis()>=500){KillTimer(h,FRAME);s.change=None;s.old=None;if s.sample{DestroyWindow(h);return 0;}s.start_clips(h);}InvalidateRect(h,null(),0);}NEXT=>{KillTimer(h,NEXT);s.forward(h);}_=>{KillTimer(h,IDLE);s.pointer=false;SetCursor(null_mut());}}0}
            WM_LBUTTONDOWN if s.sample=>{DestroyWindow(h);0}WM_LBUTTONDOWN=>{if let Some((cp,o))=s.hit(lp as i16 as i32,(lp>>16) as i16 as i32){s.clip(h,cp,&o);}else{s.forward(h);}0}WM_RBUTTONDOWN=>{s.back(h);0}WM_MOUSEWHEEL=>{if (wp>>16) as i16>0{s.back(h);}else{s.forward(h);}0}
            WM_MOUSEMOVE=>{let q=(lp as i16 as i32,(lp>>16) as i16 as i32);if q!=s.mouse{s.mouse=q;s.pointer=true;SetCursor(LoadCursorW(null_mut(),IDC_ARROW));SetTimer(h,IDLE,2000,None);}0}WM_SETCURSOR=>{if s.pointer{SetCursor(LoadCursorW(null_mut(),IDC_ARROW));}else{SetCursor(null_mut());}1}
            WM_KEYDOWN|WM_SYSKEYDOWN=>{let dark=s.blind.is_some();match wp as u16{0x50 if msg==WM_SYSKEYDOWN=>{let one=s.clips_on().into_iter().find(|o|s.clips.iter().any(|c|c.0==o.0)).or_else(||s.clips_on().into_iter().next());if let Some((cp,o))=one{s.clip(h,cp,&o);}}VK_ESCAPE=>{DestroyWindow(h);return 0;}VK_RETURN if s.number>0=>{let n=s.number-1;s.number=0;let last=s.state().map_or(0,|s|s.pages.len()).saturating_sub(1);s.go(h,n.min(last),0,None);}VK_RIGHT|VK_DOWN|VK_NEXT|VK_SPACE|VK_RETURN|0x4e=>s.forward(h),VK_LEFT|VK_UP|VK_PRIOR|VK_BACK|0x50=>s.back(h),
                VK_HOME=>{if let Some(n)=s.seen(0,0).or_else(||s.seen(0,1)){s.go(h,n,0,None);}}VK_END=>{let n=s.state().map_or(0,|s|s.pages.len());if n>0{s.go(h,n-1,0,None);}}0x42|VK_OEM_PERIOD=>{s.blind=if s.blind==Some(0){None}else{Some(0)};InvalidateRect(h,null(),0);}0x57|VK_OEM_COMMA=>{s.blind=if s.blind==Some(WHITE){None}else{Some(WHITE)};InvalidateRect(h,null(),0);}k@0x30..=0x39=>s.number=(s.number*10+(k-0x30) as usize).min(9999),_=>{if msg==WM_SYSKEYDOWN{return DefWindowProcW(h,msg,wp,lp);}}}if GetWindowLongPtrW(h,GWLP_USERDATA)!=0&&dark!=s.blind.is_some(){let on=!dark;for c in &s.clips{clips::cover(c.2,on);}}0}
            WM_DESTROY=>{let (deck,at,sample,mate)=(s.deck,s.at,s.sample,s.mate);SetWindowLongPtrW(h,GWLP_USERDATA,0);drop(Box::from_raw(p));if !mate.is_null()&&IsWindow(mate)!=0{DestroyWindow(mate);}if IsWindow(deck)!=0&&!sample{let q=tabs::state(deck);if !q.is_null(){show_slide(deck,&mut *q,at);SetForegroundWindow(frame::root(deck));SetFocus((*q).edit);}}0}
            _=>DefWindowProcW(h,msg,wp,lp)}
    }}
    unsafe fn window(deck:HWND,r:RECT,sample:bool,at:usize)->HWND{unsafe{
        let class=wide("RustOfficeShow");let i=GetModuleHandleW(null());let wc=WNDCLASSW{lpfnWndProc:Some(proc),hInstance:i,lpszClassName:class.as_ptr(),..std::mem::zeroed()};RegisterClassW(&wc);let size=(r.right-r.left,r.bottom-r.top);
        let p=Box::into_raw(Box::new(Show{deck,at,step:0,blind:None,over:false,number:0,size,now:None,old:None,change:None,sample,mouse:(-1,-1),pointer:false,mate:null_mut(),clips:vec![],begun:vec![]}));let h=CreateWindowExW(if sample{WS_EX_NOACTIVATE}else{0},class.as_ptr(),wide("Slide show").as_ptr(),if sample{WS_CHILD}else{WS_POPUP|WS_CLIPCHILDREN},r.left,r.top,size.0,size.1,if sample{deck}else{frame::root(deck)},null_mut(),i,p as *const c_void);if h.is_null(){drop(Box::from_raw(p));}h
    }}
    pub(in crate::ui::editor) unsafe fn start(deck:HWND,s:&mut State,at:usize)->HWND{unsafe{
        ensure_pages(s);let mut m:MONITORINFO=std::mem::zeroed();m.cbSize=std::mem::size_of::<MONITORINFO>() as u32;GetMonitorInfoW(MonitorFromWindow(frame::root(deck),MONITOR_DEFAULTTONEAREST),&mut m);let h=window(deck,m.rcMonitor,false,at);if h.is_null(){s.status="The slide show could not start.".into();return h;}
        let q=&mut *(GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Show);let first=if at==0{q.seen(0,0).or_else(||q.seen(0,1)).unwrap_or(0)}else{at};q.go(h,first,0,None);ShowWindow(h,SW_SHOW);SetForegroundWindow(h);SetFocus(h);h
    }}
    // The view of the speaker: this slide, the next one, the notes and the time.
    struct Desk{show:HWND,since:std::time::Instant,letters:i32,scroll:i32,most:i32,pics:Vec<((usize,usize,i32,i32),Pic)>,hover:usize}
    const BUTTONS:[&str;7]=["Back","Next","Black screen","Start time again","Smaller notes","Larger notes","End show"];
    /// Places of the slide, the next slide, the notes and the buttons.
    fn places(w:i32,h:i32,z:i32)->(RECT,RECT,RECT,Vec<RECT>){
        let u=|v:i32|v*z/96;let r=|l:i32,t:i32,r:i32,b:i32|RECT{left:l,top:t,right:r.max(l+1),bottom:b.max(t+1)};let m=u(24);let split=w*62/100;let top=u(72);let foot=h-u(76);let now=r(m,top,split-m/2,foot);let next=r(split+m/2,top+u(24),w-m,top+u(24)+(h-top)*30/100);let notes=r(next.left,next.bottom+u(44),w-m,foot);
        let mut x=m;let mut v=vec![];let wide=((w-2*m)/BUTTONS.len() as i32-u(8)).min(u(150));for i in 0..BUTTONS.len(){if i+1==BUTTONS.len(){x=w-m-wide;}v.push(r(x,foot+u(20),x+wide,foot+u(56)));x+=wide+u(8);}(now,next,notes,v)}
    unsafe fn show_of(d:&Desk)->Option<&'static mut Show>{unsafe{if IsWindow(d.show)==0{return None;}let q=GetWindowLongPtrW(d.show,GWLP_USERDATA) as *mut Show;if q.is_null(){None}else{Some(&mut *q)}}}
    unsafe fn desk_press(h:HWND,d:&mut Desk,i:usize){unsafe{
        let key=|k:u16|{SendMessageW(d.show,WM_KEYDOWN,k as usize,0);};match i{0=>key(VK_LEFT),1=>key(VK_RIGHT),2=>key(0x42),3=>d.since=std::time::Instant::now(),4=>d.letters=(d.letters-3).max(12),5=>d.letters=(d.letters+3).min(60),_=>{key(VK_ESCAPE);return;}}
        if i<2{d.scroll=0;}if IsWindow(h)!=0{InvalidateRect(h,null(),0);}}}
    unsafe fn desk_paint(h:HWND,d:&mut Desk,dc:HDC){unsafe{
        let mut c:RECT=std::mem::zeroed();GetClientRect(h,&mut c);let (w,hh)=(c.right,c.bottom);if w<50||hh<50{return;}let z=(GetDpiForWindow(h) as i32).max(96);let Some(q)=show_of(d) else{return};let Some(s)=q.state() else{return};let (now,next,notes,buttons)=places(w,hh,z);
        let mem=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,w,hh);let keep=SelectObject(mem,bmp);SetBkMode(mem,TRANSPARENT as i32);let fill=|r:&RECT,k:u32|{let b=CreateSolidBrush(rgb(k));FillRect(mem,r,b);DeleteObject(b);};fill(&c,0x17181a);
        let words=|t:&str,r:&RECT,px:i32,bold:bool,k:u32,how:u32|->i32{let f=CreateFontW(-px*z/96,0,0,0,if bold{600}else{400},0,0,0,1,0,0,5,0,wide("Segoe UI").as_ptr());let o=SelectObject(mem,f);SetTextColor(mem,rgb(k));let t:Vec<u16>=t.encode_utf16().collect();let mut r=*r;let n=DrawTextW(mem,t.as_ptr(),t.len() as i32,&mut r,how|DT_NOPREFIX);SelectObject(mem,o);DeleteObject(f);n};
        let size=|r:&RECT|(r.right-r.left,r.bottom-r.top);let steps=effects(&objects_on(s,q.at)).len();let after=if q.step<steps{Some((q.at,q.step+1))}else{q.seen(q.at,1).map(|n|(n,99))};let snug=|r:RECT|{let (w,h)=size(&r);let k=fitted((w,h),s).2;RECT{right:r.left+(s.setup.width as f32*k).round().max(1.0) as i32,bottom:r.top+(s.setup.height as f32*k).round().max(1.0) as i32,..r}};let (now,next)=(snug(now),snug(next));let mut used=vec![];
        for (r,want) in [(&now,(!q.over).then_some((q.at,q.step))),(&next,if q.over{None}else{after})]{fill(r,0x000000);if let Some((at,step))=want{let (ww,hh)=size(r);let key=(at,step,ww,hh);used.push(key);if !d.pics.iter().any(|p|p.0==key)&&let Some(p)=q.picture_in((ww,hh),at,step){d.pics.push((key,p));}
            if let Some(p)=d.pics.iter().find(|p|p.0==key){let src=CreateCompatibleDC(mem);let o=SelectObject(src,p.1.bmp);BitBlt(mem,r.left,r.top,ww,hh,src,0,0,SRCCOPY);SelectObject(src,o);DeleteDC(src);}}else{words("End of the slide show",r,16,false,0x9d9ea6,DT_CENTER|DT_VCENTER|DT_SINGLELINE);}}
        d.pics.retain(|p|used.contains(&p.0));
        let t=d.since.elapsed().as_secs();let mut l:SYSTEMTIME=std::mem::zeroed();windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut l);let bar=RECT{left:now.left,top:0,right:w-24*z/96,bottom:now.top};words(&format!("{}:{:02}:{:02}",t/3600,t/60%60,t%60),&bar,26,true,0xffffff,DT_LEFT|DT_VCENTER|DT_SINGLELINE);words(&format!("{:02}:{:02}",l.wHour,l.wMinute),&bar,20,false,0xc8cad1,DT_RIGHT|DT_VCENTER|DT_SINGLELINE);
        words(&format!("Slide {} of {}{}",q.at+1,s.pages.len(),if q.blind.is_some(){"  ·  screen is black"}else{""}),&RECT{right:now.right,..bar},16,false,0xc8cad1,DT_RIGHT|DT_VCENTER|DT_SINGLELINE);
        let above=|r:&RECT|RECT{left:r.left,top:r.top-30*z/96,right:r.right,bottom:r.top-6*z/96};words(if q.step<steps{"Next step"}else{"Next slide"},&above(&next),13,false,0x9d9ea6,DT_LEFT|DT_BOTTOM|DT_SINGLELINE);words("Notes",&above(&notes),13,false,0x9d9ea6,DT_LEFT|DT_BOTTOM|DT_SINGLELINE);
        let text=slide(s,q.at).map_or(String::new(),|l|l.notes.clone());let text=if text.trim().is_empty(){"No notes for this slide.".to_owned()}else{text};let high=words(&text,&notes,d.letters,false,0,DT_LEFT|DT_WORDBREAK|DT_CALCRECT);d.most=(high-size(&notes).1).max(0);d.scroll=d.scroll.clamp(0,d.most);
        let save=SaveDC(mem);IntersectClipRect(mem,notes.left,notes.top,notes.right,notes.bottom);words(&text,&RECT{top:notes.top-d.scroll,bottom:notes.top-d.scroll+high+4,..notes},d.letters,false,0xe9e9eb,DT_LEFT|DT_WORDBREAK);RestoreDC(mem,save);
        for (i,r) in buttons.iter().enumerate(){let on=i==2&&q.blind.is_some();fill(r,if on{0x33435b}else if d.hover==i{0x3d3f45}else{0x2b2c30});words(BUTTONS[i],r,13,false,0xe9e9eb,DT_CENTER|DT_VCENTER|DT_SINGLELINE|DT_END_ELLIPSIS);}
        BitBlt(dc,0,0,w,hh,mem,0,0,SRCCOPY);SelectObject(mem,keep);DeleteObject(bmp);DeleteDC(mem);
    }}
    unsafe extern "system" fn desk_proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{
        if msg==WM_NCCREATE{SetWindowLongPtrW(h,GWLP_USERDATA,(*(lp as *const CREATESTRUCTW)).lpCreateParams as isize);return DefWindowProcW(h,msg,wp,lp);}let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Desk;if p.is_null(){return DefWindowProcW(h,msg,wp,lp);}let d=&mut *p;
        let hit=||{let mut c:RECT=std::mem::zeroed();GetClientRect(h,&mut c);let q=(lp as i16 as i32,(lp>>16) as i16 as i32);places(c.right,c.bottom,(GetDpiForWindow(h) as i32).max(96)).3.iter().position(|r|q.0>=r.left&&q.0<r.right&&q.1>=r.top&&q.1<r.bottom)};
        match msg{
            WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();let dc=BeginPaint(h,&mut ps);desk_paint(h,d,dc);EndPaint(h,&ps);0}WM_ERASEBKGND=>1,WM_TIMER=>{InvalidateRect(h,null(),0);0}
            WM_LBUTTONDOWN=>{if let Some(i)=hit(){desk_press(h,d,i);}0}WM_MOUSEMOVE=>{let i=hit().unwrap_or(99);if i!=d.hover{d.hover=i;InvalidateRect(h,null(),0);}0}
            WM_MOUSEWHEEL=>{d.scroll=(d.scroll-((wp>>16) as i16 as i32)/2).clamp(0,d.most);InvalidateRect(h,null(),0);0}
            WM_KEYDOWN|WM_SYSKEYDOWN=>{match wp as u16{VK_ADD|VK_OEM_PLUS=>desk_press(h,d,5),VK_SUBTRACT|VK_OEM_MINUS=>desk_press(h,d,4),_=>{if msg==WM_SYSKEYDOWN{return DefWindowProcW(h,msg,wp,lp);}d.scroll=0;let show=d.show;SendMessageW(show,WM_KEYDOWN,wp,lp);}}0}
            WM_DESTROY=>{let show=d.show;SetWindowLongPtrW(h,GWLP_USERDATA,0);drop(Box::from_raw(p));if IsWindow(show)!=0{let q=GetWindowLongPtrW(show,GWLP_USERDATA) as *mut Show;if !q.is_null(){(*q).mate=null_mut();DestroyWindow(show);}}0}
            _=>DefWindowProcW(h,msg,wp,lp)}
    }}
    unsafe extern "system" fn screens(m:HMONITOR,_:HDC,_:*mut RECT,v:LPARAM)->i32{unsafe{(*(v as *mut Vec<HMONITOR>)).push(m);1}}
    /// The show on the other screen and the view of the speaker on this one. With one screen only that view is seen.
    pub(in crate::ui::editor) unsafe fn present(deck:HWND,s:&mut State,at:usize)->HWND{unsafe{
        let here=MonitorFromWindow(frame::root(deck),MONITOR_DEFAULTTONEAREST);let mut all:Vec<HMONITOR>=vec![];EnumDisplayMonitors(null_mut(),null(),Some(screens),&mut all as *mut _ as LPARAM);let other=all.into_iter().find(|m|*m!=here);
        let show=start(deck,s,at);if show.is_null(){return show;}let q=&mut *(GetWindowLongPtrW(show,GWLP_USERDATA) as *mut Show);let area=|m|{let mut i:MONITORINFO=std::mem::zeroed();i.cbSize=std::mem::size_of::<MONITORINFO>() as u32;GetMonitorInfoW(m,&mut i);i.rcMonitor};
        if let Some(m)=other{let r=area(m);q.size=(r.right-r.left,r.bottom-r.top);SetWindowPos(show,HWND_TOP,r.left,r.top,q.size.0,q.size.1,SWP_NOACTIVATE);let (a,b)=(q.at,q.step);q.go(show,a,b,None);}
        let class=wide("RustOfficePresenter");let i=GetModuleHandleW(null());let wc=WNDCLASSW{lpfnWndProc:Some(desk_proc),hInstance:i,lpszClassName:class.as_ptr(),hCursor:LoadCursorW(null_mut(),IDC_ARROW),..std::mem::zeroed()};RegisterClassW(&wc);let r=area(here);
        let p=Box::into_raw(Box::new(Desk{show,since:std::time::Instant::now(),letters:20,scroll:0,most:0,pics:vec![],hover:99}));let h=CreateWindowExW(0,class.as_ptr(),wide("Presenter view").as_ptr(),WS_POPUP,r.left,r.top,r.right-r.left,r.bottom-r.top,frame::root(deck),null_mut(),i,p as *const c_void);if h.is_null(){drop(Box::from_raw(p));return show;}
        q.mate=h;SetTimer(h,1,500,None);ShowWindow(h,SW_SHOW);SetForegroundWindow(h);SetFocus(h);h
    }}
    #[cfg(test)]pub(in crate::ui::editor) unsafe fn behind(h:HWND)->HWND{unsafe{(*(GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Desk)).show}}
    #[cfg(test)]pub(in crate::ui::editor) unsafe fn button(h:HWND,i:usize)->(i32,i32){unsafe{let mut c:RECT=std::mem::zeroed();GetClientRect(h,&mut c);let r=places(c.right,c.bottom,(GetDpiForWindow(h) as i32).max(96)).3[i];((r.left+r.right)/2,(r.top+r.bottom)/2)}}
    /// Show the transition once in the place of the slide.
    pub(super) unsafe fn sample(deck:HWND,s:&mut State,at:usize){unsafe{
        let turn=slide(s,at).map_or(0,|l|l.turn);if turn==0||IsWindowVisible(deck)==0{return;}let Some((x,y,k))=pages::sheet_place(deck,s,at) else{return};let r=RECT{left:x as i32,top:y as i32,right:x as i32+(s.setup.width as f32*k) as i32,bottom:y as i32+(s.setup.height as f32*k) as i32};if r.right-r.left<20{return;}
        let h=window(deck,r,true,at);if h.is_null(){return;}let q=&mut *(GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Show);let n=effects(&objects_on(s,at)).len();if at>0{q.now=q.picture(at-1,99);}q.go(h,at,n,Some(Change::Slide(turn)));ShowWindow(h,SW_SHOWNA);SetWindowPos(h,HWND_TOP,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);
    }}
    #[cfg(test)]pub(in crate::ui::editor) unsafe fn bars(h:HWND)->Vec<HWND>{unsafe{(*(GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Show)).clips.iter().filter(|c|IsWindow(c.2)!=0).map(|c|c.2).collect()}}
    #[cfg(test)]pub(in crate::ui::editor) unsafe fn at(h:HWND)->(usize,usize,bool){unsafe{let q=&*(GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Show);(q.at,q.step,q.over)}}
}
pub(super) fn effect_of(s:&State)->u8{s.things.pick.as_ref().map_or(0,|k|if k.object.tag.turn>0{k.object.tag.effect}else{0})}
pub(super) fn tools(s:&State)->Option<Vec<(Vec<(Cmd,&'static str)>,Vec<(Cmd,&'static str)>)>>{
    let l=unsafe{slide(s,s.view.active)}.unwrap_or_default();let sl=Cmd::Sl;Some(match s.tab{
        1=>vec![(vec![(sl(Sl::New),"New slide")],vec![]),(vec![(Cmd::Table,"Table")],vec![]),(vec![(Cmd::Picture,"Picture"),(sl(Sl::Clip(0)),"Video, sound"),(Cmd::Shape,"Shape"),(Cmd::Chart,"Chart"),(Cmd::Diagram,"Diagram"),(Cmd::TextBox,"Text box")],vec![]),(vec![(Cmd::Equation,"Equation"),(Cmd::Symbol,"Symbol")],vec![]),(vec![(sl(Sl::Footer),"Footer and numbers")],vec![])],
        10=>vec![(DESIGNS.iter().enumerate().map(|(i,d)|(sl(Sl::Design(i)),d.name)).collect(),vec![]),(vec![(sl(Sl::Back),"Background"),(sl(Sl::Size),"Slide size")],vec![])],
        11=>vec![(TURNS.iter().enumerate().map(|(i,n)|(sl(Sl::Turn(i as u8)),*n)).collect(),vec![]),(vec![],vec![(sl(Sl::Auto),if l.auto>0{"Goes on by itself"}else{"Go on by itself"}),(sl(Sl::TurnAll),"Use for all slides")])],
        12=>vec![(EFFECTS.iter().enumerate().map(|(i,n)|(sl(Sl::Effect(i as u8)),*n)).collect(),vec![]),(vec![],vec![(sl(Sl::Earlier),"Earlier"),(sl(Sl::Later),"Later"),(sl(Sl::With),"Together with the one before"),(sl(Sl::ShowHere),"Try it")])],
        13=>vec![(vec![(sl(Sl::Show),"From the start"),(sl(Sl::ShowHere),"From this slide"),(sl(Sl::Presenter),"Presenter view")],vec![]),(vec![],vec![(sl(Sl::Hide),if l.hidden{"Hidden slide"}else{"Hide slide"}),(sl(Sl::Notes),"Notes")])],
        3=>vec![(vec![(sl(Sl::Notes),"Notes"),(sl(Sl::Show),"Slide show")],vec![(Cmd::FullScreen,"Full screen")]),(vec![(Cmd::ZoomMenu,"Zoom")],vec![]),(vec![(Cmd::SideBySide,"Side by side")],vec![(Cmd::Separate,"Move to new window"),(Cmd::MergeAll,"Bring windows together")]),(vec![(Cmd::FilePage(file_menu::Page::Options),"Options")],vec![])],
        _=>return None})
}
pub(super) fn active(s:&State,c:Sl)->bool{let l=unsafe{slide(s,s.view.active)}.unwrap_or_default();match c{Sl::Clip(n)=>clips::on(s,n),Sl::Turn(k)=>l.turn==k,Sl::Effect(e)=>s.things.pick.is_some()&&effect_of(s)==e,Sl::Notes=>s.deck.as_ref().is_some_and(|d|d.notes_open),Sl::Hide=>l.hidden,Sl::Auto=>l.auto>0,Sl::With=>s.things.pick.as_ref().is_some_and(|k|k.object.tag.with&&k.object.tag.turn>0),Sl::Design(i)=>l.theme.head==DESIGNS[i].theme().head&&(0..12).all(|k|l.theme.color(k)==DESIGNS[i].theme().color(k)),_=>false}}
#[path="editor_slides_ready.rs"]mod ready;
/// Designs first, then the ready-made presentations.
pub(in crate::ui) const DECKS:usize=DESIGNS.len()+ready::COUNT;
pub(in crate::ui) fn deck_name(n:usize)->&'static str{if n<DESIGNS.len(){DESIGNS[n].name}else{ready::name(n-DESIGNS.len())}}
#[cfg(test)]#[path="editor_slides_tests.rs"]mod tests;
