//! Paged editing. The text control covers the area of the sheets and paints them all: paper,
//! text, objects and selection. This module decides where each sheet stands.
use super::*;
use crate::{text_control::{self as control,core},text_paint::{self,Look}};
use std::collections::HashMap;

const MARGIN:i32=20;const SPACE:i32=16;pub(super) const BAR:i32=12;
/// Width of one column of text, in twips.
pub(super) fn frame_width(p:PageSetup)->i32{let n=p.columns.clamp(1,4) as i32;((p.width-p.left-p.right-(n-1)*p.gutter)/n).max(360)}
struct Cached{bmp:HBITMAP,w:i32,h:i32,mark:u64}
impl Drop for Cached{fn drop(&mut self){unsafe{DeleteObject(self.bmp);}}}
#[derive(Default)]pub(super) struct View{pub scroll:i32,pub active:usize,pub across:bool,cache:HashMap<usize,Cached>,last:(i32,i32),thumb:Option<i32>,pub changing:u32}
impl View{pub fn forget(&mut self){self.cache.clear();}}
struct Dims{dpi:i32,left:i32,right:i32,top:i32,bottom:i32,margin:i32,/// Pixels for each twip, and the sheets without scrolling.
    k:f32,list:Vec<RECT>,high:i32}
unsafe fn dims(hwnd:HWND,s:&State)->Dims{unsafe{let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);dims_at(s,r.right,r.bottom,GetDpiForWindow(hwnd).max(96) as i32)}}
fn dims_at(s:&State,cw:i32,ch:i32,dpi:i32)->Dims{
    if s.deck.is_some(){return one_slide(s,cw,ch,dpi);}
    let px=|v:i32|v*dpi/96;let w=cw*96/dpi;let k=px(paper_width(s,w)) as f32/largest(s).0.max(1) as f32;let across=if s.view.across{2}else{1};let gap=px(SPACE);
    let left=px(outline_width(s));let right=cw-px(BAR);let top=px(content_top(s));let margin=px(MARGIN);
    let mut sizes:Vec<(i32,i32)>=unsafe{core(s.edit)}.map(|c|c.pages.pages.iter().map(|p|(p.setup.width,p.setup.height)).collect()).unwrap_or_default();if sizes.is_empty(){sizes.push((s.setup.width,s.setup.height));}
    let mut list=vec![];let mut y=margin;for row in sizes.chunks(across){let size=|v:&(i32,i32)|((v.0 as f32*k).round() as i32,(v.1 as f32*k).round() as i32);let total:i32=row.iter().map(|v|size(v).0).sum::<i32>()+gap*(across as i32-1);let short=if row.len()<across{size(&row[0]).0}else{0};let mut x=left+(right-left-total-short)/2;let mut tall=0;for v in row{let (w,h)=size(v);list.push(RECT{left:x,top:y,right:x+w,bottom:y+h});x+=w+gap;tall=tall.max(h);}y+=tall+gap;}
    Dims{dpi,left,right,top,bottom:(ch-px(STATUS)).max(top+40),margin,k,list,high:y-gap+margin}
}
/// Only the slide that is worked on can be seen; the others wait far away.
fn one_slide(s:&State,cw:i32,ch:i32,dpi:i32)->Dims{
    let px=|v:i32|v*dpi/96;let k=slides::scale(s,cw,ch,dpi);let left=px(outline_width(s));let right=cw-px(BAR);let top=px(content_top(s));let bottom=(ch-px(STATUS+slides::below(s))).max(top+40);let margin=px(18);
    let (w,h)=((s.setup.width as f32*k).round() as i32,(s.setup.height as f32*k).round() as i32);let y=((bottom-top-h)/2).max(margin);let x=left+(right-left-w)/2;let n=s.pages.len().max(1);let on=s.view.active.min(n-1);
    let list=(0..n).map(|i|{let y=if i==on{y}else{-1_000_000};RECT{left:x,top:y,right:x+w,bottom:y+h}}).collect();Dims{dpi,left,right,top,bottom,margin,k,list,high:h+2*y}
}
impl Dims{
    fn sheet(&self,scroll:i32,i:usize)->RECT{let r=self.list[i.min(self.list.len()-1)];let y=self.top-scroll;RECT{left:r.left,top:r.top+y,right:r.right,bottom:r.bottom+y}}
    fn max_scroll(&self)->i32{(self.high-(self.bottom-self.top)).max(0)}
    fn nearest(&self,scroll:i32,x:i32,y:i32)->usize{(0..self.list.len()).min_by_key(|i|{let r=self.sheet(scroll,*i);let dx=(r.left-x).max(x-r.right).max(0) as i64;let dy=(r.top-y).max(y-r.bottom).max(0) as i64;dx*dx/8+dy*dy}).unwrap_or(0)}
}
/// Where a place in the text stands in the control.
pub(super) unsafe fn at(edit:HWND,cp:i32)->POINT{unsafe{let mut q:POINT=std::mem::zeroed();send(edit,0xD6,&mut q as *mut _ as usize,cp as isize);q}}
pub(super) fn frame_of(s:&State,cp:i32)->usize{unsafe{core(s.edit)}.and_then(|c|c.pages.find((cp.max(0) as usize).min(c.s.len()))).map_or_else(||crate::flow_layout::page_at(&s.pages,cp,|r|r.max).unwrap_or(s.pages.len().saturating_sub(1)),|v|v.0)}
pub(super) fn live(s:&State)->bool{!s.preview&&!s.gallery&&!s.file_menu.open}
/// The sheet of the page being edited, in logical units.
pub(super) fn active_sheet(s:&State,w:i32,h:i32)->(i32,i32,i32,i32){let d=dims_at(s,w,h,96);let r=d.sheet(s.view.scroll*96/unsafe{GetDpiForWindow(s.edit)}.max(96) as i32,s.view.active);(r.left,r.top,r.right-r.left,r.bottom-r.top)}
/// The window around the control passes on everything that the control reports.
pub(super) unsafe extern "system" fn host_proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{match msg{WM_COMMAND|WM_NOTIFY|WM_DROPFILES|WM_MOUSEWHEEL|WM_CONTEXTMENU=>SendMessageW(GetParent(h),msg,wp,lp),WM_ERASEBKGND=>1,_=>DefWindowProcW(h,msg,wp,lp)}}}
pub(super) unsafe fn host(parent:HWND)->HWND{unsafe{
    let class=wide("RustOfficePage");let i=GetModuleHandleW(null());let wc=WNDCLASSW{lpfnWndProc:Some(host_proc),hInstance:i,hCursor:LoadCursorW(null_mut(),IDC_IBEAM),lpszClassName:class.as_ptr(),..std::mem::zeroed()};RegisterClassW(&wc);
    CreateWindowExW(0,class.as_ptr(),null(),WS_CHILD|WS_VISIBLE|WS_CLIPCHILDREN|WS_CLIPSIBLINGS,0,0,200,300,parent,null_mut(),i,null())
}}
unsafe fn above(edit:HWND)->(HWND,*mut State){unsafe{let h=GetParent(GetParent(edit));(h,if h.is_null(){null_mut()}else{tabs::state(h)})}}
/// The control asks its document for these.
pub(super) fn service()->control::Host{control::Host{paint,reveal:|e|unsafe{let (h,p)=above(e);if !p.is_null()&&!(*p).loading&&(*p).view.changing==0{sync(h,&mut *p,true);}},scroll:|e,by|unsafe{let (h,p)=above(e);if !p.is_null(){let s=&mut *p;let to=s.view.scroll+by;scroll_to(h,s,to);}},from_rtf,page:|e|unsafe{let mut r:RECT=std::mem::zeroed();GetClientRect(e,&mut r);r.bottom*9/10}}}
/// Bring the top of the new page well into view.
pub(super) unsafe fn present(hwnd:HWND,s:&mut State){unsafe{let d=dims(hwnd,s);let to=d.sheet(0,s.view.active).top-d.top-(d.bottom-d.top)*3/10;scroll_to(hwnd,s,to);}}
// ---- placing the control
pub(super) unsafe fn place(hwnd:HWND,s:&mut State){unsafe{
    if s.edit.is_null(){return;}if s.apart()||!live(s){ShowWindow(s.host,SW_HIDE);return;}
    if s.pages.is_empty(){ensure_pages(s);}let d=dims(hwnd,s);s.view.scroll=s.view.scroll.clamp(0,d.max_scroll());s.view.active=s.view.active.min(d.list.len()-1);
    let (w,h)=(d.right-d.left,d.bottom-d.top);let mut now:RECT=std::mem::zeroed();GetWindowRect(s.host,&mut now);MapWindowPoints(null_mut(),hwnd,&mut now as *mut _ as *mut POINT,2);
    if (now.left,now.top,now.right,now.bottom)!=(d.left,d.top,d.right,d.bottom){SetWindowPos(s.host,null_mut(),d.left,d.top,w,h,SWP_NOZORDER|SWP_NOACTIVATE|SWP_NOCOPYBITS);}
    GetClientRect(s.edit,&mut now);if (now.right,now.bottom)!=(w,h){SetWindowPos(s.edit,null_mut(),0,0,w,h,SWP_NOZORDER|SWP_NOACTIVATE|SWP_NOCOPYBITS);}
    if let Some(c)=core(s.edit){c.view=control::View{k:d.k,sheets:(0..d.list.len()).map(|i|{let r=d.sheet(s.view.scroll,i);(i,r.left-d.left,r.top-d.top)}).collect()};}
    if GetWindowLongPtrW(s.host,GWL_STYLE) as u32&WS_VISIBLE==0{ShowWindow(s.host,SW_SHOWNA);}InvalidateRect(s.edit,null(),0);control::caret(s.edit);
}}
/// Follow the cursor after the control handled something.
pub(super) unsafe fn sync(hwnd:HWND,s:&mut State,reveal:bool){unsafe{
    if s.view.changing>0||s.apart()||!live(s)||s.loading{return;}let r=selection(s.edit);let cp=core(s.edit).map_or(r.max,|c|c.active as i32);s.view.last=(r.min,r.max);
    fields::moved(s);let frame=if r.min<r.max&&cp==r.max{frame_of(s,cp-1)}else{frame_of(s,cp)};if frame!=s.view.active{s.view.active=frame;if s.deck.is_some(){place(hwnd,s);}InvalidateRect(hwnd,null(),0);}
    if reveal{show_cp(hwnd,s,cp);}things::refresh(hwnd,s);if s.deck.is_some(){slides::follow(hwnd,s);}
}}
pub(super) unsafe fn show_cp(hwnd:HWND,s:&mut State,cp:i32){unsafe{
    if s.deck.is_some(){return;}
    let d=dims(hwnd,s);let Some((_,y,high))=core(s.edit).and_then(|c|c.to_point((cp.max(0) as usize).min(c.s.len()))) else{return};let slack=24*d.dpi/96;let view=d.bottom-d.top;
    let by=if y<slack/2{y-slack}else if y+high>view-slack/2{y+high+slack-view}else{0};if by!=0{scroll_to(hwnd,s,s.view.scroll+by);}
}}
pub(super) unsafe fn scroll_to(hwnd:HWND,s:&mut State,to:i32){unsafe{
    let d=dims(hwnd,s);let to=to.clamp(0,d.max_scroll());if to==s.view.scroll{return;}let by=to-s.view.scroll;s.view.scroll=to;place(hwnd,s);let bar=RECT{left:d.right,top:d.top,right:d.right+BAR*d.dpi/96,bottom:d.bottom};InvalidateRect(hwnd,if s.ruler{null()}else{&bar},0);UpdateWindow(hwnd);UpdateWindow(s.edit);frame::follow(hwnd,by);
}}
pub(super) unsafe fn go_to_sheet(hwnd:HWND,s:&mut State,sheet:usize){unsafe{
    let Some(p)=s.pages.get(sheet).copied() else{return};select_range(s.edit,p.min,p.min);s.view.active=sheet;s.view.last=(p.min,p.min);let d=dims(hwnd,s);s.view.scroll=if s.deck.is_some(){0}else{d.sheet(0,sheet).top-d.top-d.margin};place(hwnd,s);InvalidateRect(hwnd,null(),0);
}}
/// The sheet nearest the upper part of the window.
pub(super) unsafe fn visible_sheet(hwnd:HWND,s:&State)->usize{unsafe{let d=dims(hwnd,s);let y=s.view.scroll+(d.bottom-d.top)/3;d.list.iter().position(|r|y<r.bottom).unwrap_or(d.list.len()-1)}}

// ---- mouse
/// Sheet and place in the text nearest a point in the main window.
pub(super) unsafe fn hit(hwnd:HWND,s:&State,x:i32,y:i32)->(usize,i32){unsafe{if s.apart(){return (0,0);}let d=dims(hwnd,s);core(s.edit).and_then(|c|{c.layout();c.from_point(x-d.left,y-d.top)}).map_or((0,0),|v|(v.0,v.1 as i32))}}
/// Where a character is: its sheet, the corner of that sheet and pixels for each twip.
pub(super) struct Spot{pub sheet:usize,pub left:f32,pub top:f32,pub k:f32,pub x:f32,pub y:f32}
pub(super) unsafe fn spot(hwnd:HWND,s:&State,cp:i32)->Option<Spot>{unsafe{let c=core(s.edit)?;c.layout();let (sheet,x,y,_)=c.pages.caret((cp.max(0) as usize).min(c.s.len()))?;let (left,top,k)=sheet_place(hwnd,s,sheet)?;Some(Spot{sheet,left,top,k,x:left+x*k,y:top+y*k})}}
/// Box of an object on its sheet in twips.
pub(super) unsafe fn object_place(s:&State,cp:i32)->Option<(usize,f32,f32)>{unsafe{
    if s.apart(){return things::floats(s.edit).iter().find(|f|f.cp==cp).map(|f|(0,f.object.place.x as f32,f.object.place.y as f32));}let c=core(s.edit)?;c.layout();let at=cp.max(0) as usize;for (n,p) in c.pages.pages.iter().enumerate(){if let Some(f)=p.floats.iter().find(|f|f.at==at){return Some((n,f.place[0],f.place[1]));}}
    let (n,k)=c.pages.find(at)?;let l=&c.pages.pages[n].lines[k];let b=l.row.bits.iter().find(|b|l.para+b.units.start==at)?;Some((n,l.x+b.x,l.base-l.text.items[b.item].up))
}}
pub(super) unsafe fn sheet_place(hwnd:HWND,s:&State,sheet:usize)->Option<(f32,f32,f32)>{unsafe{if s.pdf.is_some(){return None;}if s.book.is_some(){return sheets::origin(hwnd,s);}let d=dims(hwnd,s);(sheet<d.list.len()).then(||{let q=d.sheet(s.view.scroll,sheet);(q.left as f32,q.top as f32,d.k)})}}
/// The sheet under a point, or the nearest one.
pub(super) unsafe fn sheet_under(hwnd:HWND,s:&State,x:i32,y:i32)->Option<(usize,f32,f32,f32)>{unsafe{if s.pdf.is_some(){return None;}if s.book.is_some(){return sheets::origin(hwnd,s).map(|v|(0,v.0,v.1,v.2));}let d=dims(hwnd,s);let n=d.nearest(s.view.scroll,x,y);let (l,t,k)=sheet_place(hwnd,s,n)?;Some((n,l,t,k))}}
fn track(d:&Dims,s:&State)->Option<(i32,i32)>{let max=d.max_scroll();if max==0{return None;}let view=d.bottom-d.top;let len=((view as i64*view as i64/(view+max) as i64) as i32).clamp(36*d.dpi/96,view);Some((d.top+((view-len) as i64*s.view.scroll as i64/max as i64) as i32,len))}
/// Presses on the scroll bar; everything else belongs to the control.
pub(super) unsafe fn press(hwnd:HWND,s:&mut State,x:i32,y:i32)->bool{unsafe{
    if s.apart()||!live(s)||s.pages.is_empty(){return false;}let d=dims(hwnd,s);if y<d.top||y>=d.bottom||x<d.left{return false;}
    if x>=d.right{if let Some((top,len))=track(&d,s){let grab=if y>=top&&y<top+len{y-top}else{len/2};s.view.thumb=Some(grab);SetCapture(hwnd);drag(hwnd,s,y);}return true;}
    let q=((y-d.top) as isize)<<16|((x-d.left) as isize&0xffff);SendMessageW(s.edit,WM_LBUTTONDOWN,1,q);true
}}
pub(super) unsafe fn drag(hwnd:HWND,s:&mut State,y:i32)->bool{unsafe{
    let Some(grab)=s.view.thumb else{return false};let d=dims(hwnd,s);if let Some((_,len))=track(&d,s){let room=(d.bottom-d.top-len).max(1) as i64;scroll_to(hwnd,s,((y-grab-d.top) as i64*d.max_scroll() as i64/room) as i32);}true
}}
pub(super) unsafe fn release(s:&mut State)->bool{unsafe{if s.view.thumb.take().is_some(){ReleaseCapture();true}else{false}}}

// ---- page flow
/// Measure the document with this paper; one range for each sheet.
pub(super) unsafe fn flow(edit:HWND,p:PageSetup)->Option<Vec<Range>>{unsafe{
    if !p.valid(){return None;}let c=core(edit)?;c.set_paper(p);let (_,s)=above(edit);if !s.is_null(){if (*s).inner.is_some(){c.set_parts(&PageParts::default());}else{c.set_parts(&(*s).parts);}}c.layout();Some(ranges(c))
}}
fn ranges(c:&control::Core)->Vec<Range>{let mut v=c.pages.starts();if v.is_empty(){v.push(0);}for i in 1..v.len(){v[i]=v[i].max(v[i-1]);}v[0]=0;let n=c.s.len();(0..v.len()).map(|i|Range{min:v[i] as i32,max:v.get(i+1).copied().unwrap_or(n) as i32}).collect()}
/// Called for every change of the text.
pub(super) unsafe fn changed(hwnd:HWND,s:&mut State){unsafe{
    fields::changed(s);s.layout_pending=false;let had=s.pages.len();if let Some(p)=flow(s.edit,s.setup){s.pages=p;}things::typed(s);let was=s.view.active;let r=selection(s.edit);s.view.active=frame_of(s,if s.deck.is_some(){r.min}else{r.max});if s.pages.len()!=had||s.deck.is_some()&&s.view.active!=was{place(hwnd,s);}
}}
/// Looks were changed.
pub(super) unsafe fn restyled(s:&mut State){unsafe{if let Some(p)=flow(s.edit,s.setup){s.pages=p;}}}
/// Keep the same place in the text on screen while the zoom changes.
pub(super) unsafe fn anchor(hwnd:HWND,s:&State)->f64{unsafe{let d=dims(hwnd,s);(s.view.scroll+(d.bottom-d.top)/2-d.margin) as f64/(d.high-2*d.margin).max(1) as f64}}
pub(super) unsafe fn restore(hwnd:HWND,s:&mut State,at:f64){unsafe{let d=dims(hwnd,s);s.view.scroll=((at*(d.high-2*d.margin) as f64) as i32+d.margin-(d.bottom-d.top)/2).max(0);place(hwnd,s);}}
pub(super) unsafe fn over_paper(hwnd:HWND,s:&State,x:i32,y:i32)->bool{unsafe{if s.apart(){return false;}let d=dims(hwnd,s);x>=d.left&&x<d.right&&y>=d.top&&y<d.bottom&&(0..d.list.len()).any(|i|{let r=d.sheet(s.view.scroll,i);x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom})}}
pub(super) unsafe fn text_length(edit:HWND)->i32{unsafe{let q=GetLen{flags:8,codepage:1200};(send(edit,WM_USER+95,&q as *const _ as usize,0) as i32).max(0)}}
pub(super) unsafe fn loaded(s:&mut State){unsafe{things::stale(s.edit);s.things.version=s.things.version.wrapping_add(1);let r=selection(s.edit);s.view.last=(r.min,r.max);s.view.forget();}}

// ---- drawing
/// One sheet with everything on it; its corner at `x`,`y` and `k` pixels for each twip.
#[allow(clippy::too_many_arguments)]pub(super) unsafe fn sheet_on(dc:HDC,edit:HWND,parts:&PageParts,i:usize,x:f32,y:f32,k:f32,look:&Look)->bool{unsafe{
    let Some(c)=core(edit) else{return false};c.set_parts(parts);c.layout();let total=c.pages.pages.len();let Some(p)=c.pages.pages.get(i) else{return false};let screen=GetDC(null_mut());
    // Watermark, border, header and footer are made for the resolution of the screen.
    let around=|f:&dyn Fn()|{let keep=SaveDC(dc);SetGraphicsMode(dc,GM_ADVANCED as i32);let z=k*1440.0/GetDeviceCaps(screen,LOGPIXELSX as i32).max(1) as f32;let t=XFORM{eM11:z,eM12:0.0,eM21:0.0,eM22:z,eDx:x,eDy:y};SetWorldTransform(dc,&t);f();RestoreDC(dc,keep);};
    around(&||draw_watermark(dc,screen,p.setup,crate::text_heads::mark(&c.parts,p)));control::with_shaper(|f|text_paint::page(dc,&c.s,f,p,x,y,k,&Look{number:Some(i+1),..look.clone()}));around(&||draw_border(dc,screen,p.setup));crate::text_heads::draw(dc,&c.parts,p,total,x,y,k,look,None);ReleaseDC(null_mut(),screen);true
}}
/// The control's own window: all sheets that can be seen.
unsafe fn paint(edit:HWND,dc:HDC,area:RECT){unsafe{
    let (hwnd,p)=above(edit);if p.is_null()||!live(&*p){return;}let s=&mut *p;let Some(c)=core(edit) else{return};let mut r:RECT=std::mem::zeroed();GetClientRect(edit,&mut r);if r.right<1||r.bottom<1{return;}
    let mem=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,r.right,r.bottom);let old=SelectObject(mem,bmp);let t=theme(s.dark);let fill=|r:RECT,c:u32|{let b=CreateSolidBrush(rgb(c));FillRect(mem,&r,b);DeleteObject(b);};fill(r,t.canvas);let u=GetDpiForWindow(edit).max(96) as i32/96;
    let (a,b)=c.range();let object=s.things.pick.is_some();let skip=things::elsewhere(s);let deck=s.deck.is_some();let look=Look{marked:(a<b&&!object&&!deck).then_some(a..b),skip,hints:deck,..Default::default()};let k=c.view.k;
    for (i,x,y) in c.view.sheets.clone(){let Some(q)=c.pages.pages.get(i).map(|p|p.setup) else{continue};let (w,h)=((q.width as f32*k).round() as i32,(q.height as f32*k).round() as i32);if y>r.bottom||y+h+3<0{continue;}
        fill(RECT{left:x-1,top:y-1,right:x+w+1,bottom:y+h+1},t.edge);fill(RECT{left:x,top:y+h+1,right:x+w+1,bottom:y+h+1+u},blend(t.canvas,0,if s.dark{40}else{9}));fill(RECT{left:x,top:y,right:x+w,bottom:y+h},WHITE);
        let keep=SaveDC(mem);IntersectClipRect(mem,x,y,x+w,y+h);if s.inner.is_some(){hf::sheet(mem,s,x,y,k,&look);}else{sheet_on(mem,edit,&s.parts,i,x as f32,y as f32,k,&look);}RestoreDC(mem,keep);}
    let mut o=POINT{x:0,y:0};MapWindowPoints(edit,hwnd,&mut o,1);things::overlay(mem,hwnd,s,o.x,o.y);slides::overlay(mem,s,o.x,o.y);BitBlt(dc,area.left,area.top,area.right-area.left,area.bottom-area.top,mem,area.left,area.top,SRCCOPY);SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);
}}
/// What the document window itself shows beside the control: the scroll bar.
pub(super) unsafe fn draw(c:&Canvas,s:&mut State,cw:i32,ch:i32,theme:&Theme){unsafe{
    if s.pages.is_empty(){ensure_pages(s);}let d=dims_at(s,c.s(cw),c.s(ch),c.dpi);if let Some((top,len))=track(&d,s){let x=(d.right)*96/c.dpi+3;c.box_fill(x,top*96/c.dpi,BAR-5,len*96/c.dpi,if s.view.thumb.is_some(){theme.muted}else{blend(theme.canvas,theme.ink,28)},3);}
}}
#[cfg(test)]mod tests{use super::*;
unsafe fn window()->(HWND,*mut State){unsafe{let h=create(null_mut(),false,None,false);let p=tabs::state(h);MoveWindow(h,0,0,1200,820,0);blank(&mut *p);layout(h,&mut *p);(h,p)}}
/// Measured again from nothing.
unsafe fn full(s:&State)->Vec<Range>{unsafe{core(s.edit).unwrap().relayout();flow(s.edit,s.setup).unwrap()}}
fn same(a:&[Range],b:&[Range])->bool{a.len()==b.len()&&a.iter().zip(b).all(|(a,b)|a.min==b.min&&a.max==b.max)}
unsafe fn settled(s:&mut State){unsafe{ensure_pages(s);let f=full(s);assert!(same(&s.pages,&f),"measured {:?} expected {:?}",s.pages.iter().map(|r|(r.min,r.max)).collect::<Vec<_>>(),f.iter().map(|r|(r.min,r.max)).collect::<Vec<_>>());}}
unsafe fn put(s:&State,t:&str){unsafe{send(s.edit,0xc2,1,wide(t).as_ptr() as isize);}}
#[test]fn page_break_shows_two_sheets(){unsafe{
    let (h,p)=window();let s=&mut *p;put(s,"One paragraph only");select_range(s.edit,4,4);command(h,p,Cmd::PageBreak);let s=&mut *p;
    assert_eq!(s.pages.len(),2);assert_eq!(s.view.active,1,"cursor is on the new page");let d=dims(h,s);assert!(d.sheet(s.view.scroll,1).top<d.bottom);
    let q=spot(h,s,s.pages[1].min).unwrap();assert_eq!(q.sheet,1);assert!((q.y-d.sheet(s.view.scroll,1).top as f32-s.setup.top as f32*d.k).abs()<2.0,"the text begins at the top margin of page 2");
    settled(s);command(h,p,Cmd::PageBreak);assert_eq!((*p).pages.len(),1,"a second press removes the break");
    // Right at the end of the document, and twice in a row.
    let s=&mut *p;let n=text_length(s.edit);select_range(s.edit,n,n);command(h,p,Cmd::PageBreak);let s=&mut *p;assert_eq!(s.pages.len(),2);assert_eq!(s.view.active,1);put(s,"next");command(h,p,Cmd::PageBreak);let s=&mut *p;assert_eq!(s.pages.len(),3);assert_eq!(s.view.active,2);settled(s);
    s.dirty=false;DestroyWindow(h);
}}
#[test]fn breaks_inside_paragraphs(){unsafe{
    let (h,p)=window();let s=&mut *p;let text=|s:&State|String::from_utf16_lossy(&raw_units(s.edit).unwrap());
    let dir=std::env::temp_dir().join(format!("office-ff-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let file=dir.join("b.docx");
    fs::write(&file,docx::encode_docx(&Document::from_text("one\u{c}two\n\u{c}\nthree\nlast\u{c}")).unwrap()).unwrap();open_input(s,&file).unwrap();s.pages.clear();ensure_pages(s);assert_eq!(text(s),"one\u{c}two\r\u{c}\rthree\rlast\u{c}");
    assert_eq!(s.pages.iter().map(|r|(r.min,r.max)).collect::<Vec<_>>(),[(0,4),(4,10),(10,21),(21,21)]);let dc=GetDC(null_mut());for (i,r) in s.pages.clone().iter().enumerate(){rendered_page(s.edit,dc,s.setup,&[*r],&s.parts,i+1,4).unwrap();}ReleaseDC(null_mut(),dc);
    // An untouched save keeps the break elements; an edit beside one keeps it too.
    let (b,_)=docx_output(s).unwrap();fs::write(&file,b).unwrap();assert_eq!(docx::read_docx(&file).unwrap().plain(),"one\u{c}two\n\u{c}\nthree\nlast\u{c}");
    select_range(s.edit,4,4);put(s,"X");settled(s);assert_eq!(s.pages.len(),4);let (b,_)=docx_output(s).unwrap();fs::write(&file,b).unwrap();assert_eq!(docx::read_docx(&file).unwrap().plain(),"one\u{c}Xtwo\n\u{c}\nthree\nlast\u{c}");
    // The page break button removes such a break at the top of its page.
    select_range(s.edit,4,4);command(h,p,Cmd::PageBreak);let s=&mut *p;assert_eq!(text(s),"oneXtwo\r\u{c}\rthree\rlast\u{c}");assert_eq!(s.pages.len(),3);select_range(s.edit,10,10);command(h,p,Cmd::PageBreak);let s=&mut *p;assert_eq!(text(s),"oneXtwo\r\rthree\rlast\u{c}");settled(s);
    s.dirty=false;DestroyWindow(h);fs::remove_dir_all(dir).unwrap();
}}
#[test]fn edits_flow_like_a_full_measure(){unsafe{
    let (h,p)=window();let s=&mut *p;let mut d=Document::default();for i in 0..160{let mut q=Document::from_text(&format!("Paragraph {i} {}","some words that wrap over the line ".repeat(1+i%5))).paragraphs.remove(0);q.page_break_before=i==70||i==71;d.paragraphs.push(q);}
    load_document(s.edit,&d).unwrap();s.pages.clear();ensure_pages(s);place(h,s);let n=s.pages.len();assert!(n>5);
    let starts:Vec<i32>=s.pages.iter().map(|p|p.min).collect();
    for (at,del,text) in [(starts[1],0,"x"),(starts[2]+40,0,"new words here "),(starts[3]-3,6,""),(5,200,"short"),(starts[2],1,""),(starts[4]-1,1,""),(30,0,"\r\r\r\r\r\r\r\r"),(starts[3]+10,900,"")]{
        select_range(s.edit,at,at+del);sync(h,s,false);put(s,text);settled(s);
        let q=spot(h,s,s.pages[s.view.active].min).unwrap();assert_eq!(q.sheet,s.view.active);assert!((q.y-q.top-s.setup.top as f32*q.k).abs()<2.0,"the active page starts at its margin");
    }
    for _ in 0..6{send(s.edit,EM_UNDO,0,0);settled(s);}s.dirty=false;DestroyWindow(h);
}}
#[test]fn clicks_and_selection_cross_pages(){unsafe{
    let (h,p)=window();let s=&mut *p;load_document(s.edit,&Document::from_text(&(0..220).map(|i|format!("Line number {i}")).collect::<Vec<_>>().join("\n"))).unwrap();s.pages.clear();ensure_pages(s);place(h,s);assert!(s.pages.len()>=4);
    // Bring the gap between two sheets into view and click on the second one.
    let d=dims(h,s);scroll_to(h,s,d.list[0].bottom-200);let d=dims(h,s);let r=d.sheet(s.view.scroll,1);let m=|v:i32|(v as f32*d.k) as i32;let r=RECT{left:r.left+m(1440),top:r.top+m(1440),..r};let (frame,cp)=hit(h,s,r.left+2,r.top+4);assert_eq!(frame,1);assert_eq!(cp,s.pages[1].min);
    let q=spot(h,s,s.pages[1].min+300).unwrap();assert_eq!(hit(h,s,q.x as i32+1,q.y as i32+5).1,s.pages[1].min+300);
    // Drag from the end of the first sheet to the second and back past the start.
    let start=s.pages[0].max-30;let q=spot(h,s,start).unwrap();let lp=|x:i32,y:i32|((y-d.top) as isize)<<16|((x-d.left) as isize&0xffff);SendMessageW(s.edit,WM_LBUTTONDOWN,1,lp(q.x as i32,q.y as i32+5));let y=r.top+40;SendMessageW(s.edit,WM_MOUSEMOVE,1,lp(r.left+80,y));let sel=selection(s.edit);assert_eq!(sel.min,start);assert!(sel.max>s.pages[1].min);assert_eq!(s.view.active,1);
    SendMessageW(s.edit,WM_MOUSEMOVE,1,lp(r.left+80,d.top+2));let sel=selection(s.edit);assert_eq!(sel.max,start,"dragging back turns the selection around");assert_eq!(s.view.active,0);SendMessageW(s.edit,WM_LBUTTONUP,0,0);
    go_to_sheet(h,s,3);assert_eq!(s.view.active,3);assert_eq!(selection(s.edit).min,s.pages[3].min);assert_eq!(visible_sheet(h,s),3);
    command(h,p,Cmd::Across);let s=&mut *p;let d=dims(h,s);assert_eq!(d.sheet(0,0).top,d.sheet(0,1).top);assert!(d.sheet(0,1).left>=d.sheet(0,0).right);assert!(d.sheet(0,1).right<=d.right);settled(s);
    s.dirty=false;DestroyWindow(h);
}}
#[test]fn columns_flow_print_and_round_trip(){unsafe{
    let (h,p)=window();let s=&mut *p;let mut d=Document::from_text(&(0..150).map(|i|format!("Entry {i} with a few words")).collect::<Vec<_>>().join("\n"));d.paragraphs[140].page_break_before=true;d.setup.columns=2;d.setup.gutter=720;
    let dir=std::env::temp_dir().join(format!("office-columns-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let file=dir.join("two.docx");fs::write(&file,docx::encode_docx(&d).unwrap()).unwrap();
    assert_eq!(docx::read_docx(&file).unwrap().setup,d.setup);open_input(s,&file).unwrap();s.pages.clear();ensure_pages(s);place(h,s);assert_eq!(s.setup.columns,2);
    let at=raw_units(s.edit).unwrap().iter().enumerate().filter(|v|*v.1==13).nth(139).unwrap().0 as i32+1;let cut=s.pages.iter().position(|r|r.min==at).expect("a page break starts a new sheet, not a column");assert_eq!(s.pages.len(),cut+1);
    let c=core(s.edit).unwrap();let l=&c.pages.pages[0].lines;let second=l.iter().find(|v|v.x>s.setup.width as f32/2.0).unwrap();assert_eq!(second.top,l[0].top);assert!(second.x>l[0].x+frame_width(s.setup) as f32);settled(s);
    let pdf=dir.join("two.pdf");export_pdf(s.edit,s.setup,&s.parts,&pdf).unwrap();assert!(String::from_utf8_lossy(&fs::read(&pdf).unwrap()).contains(&format!("/Count {}",cut+1)));
    // Changing the number keeps everything else in the original file.
    s.setup.columns=3;save_to(s,&file);assert_eq!(docx::read_docx(&file).unwrap().setup.columns,3);s.dirty=false;DestroyWindow(h);fs::remove_dir_all(dir).unwrap();
}}
unsafe fn save_to(s:&mut State,path:&Path){unsafe{let (b,_)=docx_output(s).unwrap();fs::write(path,b).unwrap();}}
#[test]fn sections_in_the_window(){unsafe{
    let (h,p)=window();let s=&mut *p;let d=Document::from_text("First part\nWide part\nLast part");load_document(s.edit,&d).unwrap();s.parts.header="Same everywhere".into();s.pages.clear();ensure_pages(s);
    let at=|s:&State,t:&str|{let raw=raw_units(s.edit).unwrap();let q:Vec<u16>=t.encode_utf16().collect();raw.windows(q.len()).position(|w|w==q).unwrap() as i32};
    let k=at(s,"Wide");select_range(s.edit,k,k);review::section_break(s,0).unwrap();let k=at(s,"Last");select_range(s.edit,k,k);review::section_break(s,0).unwrap();assert_eq!(s.pages.len(),3);
    // The paper is changed for the section at the cursor only.
    let k=at(s,"Wide")+2;select_range(s.edit,k,k);let q=here(s);assert_eq!(set_here(s,PageSetup{width:q.height,height:q.width,..q}),"Applied to this section only.");assert_eq!((0..3).map(|i|paper_of(s,i).width).collect::<Vec<_>>(),[11906,16838,11906]);assert_eq!(s.setup.width,11906);
    place(h,s);let d=dims(h,s);assert!(d.list[1].right-d.list[1].left>d.list[0].right-d.list[0].left);assert!((d.list[1].left+d.list[1].right-d.list[0].left-d.list[0].right).abs()<4,"sheets stand in the middle");
    // Return inside a section does not repeat its break.
    send(s.edit,0xc2,1,wide("\r").as_ptr() as isize);assert_eq!(core(s.edit).unwrap().s.parts_of().len(),2);send(s.edit,EM_UNDO,0,0);
    let dir=std::env::temp_dir().join(format!("office-parts-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let pdf=dir.join("parts.pdf");export_pdf(s.edit,s.setup,&s.parts,&pdf).unwrap();let b=fs::read(&pdf).unwrap();let t=String::from_utf8_lossy(&b);assert_eq!((t.matches("/MediaBox [0 0 841.90 595.30]").count(),t.matches("/MediaBox [0 0 595.30 841.90]").count()),(1,2));
    let mut d=extract(s.edit).unwrap();d.setup=s.setup;d.parts=s.parts.clone();let b=docx::encode_docx(&d).unwrap();let file=dir.join("sections.docx");fs::write(&file,&b).unwrap();let back=docx::read_docx(&file).unwrap();assert_eq!(back,d,"every section names the same header");
    if let Some(o)=std::env::var_os("OFFICE_DUMP"){fs::write(Path::new(&o).join("sections.docx"),&b).unwrap();}
    // Joining them again gives one paper.
    for _ in 0..2{let k=at(s,"Last");select_range(s.edit,k,k);review::join_section(s).unwrap();}s.pages.clear();ensure_pages(s);assert_eq!(s.pages.len(),1);assert!(review::join_section(s).is_err());s.dirty=false;DestroyWindow(h);fs::remove_dir_all(dir).unwrap();
}}
}
