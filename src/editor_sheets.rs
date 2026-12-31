//! Spreadsheets in the shared window: the grid with its headings, formula bar and sheet tabs.
//! The workbook itself lives in `book.rs`; everything that changes it goes through one undoable step.
use super::*;
use std::result::Result::Ok;use std::collections::HashMap;use std::sync::Arc;
use crate::book::{Book,Sheet,Item,Note,Ink,Column,px_width};use crate::book_ops::{Clip,Known,Mark,Total,Way,self};
use crate::calc::{At,Rect,Value,Node,Op,Corner,Ref,Shift,ROWS,COLS,self,cell_name,col_name,read_cell};use crate::{calc_fn,number,xlsx,xlsx_write,objects::{self,Object}};
use crate::sheet_view::{self as view,Lens,Slot,Ways,block};use things::Pick;
#[path="editor_sheets_tools.rs"]mod tools;#[path="editor_sheets_ready.rs"]mod ready;#[path="editor_sheets_pick.rs"]pub(super) mod pick;#[path="editor_sheets_pivot.rs"]mod pivots;
pub(super) use tools::{Sh,active,code,command_for,has_menu,hint,home,tools,chart_data,table_here,insert_file,glyph as sign};pub(super) use pivots::here as pivot_here;pub(in crate::ui) use ready::{BOOKS,cover};
type Out<T=()>=std::result::Result<T,String>;
/// What is selected and shown on one sheet.
#[derive(Clone,Debug,PartialEq)]pub(super) struct Spot{pub top:At,pub cur:At,/// Where an extended selection began.
    pub from:At,pub picked:Vec<Rect>,pub zoom:u32}
#[derive(Clone,Copy,Debug,PartialEq)]enum Drag{Pick,Heads(bool),Size{col:bool,i:u32,start:i32,was:f32},Fill(Rect),Move{by:(i64,i64)},Thumb{down:bool,off:i32},Tab{id:u32,x:i32,moved:bool},Point,Field(pivots::Pull)}
/// A cell that is being written in.
struct Typing{sheet:u32,at:At,start:String,/// Arrow keys leave the cell instead of moving the cursor.
    quick:bool,/// The part of the text that was put in by pointing at cells, in UTF-16 units.
    point:Option<(usize,usize,At,At)>,list:Vec<(String,String,String)>,choice:usize,font:HFONT}
/// Colours of the ranges a formula uses.
const COLORS:[u32;7]=[0x2f6fd0,0xc0392b,0x8a4fc7,0x2f9e62,0xdd6b20,0x1698a6,0xb5367f];
pub(super) struct Desk{pub b:Book,pub grid:HWND,field:HWND,cell:HWND,name:HWND,pub spots:HashMap<u32,Spot>,typing:Option<Typing>,drag:Option<Drag>,known:HashMap<usize,Known>,total:Option<Total>,/// The range that was copied, with a dashed line around it.
    ants:Option<(u32,Rect)>,brush:Option<(Clip,bool)>,pub formulas:bool,quiet:bool,size:(i32,i32,i32),tabs:Vec<(RECT,u32)>,first_tab:usize,over:Option<(At,i32,i32)>,/// Number of the shown page of the print view.
    pub preview:Option<usize>,line:(u8,Ink),last:(i32,i32),/// Ending for the file it came from.
    pub kind:String,turn:i32,hits:Vec<(RECT,Hit)>,hot:Option<Hit>,version:u32,/// The panel with the fields of a pivot table, how far its list is scrolled, and how wide it was last.
    pub panel:bool,roll:i32,aside:i32}
#[derive(Clone,Copy,Debug,PartialEq)]enum Hit{NewTab,TabsLeft,TabsRight,Accept,Cancel,Function,List(usize),Arrow,Filter(At),Names,Pivot(pivots::Part)}
impl Drop for Desk{fn drop(&mut self){unsafe{if !self.grid.is_null()&&IsWindow(self.grid)!=0{DestroyWindow(self.grid);}}}}
impl Desk{
    pub fn id(&self)->u32{self.b.now().id}
    pub fn spot(&self)->Spot{self.spots.get(&self.id()).cloned().unwrap_or_else(||spot_of(self.b.now()))}
    fn spot_mut(&mut self)->&mut Spot{let s=self.b.now().clone();self.spots.entry(s.id).or_insert_with(||spot_of(&s))}
    pub fn at(&self)->At{self.spot().cur}
    pub fn picked(&self)->Vec<Rect>{self.spot().picked}
    /// The last chosen range.
    pub fn area(&self)->Rect{let p=self.spot();*p.picked.last().unwrap_or(&Rect::one(p.cur))}
    pub fn zoom(&self)->u32{self.spot().zoom}
}
fn spot_of(s:&Sheet)->Spot{let top=(s.top.0.max(s.hold.0),s.top.1.max(s.hold.1));Spot{top,cur:s.cursor,from:s.cursor,picked:if s.picked.is_empty(){vec![Rect::one(s.cursor)]}else{s.picked.clone()},zoom:s.zoom.clamp(20,400)}}
unsafe fn read(h:HWND)->String{unsafe{let n=GetWindowTextLengthW(h).max(0) as usize;let mut b=vec![0u16;n+1];let n=GetWindowTextW(h,b.as_mut_ptr(),n as i32+1).max(0) as usize;String::from_utf16_lossy(&b[..n]).replace("\r\n","\n")}}
unsafe fn write(h:HWND,t:&str){unsafe{SetWindowTextW(h,wide(&t.replace('\n',"\r\n")).as_ptr());}}
fn desk(s:&mut State)->&mut Desk{s.book.as_mut().expect("no workbook")}

// ---- files
fn bad(t:impl Into<String>)->io::Error{io::Error::other(t.into())}
unsafe fn take(s:&mut State,b:Book,kind:&str)->io::Result<()>{unsafe{
    slides::leave(s);leave(s);blank(s);let hwnd=GetParent(s.host);let class=wide("RustOfficeGrid");let wc=WNDCLASSW{style:CS_DBLCLKS,lpfnWndProc:Some(grid_proc),hInstance:GetModuleHandleW(null()),lpszClassName:class.as_ptr(),..std::mem::zeroed()};RegisterClassW(&wc);
    let grid=CreateWindowExW(0,class.as_ptr(),wide("Cells").as_ptr(),WS_CHILD|WS_CLIPCHILDREN|WS_CLIPSIBLINGS|WS_TABSTOP,0,0,400,300,hwnd,40usize as HMENU,GetModuleHandleW(null()),null());if grid.is_null(){return Err(bad("The cells could not be shown."));}
    let edit=|id:usize,style:u32|{let e=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|style,0,0,50,20,grid,id as HMENU,GetModuleHandleW(null()),null());send(e,0xc5,32767,0);SetWindowSubclass(e,Some(edit_proc),id,hwnd as usize);e};
    let many=(ES_MULTILINE|ES_AUTOVSCROLL|ES_WANTRETURN) as u32;let (cell,field,name)=(edit(1,many),edit(2,many|WS_VISIBLE),edit(3,WS_VISIBLE|ES_AUTOHSCROLL as u32));let font=cached_font(13*GetDpiForWindow(hwnd).max(96) as i32/96,400) as usize;send(field,WM_SETFONT,font,1);send(name,WM_SETFONT,font,1);
    s.ruler=false;s.tab=0;s.gallery=false;s.view.across=false;s.pages=vec![Range{min:0,max:0}];s.things=things::Things::default();
    s.book=Some(Desk{b,grid,field,cell,name,spots:HashMap::new(),typing:None,drag:None,known:HashMap::new(),total:None,ants:None,brush:None,formulas:false,quiet:false,size:(400,300,96),tabs:vec![],first_tab:0,over:None,preview:None,line:(4,Ink::Auto),last:(0,0),kind:kind.into(),turn:0,hits:vec![],hot:None,version:0,panel:true,roll:0,aside:0});
    s.dirty=false;settle_view(hwnd,s);Ok(())
}}
pub(super) fn leave(s:&mut State){if s.book.take().is_some(){things::forget(s.edit);s.things=things::Things::default();s.pages.clear();s.ruler=true;s.zoom=100;if s.tab>8{s.tab=0;}}}
pub(super) fn opens(kind:&str)->bool{matches!(kind,"xlsx"|"xlsm"|"xltx"|"xltm"|"csv"|"tsv")}
pub(super) unsafe fn open(s:&mut State,path:&Path)->io::Result<()>{unsafe{
    if fs::metadata(path)?.len()>300*1024*1024{return Err(bad("Workbooks can be up to 300 MB."));}let kind=ext(path);let bytes=fs::read(path)?;let title=path.file_stem().map_or("Sheet1".into(),|n|n.to_string_lossy().into_owned());
    let (mut b,plain)=if matches!(kind.as_str(),"csv"|"tsv"){(xlsx::open_csv(&bytes,&title),true)}else{(xlsx::open(&bytes)?,false)};
    let made=matches!(kind.as_str(),"xltx"|"xltm");if made{for t in b.pack.types.values_mut(){*t=t.replace("template.macroEnabled.main+xml","sheet.macroEnabled.main+xml").replace("template.main+xml","sheet.main+xml");}}
    let macros=b.pack.types.values().any(|t|t.contains("macroEnabled"));if b.sheets.is_empty(){return Err(bad("This workbook has no sheets."));}let ids:Vec<u32>=b.sheets.iter().filter(|s|s.is_cells()).map(|s|s.id).collect();
    if plain{for i in &ids{let u=b.sheet(*i).unwrap().used();for c in u.c0..=u.c1.min(u.c0+60){let w=view::best_width(&b,b.sheet(*i).unwrap(),c,Some((0,400)));if let Some(w)=w&&w>b.sheet(*i).unwrap().col_px(c){b.sheet_mut(*i).unwrap().change_column(c,c,&|k|k.width=Some(px_width(w.min(420.0))));}}}b.undo.clear();}
    take(s,b,if macros{"xlsm"}else if plain{&kind}else{"xlsx"})?;if made{s.name=title;s.status="A new workbook made from this file; the file itself stays as it is.".into();return Ok(());}
    s.path=Some(path.to_path_buf());s.protected=Some(path.to_path_buf());s.status=if macros{"The macros in this file are kept but cannot run here. Save asks for a new name, so the original stays as it is."}else{"Opened as a copy. Save asks for a new name, so the original stays as it is."}.into();Ok(())
}}
pub(super) unsafe fn blank_book(s:&mut State,n:usize)->io::Result<()>{unsafe{
    let b=ready::build(n);take(s,b,"xlsx")?;let used:Vec<String>=tabs::all().into_iter().map(|h|tabs::title(h)).collect();let name=if n==0{"Workbook"}else{BOOKS[n.min(BOOKS.len()-1)]};s.dirty=n>0;s.name=(1..).map(|i|if i==1{name.to_owned()}else{format!("{name} {i}")}).find(|n|!used.contains(n)).unwrap();s.status="Type into a cell. Start with = to calculate, for example =SUM(A1:A5).".into();Ok(())
}}
/// The file as it would be saved now.
pub(super) unsafe fn output(s:&mut State,kind:&str)->io::Result<Vec<u8>>{unsafe{
    let d=s.book.as_mut().ok_or_else(||bad("No workbook"))?;
    if matches!(kind,"csv"|"tsv"){let t=xlsx::csv(&d.b,d.b.now(),if kind=="csv"{','}else{'\t'});let mut v=vec![0xef,0xbb,0xbf];v.extend(t.as_bytes());return Ok(v);}
    // Cursor and scroll position belong to the file as well.
    let spots=d.spots.clone();for (id,p) in spots{if let Some(s)=d.b.sheet(id)&&(s.cursor!=p.cur||s.top!=p.top||s.picked!=p.picked||s.zoom!=p.zoom)&&let Some(s)=d.b.sheet_mut(id){s.cursor=p.cur;s.top=p.top;s.picked=p.picked;s.zoom=p.zoom;}}
    if kind=="xlsm"||!d.b.pack.types.values().any(|t|t.contains("macroEnabled")){return xlsx_write::save(&d.b);}
    // An .xlsx file cannot hold macros.
    let had=d.b.pack.clone();for t in d.b.pack.types.values_mut(){*t=t.replace("sheet.macroEnabled.main+xml","sheet.main+xml").replace("application/vnd.ms-excel.","application/vnd.openxmlformats-officedocument.spreadsheetml.");}
    let gone:Vec<String>=d.b.pack.parts.keys().filter(|k|k.to_lowercase().contains("vba")).cloned().collect();for k in &gone{d.b.pack.parts.remove(k);}
    for (k,v) in d.b.pack.parts.iter_mut(){if k.ends_with("workbook.xml.rels"){let mut t=String::from_utf8_lossy(v).into_owned();while let Some(i)=t.find("vbaProject"){let a=t[..i].rfind("<Relationship ").unwrap_or(i);let e=t[i..].find('>').map_or(t.len(),|n|i+n+1);if a==i{break;}t.replace_range(a..e,"");}*v=t.into_bytes().into();}}
    let r=xlsx_write::save(&d.b);d.b.pack=had;r
}}
pub(super) unsafe fn save(hwnd:HWND,p:*mut State,force:bool)->bool{unsafe{
    if !settle(hwnd,p){return false;}let s=&mut *p;things::end_text(hwnd,s,true);let own=desk(s).kind.clone();let current=s.path.clone();let name=current.as_ref().and_then(|p|p.file_stem()).map(|n|if s.protected.is_some(){format!("{}-edited",n.to_string_lossy())}else{n.to_string_lossy().into_owned()}).unwrap_or_else(||s.name.clone());let first=if own=="xlsm"{"xlsm"}else{"xlsx"};
    let filter=if own=="xlsm"{"Workbook with macros (*.xlsm)\0*.xlsm\0Workbook (*.xlsx)\0*.xlsx\0Values of this sheet (*.csv)\0*.csv\0Values of this sheet, tabs (*.tsv)\0*.tsv\0\0"}else{"Workbook (*.xlsx)\0*.xlsx\0Values of this sheet (*.csv)\0*.csv\0Values of this sheet, tabs (*.tsv)\0*.tsv\0\0"};
    let path=if force||current.is_none()||s.protected.is_some(){let Some(p)=protect::pick(hwnd,true,&format!("{name}.{first}"),first,filter) else{return false};p}else{current.unwrap()};let kind=ext(&path);let text=matches!(kind.as_str(),"csv"|"tsv");
    if own=="xlsm"&&kind=="xlsx"&&MessageBoxW(hwnd,wide("An .xlsx file cannot hold macros. Save without them?").as_ptr(),wide("Save workbook").as_ptr(),MB_YESNO|MB_ICONQUESTION)!=IDYES{return false;}
    if text&&MessageBoxW(hwnd,wide("This format keeps only the values of the current sheet, without formulas, formats, charts and other sheets. Continue?").as_ptr(),wide("Save values").as_ptr(),MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2)!=IDYES{return false;}
    let stop=if s.protected.as_ref().is_some_and(|q|same_path(q,&path)){Some("Choose a different filename to protect the original.".to_owned())}else if !matches!(kind.as_str(),"xlsx"|"xlsm"|"csv"|"tsv")||kind=="xlsm"&&own!="xlsm"{Some("Workbooks are saved as .xlsx files.".into())}else{output(s,&kind).and_then(|b|docx::atomic_write(&path,&b)).err().map(|e|format!("Save failed: {e}"))};
    let done=stop.is_none();if let Some(t)=stop{s.status=t;}else{clear_snapshot(s);s.path=Some(path.clone());s.protected=None;s.dirty=false;s.status="Saved".into();desk(s).kind=kind;record(s.owner,&path);tabs::refresh();}repaint(hwnd,s);done
}}

// ---- where things stand
/// The visible part of a sheet in pixels of the grid window.
struct Frame{u:f32,k:f32,w:i32,h:i32,bar:i32,x0:i32,y0:i32,x1:i32,y1:i32,rows:Vec<Slot>,cols:Vec<Slot>,/// How many of the slots stay in place.
    held:(usize,usize)}
fn frame_of(d:&Desk)->Frame{
    let (w,h,dpi)=d.size;let w=w-pivots::room(d);let u=dpi as f32/96.0;let px=|v:f32|(v*u).round() as i32;let s=d.b.now();let p=d.spot();let k=u*p.zoom as f32/100.0;let l=Lens{s,k};let bar=px(32.0);let (x1,y1)=((w-px(14.0)).max(0),(h-px(28.0)).max(0));
    let mut x0=0;let mut y0=bar;if s.heads{y0+=(20.0*k).clamp(13.0*u,30.0*u) as i32;let last=l.row_at(p.top.0,(y1-y0).max(0) as i64)+1;x0=((last.to_string().len().max(3) as f32*7.0+12.0)*k.clamp(0.7*u,1.6*u)) as i32;}
    let mut rows=l.row_slots(0,s.hold.0.wrapping_sub(1).min(ROWS),y0,y1);let mut cols=l.col_slots(0,s.hold.1.wrapping_sub(1).min(COLS),x0,x1);if s.hold.0==0{rows.clear();}if s.hold.1==0{cols.clear();}let held=(rows.len(),cols.len());
    let (y,x)=(rows.last().map_or(y0,|s|s.at+s.size),cols.last().map_or(x0,|s|s.at+s.size));rows.extend(l.row_slots(p.top.0.max(s.hold.0),ROWS-1,y,y1));cols.extend(l.col_slots(p.top.1.max(s.hold.1),COLS-1,x,x1));
    Frame{u,k,w,h,bar,x0,y0,x1,y1,rows,cols,held}
}
impl Frame{
    fn px(&self,v:f32)->i32{(v*self.u).round() as i32}
    fn on_cells(&self,x:i32,y:i32)->bool{x>=self.x0&&x<self.x1&&y>=self.y0&&y<self.y1}
    /// The nearest cell to a point.
    fn near(&self,x:i32,y:i32)->At{let f=|v:&[Slot],p:i32|v.iter().find(|s|p<s.at+s.size).or(v.last()).map_or(0,|s|s.i);(f(&self.rows,y),f(&self.cols,x))}
    fn range(v:&[Slot],a:u32,b:u32)->Option<(i32,i32,bool,bool)>{let i=v.iter().position(|s|s.i>=a&&s.i<=b)?;let j=v.iter().rposition(|s|s.i>=a&&s.i<=b)?;Some((v[i].at,v[j].at+v[j].size,i==0||v[i].i==a||v[i-1].i+1>=a,j+1==v.len()&&v[j].i==b||v[j].i==b||v.get(j+1).is_some()))}
    fn rect(&self,r:&Rect)->Option<RECT>{let y=Self::range(&self.rows,r.r0,r.r1)?;let x=Self::range(&self.cols,r.c0,r.c1)?;Some(RECT{left:x.0,top:y.0,right:x.1,bottom:y.1})}
    /// The corner of cell A1 for things that lie over the cells of the moving part.
    fn origin(&self,l:&Lens)->(f32,f32){let (c,r)=(self.cols.get(self.held.1).or(self.cols.last()),self.rows.get(self.held.0).or(self.rows.last()));(c.map_or(self.x0 as f32,|c|c.at as f32-l.cols(0,c.i) as f32),r.map_or(self.y0 as f32,|r|r.at as f32-l.rows(0,r.i) as f32))}
}
unsafe fn offset(hwnd:HWND,d:&Desk)->(i32,i32){unsafe{let mut q=POINT{x:0,y:0};MapWindowPoints(d.grid,hwnd,&mut q,1);(q.x,q.y)}}
/// Corner of the sheet in the main window and pixels for each twip, for shapes and charts.
pub(super) unsafe fn origin(hwnd:HWND,s:&State)->Option<(f32,f32,f32)>{unsafe{let d=s.book.as_ref()?;let f=frame_of(d);let (x,y)=f.origin(&Lens{s:d.b.now(),k:f.k});let o=offset(hwnd,d);Some((x+o.0 as f32,y+o.1 as f32,f.k/15.0))}}
pub(super) unsafe fn layout(hwnd:HWND,s:&mut State){unsafe{
    ShowWindow(s.host,SW_HIDE);let live=pages::live(s);let top=ribbon_bottom(s);let (_,h,dpi)=logical_size(hwnd);let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);let Some(d)=&mut s.book else{return};let g=d.grid;
    if !live{ShowWindow(g,SW_HIDE);return;}let y=top*dpi/96;MoveWindow(g,0,y,r.right,((h-STATUS)*dpi/96-y).max(0),0);if d.size.2!=dpi{let font=cached_font(13*dpi/96,400) as usize;send(d.field,WM_SETFONT,font,1);send(d.name,WM_SETFONT,font,1);}let mut q:RECT=std::mem::zeroed();GetClientRect(g,&mut q);d.size=(q.right,q.bottom,dpi);ShowWindow(g,SW_SHOWNA);place(s);InvalidateRect(g,null(),0);
}}
/// Put the boxes for typing in their places.
unsafe fn place(s:&mut State){unsafe{
    let show=s.book.as_ref().is_some_and(|d|d.preview.is_none());let d=desk(s);let f=frame_of(d);let p=|v:f32|f.px(v);let (a,b)=(if show{SW_SHOWNA}else{SW_HIDE},p(8.0));ShowWindow(d.name,a);ShowWindow(d.field,a);MoveWindow(d.name,p(14.0),b,p(78.0),p(17.0),1);let left=p(192.0);MoveWindow(d.field,left,b,(f.w-left-p(12.0)).max(20),p(18.0),1);
    let Some(t)=&d.typing else{ShowWindow(d.cell,SW_HIDE);return};if t.sheet!=d.id()||!show{ShowWindow(d.cell,SW_HIDE);return;}
    let area=d.b.now().merged(t.at).unwrap_or(Rect::one(t.at));let Some(r)=f.rect(&area) else{ShowWindow(d.cell,SW_HIDE);return};let text=wide(&(read(d.cell)+"W"));let dc=GetDC(d.cell);let old=SelectObject(dc,t.font);let mut z=RECT{left:0,top:0,right:10,bottom:0};DrawTextW(dc,text.as_ptr(),-1,&mut z,DT_CALCRECT|DT_NOPREFIX);
    let room=(f.x1-r.left-p(2.0)).max(p(40.0));let mut wide_=(r.right-r.left).max(z.right+p(6.0));if wide_>room{wide_=room;}z=RECT{left:0,top:0,right:wide_-p(6.0),bottom:0};DrawTextW(dc,text.as_ptr(),-1,&mut z,DT_CALCRECT|DT_NOPREFIX|DT_WORDBREAK|DT_EDITCONTROL);SelectObject(dc,old);ReleaseDC(d.cell,dc);
    let high=(r.bottom-r.top).max(z.bottom+p(3.0)).min(f.y1-r.top);let w=p(1.0).max(1);SetWindowPos(d.cell,HWND_TOP,r.left+w,r.top+w,wide_-2*w,high-2*w,SWP_NOACTIVATE|SWP_SHOWWINDOW);
}}
pub(super) unsafe fn repaint(hwnd:HWND,s:&State){unsafe{InvalidateRect(hwnd,null(),0);if let Some(d)=&s.book{InvalidateRect(d.grid,null(),0);}}}
/// Scroll so that a cell can be seen.
fn reveal(d:&mut Desk,a:At){
    let f=frame_of(d);let s=d.b.now().clone();let l=Lens{s:&s,k:f.k};let p=d.spot_mut();let (y,x)=(f.rows.get(f.held.0).map_or(f.y0,|s|s.at),f.cols.get(f.held.1).map_or(f.x0,|s|s.at));
    if a.0>=s.hold.0{if a.0<p.top.0{p.top.0=a.0;}else{let room=(f.y1-y) as i64;let mut t=a.0;let mut used=l.h(t) as i64;while t>p.top.0&&used+l.h(t-1) as i64<=room{t-=1;used+=l.h(t) as i64;}p.top.0=p.top.0.max(t);}}
    if a.1>=s.hold.1{if a.1<p.top.1{p.top.1=a.1;}else{let room=(f.x1-x) as i64;let mut t=a.1;let mut used=l.w(t) as i64;while t>p.top.1&&used+l.w(t-1) as i64<=room{t-=1;used+=l.w(t) as i64;}p.top.1=p.top.1.max(t);}}
}
/// Everything that follows a change of the workbook or its view.
unsafe fn settle_view(hwnd:HWND,s:&mut State){unsafe{
    let d=desk(s);d.known.clear();d.total=None;d.version+=1;let sheet=d.b.now().clone();let mut z=0;let list=sheet.items.iter().map(|i|{let (x,y)=xlsx::place_of(&sheet,i.at);let mut o=(*i.object).clone();z+=1024;o.place=objects::Place{wrap:objects::FRONT,x:((x+i.dx*4.0/3.0)*15.0).round() as i32,y:((y+i.dy*4.0/3.0)*15.0).round() as i32,z,..Default::default()};(i.id as i32,Arc::new(o))}).collect::<Vec<_>>();
    let gone:Vec<u32>=d.spots.keys().filter(|k|d.b.sheet(**k).is_none()).copied().collect();for g in gone{d.spots.remove(&g);}
    let cp=s.things.pick.as_ref().map(|p|p.cp);if let Some(c)=cp{match list.iter().find(|v|v.0==c){Some(v)=>s.things.pick=Some(Pick{cp:c,object:v.1.clone()}),None=>unpick(s)}}s.things.more.retain(|c|list.iter().any(|v|v.0==*c));s.things.version=s.things.version.wrapping_add(1);
    things::publish(s.edit,list);bar(s);if tools::table_here(s).is_none()&&s.tab==17||pivots::here(s).is_none()&&s.tab==18{s.tab=0;}{let d=desk(s);d.aside=pivots::room(d);}if !hwnd.is_null(){place(s);repaint(hwnd,s);}
}}
unsafe fn changed(hwnd:HWND,s:&mut State){unsafe{s.dirty=true;desk(s).ants=None;settle_view(hwnd,s);}}
/// Name box and formula bar show the active cell.
unsafe fn bar(s:&mut State){unsafe{
    let d=desk(s);d.quiet=true;let p=d.spot();let a=d.area();let name=if a.single()||d.b.now().merged(a.start())==Some(a){d.b.names.iter().find(|n|!n.hidden&&matches!(&n.node,Node::Ref(r) if r.sheet==Some(d.id())&&r.rect()==a)).map_or_else(||cell_name(p.cur),|n|n.name.clone())}else if d.drag==Some(Drag::Pick){format!("{} \u{d7} {}",a.rows(),a.cols())}else{cell_name(p.cur)};if GetFocus()!=d.name{write(d.name,&name);}
    if d.typing.is_none(){let secret=d.b.now().guard.is_some()&&d.b.style(d.b.now().style_at(p.cur)).secret;let t=if secret{String::new()}else{d.b.input_text(d.id(),p.cur)};if read(d.field)!=t{write(d.field,&t);}
        // Programs that read the screen aloud ask for the name of the window.
        let shown=d.b.shown(d.b.now(),p.cur,255).text;SetWindowTextW(d.grid,wide(&format!("{} {}",cell_name(p.cur),if shown.is_empty(){"empty"}else{&shown})).as_ptr());windows_sys::Win32::UI::Accessibility::NotifyWinEvent(0x800c,d.grid,0,0);}d.quiet=false;
}}
fn unpick(s:&mut State){s.things.pick=None;s.things.more.clear();s.things.crop=false;if s.tab==7{s.tab=s.things.back.take().filter(|t|*t!=7).unwrap_or(0);}}
/// Choose shapes or charts; the first one is shown on the ribbon.
pub(super) unsafe fn choose(hwnd:HWND,s:&mut State,v:&[i32]){unsafe{
    let all=things::floats(s.edit);let Some(f)=v.first().and_then(|c|all.iter().find(|f|f.cp==*c)) else{unpick(s);repaint(hwnd,s);return};let had=s.things.pick.is_some();s.things.pick=Some(Pick{cp:f.cp,object:f.object.clone()});s.things.more=v[1..].to_vec();if !had&&s.tab!=7{s.things.back=Some(s.tab);s.tab=7;}if v.len()>1{s.status=format!("{} objects selected",v.len());}repaint(hwnd,s);
}}
/// Run one undoable change on the chosen cells.
pub(super) unsafe fn run<T>(hwnd:HWND,p:*mut State,label:&str,f:impl FnOnce(&mut Book,u32,&[Rect])->Out<T>)->Option<T>{unsafe{
    let s=&mut *p;let d=desk(s);let (id,areas)=(d.id(),d.picked());let r=d.b.act(label,|b|f(b,id,&areas));match r{Ok(v)=>{changed(hwnd,s);Some(v)},Err(e)=>{settle_view(hwnd,s);s.status=e;repaint(hwnd,s);None}}
}}

// ---- objects over the cells
fn locate(s:&Sheet,x:i32,y:i32)->(At,f32,f32){let l=Lens{s,k:1.0};let (x,y)=(x.max(0) as f32/15.0,y.max(0) as f32/15.0);let at=(l.row_at(0,y as i64),l.col_at(0,x as i64));let c=xlsx::place_of(s,at);(at,((x-c.0)*0.75).max(0.0),((y-c.1)*0.75).max(0.0))}
fn step<T>(s:&mut State,label:&str,f:impl FnOnce(&mut Book,u32)->Out<T>)->io::Result<T>{let d=s.book.as_mut().ok_or_else(||bad("No workbook"))?;let id=d.id();if d.b.now().guard.is_some(){return Err(bad("This sheet is protected."));}d.b.act(label,|b|f(b,id)).map_err(bad)}
fn renew(i:&mut Item,s:&Sheet,mut o:Object){let place=o.place.clone();(i.at,i.dx,i.dy)=locate(s,place.x,place.y);o.place=i.object.place.clone();i.object=Arc::new(o);}
/// Objects with new looks or places, as one step.
pub(super) unsafe fn put(hwnd:HWND,s:&mut State,list:Vec<(i32,Object)>)->io::Result<()>{unsafe{
    let all=things::floats(s.edit);let order=list.iter().any(|(c,o)|all.iter().any(|f|f.cp==*c&&f.object.place.z!=o.place.z));step(s,"Change object",|b,id|{let sheet=b.sheet(id).ok_or("This sheet is gone.")?.clone();let mut z:HashMap<u32,i64>=all.iter().map(|f|(f.cp as u32,f.object.place.z)).collect();for (c,o) in list{z.insert(c as u32,o.place.z);let s=b.sheet_mut(id).unwrap();let i=s.items.iter_mut().find(|i|i.id==c as u32).ok_or("The object is gone.")?;let same=all.iter().any(|f|f.cp==c&&(f.object.place.x,f.object.place.y)==(o.place.x,o.place.y));if same{let mut o=o;o.place=i.object.place.clone();i.object=Arc::new(o);}else{renew(i,&sheet,o);}}if order{b.sheet_mut(id).unwrap().items.sort_by_key(|i|z.get(&i.id).copied().unwrap_or(0));}Ok(())})?;changed(hwnd,s);Ok(())
}}
/// Add objects, with the ranges a chart shows. Returns their numbers.
pub(super) unsafe fn add(hwnd:HWND,s:&mut State,list:Vec<(Object,Vec<[Option<Node>;3]>)>)->io::Result<()>{unsafe{
    let ids=step(s,"Insert object",|b,id|{let sheet=b.sheet(id).ok_or("This sheet is gone.")?.clone();if !sheet.is_cells(){return Err("Objects cannot be added to this kind of sheet.".into());}let mut next=b.sheets.iter().flat_map(|s|&s.items).map(|i|i.id).max().unwrap_or(0)+1;let mut v=vec![];for (o,data) in list{let place=o.place.clone();let mut o=o;o.place=objects::Place{wrap:objects::FRONT,..Default::default()};let (at,dx,dy)=locate(&sheet,place.x,place.y);b.sheet_mut(id).unwrap().items.push(Item{at,dx,dy,object:Arc::new(o),data,hold:0,raw:None,id:next});v.push(next as i32);next+=1;}Ok(v)})?;changed(hwnd,s);choose(hwnd,s,&ids);Ok(())
}}
/// Put a new object beside the active cell, inside the visible part.
pub(super) unsafe fn insert(hwnd:HWND,s:&mut State,mut o:Object,data:Vec<[Option<Node>;3]>)->io::Result<()>{unsafe{
    let d=desk(s);let f=frame_of(d);let sh=d.b.now().clone();let p=d.spot();let a=d.area();let (rx,ry)=(((f.x1-f.x0) as f32/f.k*15.0) as i32,((f.y1-f.y0) as f32/f.k*15.0) as i32);if o.w>rx*9/10&&rx>1500{o.h=(o.h as i64*(rx*9/10) as i64/o.w as i64) as i32;o.w=rx*9/10;}
    let t=xlsx::place_of(&sh,p.top);let (tx,ty)=((t.0*15.0) as i32,(t.1*15.0) as i32);let c=xlsx::place_of(&sh,(a.r0.min(ROWS-2),if a.cols()<COLS/2&&!sh.value(a.start()).is_empty(){a.c1+1}else{a.c0}));let mut x=(c.0*15.0) as i32+150;let mut y=(c.1*15.0) as i32+150;x=x.min(tx+rx-o.w-150).max(tx+60);y=y.min(ty+ry-o.h-150).max(ty+60);
    // Not over filled cells when there is room in sight beside or below them.
    let covers=|x:i32,y:i32|{let (a,b)=(locate(&sh,x,y).0,locate(&sh,x+o.w,y+o.h).0);sh.rows.range(a.0..=b.0).any(|(_,r)|r.cells.iter().any(|c|c.0>=a.1&&c.0<=b.1&&!c.1.v.is_empty()))};
    if covers(x,y){let u=sh.used();let e=xlsx::place_of(&sh,(u.r1+1,u.c1+1));let (ex,ey)=((e.0*15.0) as i32+150,(e.1*15.0) as i32+150);let ax=(c.0*15.0) as i32+150;for (nx,ny) in [(ex,y),(x,ey),(ax.min(tx+rx-o.w-150).max(tx+60),ey),(ex,ey)]{if nx>=tx&&ny>=ty&&nx+o.w<=tx+rx&&ny+o.h<=ty+ry&&!covers(nx,ny){x=nx;y=ny;break;}}}
    while things::floats(s.edit).iter().any(|f|(f.object.place.x-x).abs()<90&&(f.object.place.y-y).abs()<90){x+=300;y+=300;}o.place.x=x;o.place.y=y;add(hwnd,s,vec![(o,data)])
}}
pub(super) unsafe fn remove(hwnd:HWND,s:&mut State,ids:&[i32])->io::Result<()>{unsafe{step(s,"Delete object",|b,id|{b.sheet_mut(id).ok_or("This sheet is gone.")?.items.retain(|i|!ids.contains(&(i.id as i32)));Ok(())})?;unpick(s);changed(hwnd,s);focus(s);Ok(())}}
/// Take objects out and put others in their place, for grouping.
pub(super) unsafe fn swap(hwnd:HWND,s:&mut State,old:&[i32],new:Vec<Object>)->io::Result<()>{unsafe{
    let ids=step(s,"Group",|b,id|{let sheet=b.sheet(id).ok_or("This sheet is gone.")?.clone();let mut next=b.sheets.iter().flat_map(|s|&s.items).map(|i|i.id).max().unwrap_or(0)+1;let s=b.sheet_mut(id).unwrap();let at=s.items.iter().position(|i|old.contains(&(i.id as i32))).unwrap_or(s.items.len());s.items.retain(|i|!old.contains(&(i.id as i32)));let mut v=vec![];for (k,o) in new.into_iter().enumerate(){let p=o.place.clone();let mut o=o;o.place=objects::Place{wrap:objects::FRONT,..Default::default()};let (cell,dx,dy)=locate(&sheet,p.x,p.y);s.items.insert((at+k).min(s.items.len()),Item{at:cell,dx,dy,object:Arc::new(o),data:vec![],hold:0,raw:None,id:next});v.push(next as i32);next+=1;}Ok(v)})?;changed(hwnd,s);choose(hwnd,s,&ids);Ok(())
}}
/// The window that takes the keys while cells are shown.
pub(super) fn keys(s:&State)->Option<HWND>{s.book.as_ref().map(|d|if d.typing.is_some(){d.cell}else{d.grid})}
/// Which sheet is shown, and what is known about the chosen cells.
pub(super) fn standing(s:&mut State)->(String,String){
    let d=desk(s);let shown:Vec<u32>=d.b.sheets.iter().filter(|s|s.state==0).map(|s|s.id).collect();let place=format!("Sheet {} of {}",shown.iter().position(|i|*i==d.id()).unwrap_or(0)+1,shown.len());if d.preview.is_some()||d.typing.is_some(){return (place,String::new());}
    if d.total.is_none(){let a=d.picked();d.total=Some(d.b.total(d.id(),&a));}let t=d.total.as_ref().unwrap();if t.count<2{return (place,String::new());}let show=|v:f64|number::general(number::round_to(v,10),11);
    (place,if t.numbers==0{format!("Count: {}",t.count)}else{format!("Sum: {}   Average: {}   Count: {}   Lowest: {}   Highest: {}",show(t.sum),show(t.sum/t.numbers as f64),t.count,show(t.low),show(t.high))})
}
pub(super) fn whole(s:&mut State){if let Some(d)=&mut s.book{d.spot_mut().zoom=100;}}
/// The first page of the sheet as a picture.
pub(super) unsafe fn first_page(s:&mut State)->io::Result<Vec<u8>>{unsafe{
    let d=desk(s);let h=d.b.now().clone();let p=view::plan(&d.b,&h);if p.pages.is_empty(){return Err(bad("This sheet is empty."));}let total=p.pages.len();let screen=GetDC(null_mut());
    let r=view::record(screen,&d.b,&h,&p,0,&view::About{page:1,total,file:"",folder:""}).and_then(|r|r.image(screen,p.size.0*150/1440,p.size.1*150/1440));ReleaseDC(null_mut(),screen);file_menu::png(&r?)
}}
pub(super) unsafe fn focus(s:&State){unsafe{if let Some(d)=&s.book{SetFocus(if d.typing.is_some(){d.cell}else{d.grid});}}}

// ---- painting
/// Lines between the cells, clear enough for pale screens.
pub(super) const LINES:u32=0xc3c7ce;
unsafe fn words(dc:HDC,r:RECT,t:&str,size:i32,color:u32,weight:i32,align:u32){unsafe{if t.is_empty()||r.right<=r.left{return;}let mut r=r;let v=wide(t);let old=SelectObject(dc,cached_font(size,weight));SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,rgb(color));DrawTextW(dc,v.as_ptr(),-1,&mut r,DT_SINGLELINE|DT_VCENTER|DT_NOPREFIX|align);SelectObject(dc,old);}}
unsafe fn frame_box(dc:HDC,r:&RECT,c:u32,w:i32,dash:bool){unsafe{
    if !dash{block(dc,r.left,r.top,r.right,r.top+w,c);block(dc,r.left,r.bottom-w,r.right,r.bottom,c);block(dc,r.left,r.top,r.left+w,r.bottom,c);block(dc,r.right-w,r.top,r.right,r.bottom,c);return;}
    let n=(w*3).max(4);let mut x=r.left;while x<r.right{let e=(x+n).min(r.right);block(dc,x,r.top,e,r.top+w,c);block(dc,x,r.bottom-w,e,r.bottom,c);x+=2*n;}let mut y=r.top;while y<r.bottom{let e=(y+n).min(r.bottom);block(dc,r.left,y,r.left+w,e,c);block(dc,r.right-w,y,r.right,e,c);y+=2*n;}
}}
unsafe fn veil(dc:HDC,r:&RECT,c:u32,alpha:u32){unsafe{let mut g=null_mut();if GdipCreateFromHDC(dc,&mut g)==0{let b=objects::solid(alpha<<24|c);GdipFillRectangle(g,b.0,r.left as f32,r.top as f32,(r.right-r.left) as f32,(r.bottom-r.top) as f32);GdipDeleteGraphics(g);}}}
fn grown(s:&Sheet,mut r:Rect)->Rect{loop{let q=s.merges.iter().filter(|m|m.meet(&r).is_some()).fold(r,|r,m|r.join(m));if q==r{return r;}r=q;}}
unsafe fn paint(dc:HDC,hwnd:HWND,s:&mut State){unsafe{
    let t=theme(s.dark);let d=desk(s);d.hits.clear();let f=frame_of(d);block(dc,0,0,f.w,f.h,t.ribbon);if d.preview.is_some(){paint_pages(dc,s,&f);return;}
    let sheet=d.b.now().clone();let p=d.spot();let area=d.area();let one=(f.u.round() as i32).max(1);
    if !sheet.is_cells(){block(dc,0,f.bar,f.w,f.y1,t.canvas);words(dc,RECT{left:0,top:f.bar,right:f.w,bottom:f.y1},"This kind of sheet is kept in the file but cannot be shown here.",f.px(14.0),t.muted,400,DT_CENTER);}
    else{
        block(dc,f.x0,f.y0,f.x1,f.y1,0xffffff);let grid=sheet.grid.then_some(LINES);let skip=d.typing.as_ref().filter(|q|q.sheet==sheet.id).map(|q|q.at);let (hr,hc)=f.held;
        let panes=[(0..hr,0..hc),(0..hr,hc..f.cols.len()),(hr..f.rows.len(),0..hc),(hr..f.rows.len(),hc..f.cols.len())];let hidden=things::elsewhere(s);let d=desk(s);
        for (r,c) in panes{let (r,c)=(&f.rows[r],&f.cols[c]);if r.is_empty()||c.is_empty(){continue;}let view=Rect{r0:r[0].i,r1:r[r.len()-1].i,c0:c[0].i,c1:c[c.len()-1].i};let marks=if sheet.rules.is_empty(){HashMap::new()}else{let mut k=std::mem::take(&mut d.known);let m=d.b.marks(sheet.id,view,&mut k);d.known=k;m};
            let q=RECT{left:c[0].at,top:r[0].at,right:(c[c.len()-1].at+c[c.len()-1].size).min(f.x1),bottom:(r[r.len()-1].at+r[r.len()-1].size).min(f.y1)};let keep=SaveDC(dc);IntersectClipRect(dc,q.left,q.top,q.right,q.bottom);view::cells(dc,&d.b,&sheet,r,c,&Ways{k:f.k,grid,fine:false,skip,marks:&marks,formulas:d.formulas});adorn(dc,d,&sheet,&f,r,c,&t);
            let l=Lens{s:&sheet,k:f.k};for i in &sheet.items{if hidden.contains(&(i.id as usize)){continue;}let o=view::item_at(&l,i,(r[0].i,c[0].i));view::stamp(dc,&i.object,q.left as f32+o.0,q.top as f32+o.1,f.k,false);}RestoreDC(dc,keep);}
        // What is chosen.
        let d=desk(s);let keep=SaveDC(dc);IntersectClipRect(dc,f.x0,f.y0,f.x1,f.y1);let accent=0x1f6fd6;let busy=d.typing.is_some();if !busy{let act=sheet.merged(p.cur).unwrap_or(Rect::one(p.cur));for r in &p.picked{for q in book_ops::minus(*r,act){if let Some(q)=f.rect(&q){veil(dc,&q,accent,0x24);}}}}
        if s.things.pick.is_none()&&!busy{let d=desk(s);for (n,r) in p.picked.iter().enumerate(){if let Some(q)=f.rect(r){let q=RECT{left:q.left-one,top:q.top-one,..q};if p.picked.len()==1{frame_box(dc,&q,accent,2*one,false);if d.brush.is_none()&&!r.all_rows()&&!r.all_cols(){let h=f.px(3.5);let e=RECT{left:q.right-h,top:q.bottom-h,right:q.right+h,bottom:q.bottom+h};block(dc,e.left-one,e.top-one,e.right,e.bottom,0xffffff);block(dc,e.left,e.top,e.right-one,e.bottom-one,accent);}}else if n+1==p.picked.len()&&let Some(q)=f.rect(&sheet.merged(p.cur).unwrap_or(Rect::one(p.cur))){frame_box(dc,&q,accent,one,false);}}}}
        let d=desk(s);if let Some((id,r))=&d.ants&&*id==sheet.id&&let Some(q)=f.rect(r){frame_box(dc,&q,0x1a7f4b,2*one,true);}
        match d.drag{Some(Drag::Fill(r))=>if let Some(q)=f.rect(&r){frame_box(dc,&q,0x5c6472,one,true);},Some(Drag::Move{by})=>if let Some(q)=moved(&area,by).and_then(|r|f.rect(&r)){frame_box(dc,&q,0x1a7f4b,2*one,false);},_=>{}}
        if let Some(q)=&d.typing{let v=refs(&read(d.cell),&d.b);let mut seen:Vec<(u32,Rect)>=vec![];for (_,_,id,r) in v{let key=(id.unwrap_or(q.sheet),r);let n=seen.iter().position(|x|*x==key).unwrap_or_else(||{seen.push(key);seen.len()-1});if key.0==sheet.id&&let Some(q)=f.rect(&grown(&sheet,r)){let c=COLORS[n%COLORS.len()];veil(dc,&q,c,0x1a);frame_box(dc,&q,c,2*one,false);}}
            if q.sheet==sheet.id&&let Some(r)=f.rect(&sheet.merged(q.at).unwrap_or(Rect::one(q.at))){let mut e:RECT=std::mem::zeroed();GetWindowRect(d.cell,&mut e);MapWindowPoints(null_mut(),d.grid,&mut e as *mut _ as *mut POINT,2);let e=if IsWindowVisible(d.cell)!=0{RECT{left:r.left-one,top:r.top-one,right:e.right+2*one,bottom:e.bottom+2*one}}else{r};block(dc,e.left,e.top,e.right,e.bottom,0xffffff);frame_box(dc,&e,accent,2*one,false);}}
        RestoreDC(dc,keep);let line=0x9aa1ad;if hr>0&&let Some(e)=f.rows.get(hr-1){block(dc,f.x0,e.at+e.size-one,f.x1,e.at+e.size,line);}if hc>0&&let Some(e)=f.cols.get(hc-1){block(dc,e.at+e.size-one,f.y0,e.at+e.size,f.y1,line);}
        if sheet.heads{headings(dc,&sheet,&p,&f,&t);}
        let keep=SaveDC(dc);IntersectClipRect(dc,f.x0,f.y0,f.x1,f.y1);let o=offset(hwnd,desk(s));things::overlay(dc,hwnd,s,o.0,o.1);RestoreDC(dc,keep);let d=desk(s);bars(dc,d,&sheet,&p,&f,&t);tips(dc,d,&sheet,&f,&t);
    }
    let d=desk(s);formula_bar(dc,d,&f,&t);sheet_tabs(dc,d,&f,&t);pivots::panel(dc,d,&f,&t);
}}
fn moved(r:&Rect,by:(i64,i64))->Option<Rect>{let f=|v:u32,d:i64,m:u32|{let v=v as i64+d;(v>=0&&v<m as i64).then_some(v as u32)};Some(Rect{r0:f(r.r0,by.0,ROWS)?,r1:f(r.r1,by.0,ROWS)?,c0:f(r.c0,by.1,COLS)?,c1:f(r.c1,by.1,COLS)?})}
/// Small signs in cells: notes, filters, lists.
unsafe fn adorn(dc:HDC,d:&mut Desk,s:&Sheet,f:&Frame,rows:&[Slot],cols:&[Slot],t:&Theme){unsafe{
    let tri=|x:i32,y:i32,n:i32,c:u32|for i in 0..n{block(dc,x-n+i,y+i,x,y+i+1,c);};let find=|a:At|rows.iter().find(|r|r.i==a.0).zip(cols.iter().find(|c|c.i==a.1));
    for a in s.notes.keys(){let m=s.merged(*a).unwrap_or(Rect::one(*a));if let Some((r,c))=find((m.r0,m.c1)){tri(c.at+c.size,r.at,f.px(7.0),0xd0453a);}}
    let mut heads:Vec<(At,bool)>=vec![];if let Some(r)=s.filter.rect{for c in r.c0..=r.c1{heads.push(((r.r0,c),s.filter.cols.iter().any(|x|x.0==c-r.c0)));}}for q in &s.tables{if q.filter&&q.head{for c in q.rect.c0..=q.rect.c1{heads.push(((q.rect.r0,c),q.criteria.iter().any(|x|x.0==c-q.rect.c0)));}}}
    for q in &s.pivots{if !q.why.is_empty(){continue;}let w=q.whole();for y in w.r0..q.rect.r0+q.heads.0{for x in w.c0..=w.c1.min(w.c0+40){if y<q.rect.r0&&x!=w.c0+1{continue;}if let Some(n)=q.field_at((y,x)){let on=if y>=q.rect.r0&&q.form==0{let v=if x<q.rect.c0+q.heads.1{&q.rows}else{&q.cols};v.iter().any(|f|*f>=0&&q.filtered(*f as usize))}else{q.filtered(n)};heads.push(((y,x),on));}}}}
    for (a,on) in heads{if let Some((r,c))=find(a){let n=f.px(16.0).min(r.size-2).min(c.size-2);if n<6{continue;}let q=RECT{left:c.at+c.size-n-2,top:r.at+r.size-n-2,right:c.at+c.size-2,bottom:r.at+r.size-2};block(dc,q.left,q.top,q.right,q.bottom,if on{0x1f6fd6}else{0xf4f5f7});frame_box(dc,&q,if on{0x1f6fd6}else{0xb4bac4},1,false);glyph(dc,q,if on{0xe71c}else{0xe70d},n*9/16,if on{0xffffff}else{0x444a55});d.hits.push((q,Hit::Filter(a)));}}
    let _=t;
}}
unsafe fn glyph(dc:HDC,r:RECT,code:u16,size:i32,c:u32){unsafe{let mut r=r;let v=[code,0];let old=SelectObject(dc,cached_font(size.max(5),0));SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,rgb(c));DrawTextW(dc,v.as_ptr(),1,&mut r,DT_SINGLELINE|DT_VCENTER|DT_CENTER|DT_NOPREFIX|DT_NOCLIP);SelectObject(dc,old);}}
unsafe fn headings(dc:HDC,s:&Sheet,p:&Spot,f:&Frame,t:&Theme){unsafe{
    let one=(f.u.round() as i32).max(1);let size=((f.y0-f.bar)*12/20).clamp(8,f.px(14.0));block(dc,0,f.bar,f.x1,f.y0,t.ribbon);block(dc,0,f.y0,f.x0,f.y1,t.ribbon);let hot=blend(t.ribbon,t.accent,24);
    for c in &f.cols{let on=p.picked.iter().any(|r|r.c0<=c.i&&r.c1>=c.i);let full=p.picked.iter().any(|r|r.all_rows()&&r.c0<=c.i&&r.c1>=c.i);let e=(c.at+c.size).min(f.x1);if on{block(dc,c.at,f.bar,e,f.y0,if full{blend(t.ribbon,t.accent,45)}else{hot});}block(dc,c.at+c.size-one,f.bar,c.at+c.size,f.y0,t.line);if s.column(c.i).is_some_and(|k|k.folded){glyph(dc,RECT{left:c.at,top:f.bar,right:c.at+f.px(12.0),bottom:f.y0},0xe710,size*2/3,t.accent);}words(dc,RECT{left:c.at,top:f.bar,right:c.at+c.size,bottom:f.y0},&col_name(c.i),size,if on{t.accent}else{t.muted},if on{600}else{400},DT_CENTER);}
    for r in &f.rows{let on=p.picked.iter().any(|q|q.r0<=r.i&&q.r1>=r.i);let full=p.picked.iter().any(|q|q.all_cols()&&q.r0<=r.i&&q.r1>=r.i);let e=(r.at+r.size).min(f.y1);if on{block(dc,0,r.at,f.x0,e,if full{blend(t.ribbon,t.accent,45)}else{hot});}block(dc,0,r.at+r.size-one,f.x0,(r.at+r.size).min(f.y1),t.line);let filtered=s.filter.rect.is_some_and(|q|!s.filter.cols.is_empty()&&q.r0<r.i&&q.r1>=r.i);let keep=SaveDC(dc);IntersectClipRect(dc,0,r.at,f.x0,e);words(dc,RECT{left:0,top:r.at,right:f.x0,bottom:r.at+r.size},&(r.i+1).to_string(),size,if on||filtered{t.accent}else{t.muted},if on{600}else{400},DT_CENTER);RestoreDC(dc,keep);}
    block(dc,0,f.y0-one,f.x1,f.y0,t.line);block(dc,f.x0-one,f.bar,f.x0,f.y1,t.line);let n=f.px(9.0).min(f.y0-f.bar-4);for i in 0..n{block(dc,f.x0-4-i,f.y0-4-(n-i),f.x0-3-i,f.y0-3,t.line);}
}}
/// Rows and columns the scroll bars reach over.
fn extent(s:&Sheet,p:&Spot,f:&Frame)->(u32,u32){let u=s.drawn();let last=|v:&[Slot]|v.last().map_or(0,|s|s.i);let mut e=(u.r1.max(last(&f.rows)).max(p.top.0)+20,u.c1.max(last(&f.cols)).max(p.top.1)+4);for i in &s.items{e.0=e.0.max(i.at.0+20);e.1=e.1.max(i.at.1+8);}(e.0.min(ROWS-1),e.1.min(COLS-1))}
fn thumbs(s:&Sheet,p:&Spot,f:&Frame)->[(RECT,RECT);2]{
    let e=extent(s,p,f);let shown=(f.rows.len()-f.held.0,f.cols.len()-f.held.1);let bar=|from:i32,to:i32,top:u32,shown:usize,end:u32,hold:u32|{let track=(to-from).max(1);let all=(end-hold.min(end)+1) as f32;let len=((shown as f32/all*track as f32) as i32).clamp(f.px(26.0).min(track),track);let room=(all-shown as f32).max(1.0);let at=from+((top-hold.min(top)) as f32/room*(track-len) as f32).round() as i32;(at.min(to-len),len)};
    let (y,h)=bar(f.y0,f.y1,p.top.0,shown.0,e.0,s.hold.0);let left=f.w*55/100;let (x,w)=bar(left,f.x1,p.top.1,shown.1,e.1,s.hold.1);let m=f.px(4.0);[(RECT{left:f.x1,top:f.y0,right:f.w,bottom:f.y1},RECT{left:f.x1+m,top:y,right:f.w-m,bottom:y+h}),(RECT{left,top:f.y1+f.px(6.0),right:f.x1,bottom:f.h-f.px(6.0)},RECT{left:x,top:f.y1+f.px(11.0),right:x+w,bottom:f.y1+f.px(17.0)})]
}
unsafe fn bars(dc:HDC,d:&Desk,s:&Sheet,p:&Spot,f:&Frame,t:&Theme){unsafe{block(dc,f.x1,f.bar,f.w,f.y1,t.ribbon);let v=thumbs(s,p,f);let c=Canvas{dc,dpi:96};for (i,(_,q)) in v.iter().enumerate(){let hot=matches!(d.drag,Some(Drag::Thumb{down,..}) if down==(i==0));if i==0{c.box_fill(q.left,q.top,q.right-q.left,q.bottom-q.top,if hot{t.muted}else{blend(t.ribbon,t.ink,28)},f.px(3.0));}}}}
unsafe fn formula_bar(dc:HDC,d:&mut Desk,f:&Frame,t:&Theme){unsafe{
    let p=|v:f32|f.px(v);let c=Canvas{dc,dpi:d.size.2};block(dc,0,0,f.w,f.bar,t.ribbon);let lw=f.w*96/d.size.2;c.outline(8,4,106,24,4,t.edge);c.icon(98,4,14,24,0xe70d,7,t.muted);d.hits.push((RECT{left:p(96.0),top:p(4.0),right:p(114.0),bottom:p(28.0)},Hit::Names));
    for (i,(hit,code,on)) in [(Hit::Cancel,0xe711u16,d.typing.is_some()),(Hit::Accept,0xe73e,d.typing.is_some())].into_iter().enumerate(){let x=118+i as i32*22;if on{if d.hot==Some(hit){c.box_fill(x,6,20,20,t.hover,4);}c.icon(x,6,20,20,code,10,t.ink);d.hits.push((RECT{left:p(x as f32),top:p(6.0),right:p(x as f32+20.0),bottom:p(26.0)},hit));}}
    if d.hot==Some(Hit::Function){c.box_fill(162,6,22,20,t.hover,4);}words(dc,RECT{left:p(162.0),top:p(6.0),right:p(184.0),bottom:p(26.0)},"fx",p(13.0),t.ink,600,DT_CENTER);d.hits.push((RECT{left:p(162.0),top:p(6.0),right:p(184.0),bottom:p(26.0)},Hit::Function));c.outline(186,4,lw-194,24,4,if d.typing.is_some(){t.accent}else{t.edge});block(dc,0,f.bar-1,f.w,f.bar,t.line);
}}
unsafe fn sheet_tabs(dc:HDC,d:&mut Desk,f:&Frame,t:&Theme){unsafe{
    let p=|v:f32|f.px(v);let top=f.y1;block(dc,0,top,f.w,f.h,t.ribbon);block(dc,0,top,f.w,top+1,t.line);d.tabs.clear();let end=f.w*55/100-p(8.0);let list:Vec<(u32,String,Ink)>=d.b.sheets.iter().filter(|s|s.state==0).map(|s|(s.id,s.name.clone(),s.tab)).collect();d.first_tab=d.first_tab.min(list.len().saturating_sub(1));let now=d.id();
    let width=|n:&str,w:i32|{let v=wide(n);let old=SelectObject(dc,cached_font(p(12.0),w));let mut z:SIZE=std::mem::zeroed();GetTextExtentPoint32W(dc,v.as_ptr(),v.len() as i32-1,&mut z);SelectObject(dc,old);z.cx+p(22.0)};
    let mut x=p(8.0);for (hit,code,on) in [(Hit::TabsLeft,0xe76bu16,d.first_tab>0),(Hit::TabsRight,0xe76c,d.first_tab+1<list.len())]{let q=RECT{left:x,top:top+p(4.0),right:x+p(18.0),bottom:top+p(24.0)};if on&&d.hot==Some(hit){block(dc,q.left,q.top,q.right,q.bottom,t.hover);}glyph(dc,q,code,p(9.0),if on{t.ink}else{t.line});if on{d.hits.push((q,hit));}x+=p(18.0);}x+=p(4.0);
    for (id,name,ink) in list.iter().skip(d.first_tab){let on=*id==now;let w=width(name,if on{600}else{400}).min(p(220.0));if x+w>end&&x>p(60.0){break;}let q=RECT{left:x,top:top+1,right:x+w,bottom:f.h-p(2.0)};if on{block(dc,q.left,q.top,q.right,q.bottom,blend(t.ribbon,t.accent,14));block(dc,q.left,q.top,q.right,q.top+p(2.0),t.accent);}if *ink!=Ink::Auto{block(dc,q.left+p(6.0),q.bottom-p(4.0),q.right-p(6.0),q.bottom-p(1.0),d.b.color(*ink,0));}words(dc,RECT{left:q.left+p(8.0),right:q.right-p(8.0),..q},name,p(12.0),if on{t.accent}else{t.ink},if on{600}else{400},DT_CENTER|DT_END_ELLIPSIS);block(dc,q.right-1,q.top+p(6.0),q.right,q.bottom-p(6.0),t.line);d.tabs.push((q,*id));x+=w;}
    let q=RECT{left:x+p(4.0),top:top+p(4.0),right:x+p(26.0),bottom:top+p(24.0)};if d.hot==Some(Hit::NewTab){block(dc,q.left,q.top,q.right,q.bottom,t.hover);}glyph(dc,q,0xe710,p(10.0),t.ink);d.hits.push((q,Hit::NewTab));
    if let Some(Drag::Tab{id,x,moved:true})=d.drag&&let Some(i)=drop_tab(d,x){let q=d.tabs.get(i).map(|q|q.0.left).or(d.tabs.last().map(|q|q.0.right)).unwrap_or(0);let _=id;block(dc,q-p(1.0),top+p(2.0),q+p(2.0),f.h-p(2.0),t.accent);}
    if d.preview.is_none(){let s=d.b.now().clone();let q=thumbs(&s,&d.spot(),f)[1].1;let c=Canvas{dc,dpi:96};c.box_fill(q.left,q.top,q.right-q.left,q.bottom-q.top,if matches!(d.drag,Some(Drag::Thumb{down:false,..})){t.muted}else{blend(t.ribbon,t.ink,28)},p(3.0));}
}}
fn drop_tab(d:&Desk,x:i32)->Option<usize>{(!d.tabs.is_empty()).then(||d.tabs.iter().position(|q|x<(q.0.left+q.0.right)/2).unwrap_or(d.tabs.len()))}
/// Notes, lists of functions and help for what is being typed.
unsafe fn tips(dc:HDC,d:&mut Desk,s:&Sheet,f:&Frame,t:&Theme){unsafe{
    let p=|v:f32|f.px(v);let panel=|q:&RECT,fill:u32|{let c=Canvas{dc,dpi:96};c.box_fill(q.left-1,q.top-1,q.right-q.left+2,q.bottom-q.top+2,t.edge,p(4.0));c.box_fill(q.left,q.top,q.right-q.left,q.bottom-q.top,fill,p(4.0));};
    if let Some(q)=&d.typing{let mut e:RECT=std::mem::zeroed();let own=if GetFocus()==d.field{d.field}else{d.cell};GetWindowRect(own,&mut e);MapWindowPoints(null_mut(),d.grid,&mut e as *mut _ as *mut POINT,2);
        if !q.list.is_empty(){let n=q.list.len().min(9);let from=q.choice.saturating_sub(8).min(q.list.len()-n);let (w,rh)=(p(400.0).min(f.w-8),p(23.0));let h=rh*n as i32+p(26.0);let x=e.left.min(f.w-w-4).max(2);let y=if e.bottom+4+h<f.h{e.bottom+4}else{(e.top-h-4).max(0)};let b=RECT{left:x,top:y,right:x+w,bottom:y+h};panel(&b,t.ribbon);
            for i in 0..n{let (name,args,_)=&q.list[from+i];let r=RECT{left:x+2,top:y+2+rh*i as i32,right:x+w-2,bottom:y+2+rh*(i as i32+1)};if from+i==q.choice{block(dc,r.left,r.top,r.right,r.bottom,t.on);}words(dc,RECT{left:r.left+p(8.0),..r},name,p(12.0),if from+i==q.choice{t.accent}else{t.ink},600,DT_LEFT);words(dc,RECT{left:r.left+p(150.0),right:r.right-p(6.0),..r},args,p(11.0),t.muted,400,DT_LEFT|DT_END_ELLIPSIS);d.hits.push((r,Hit::List(from+i)));}
            words(dc,RECT{left:x+p(10.0),top:b.bottom-p(24.0),right:b.right-p(6.0),bottom:b.bottom},&q.list[q.choice].2,p(11.0),t.muted,400,DT_LEFT|DT_END_ELLIPSIS);}
        else if let Some(text)=signature(&read(own),caret(own)){let v=wide(&text);let old=SelectObject(dc,cached_font(p(12.0),400));let mut z:SIZE=std::mem::zeroed();GetTextExtentPoint32W(dc,v.as_ptr(),v.len() as i32-1,&mut z);SelectObject(dc,old);let w=(z.cx+p(20.0)).min(f.w-8);let x=e.left.min(f.w-w-4).max(2);let y=if e.bottom+p(30.0)<f.h{e.bottom+4}else{(e.top-p(30.0)).max(0)};let b=RECT{left:x,top:y,right:x+w,bottom:y+p(26.0)};panel(&b,t.ribbon);words(dc,RECT{left:b.left+p(10.0),right:b.right-p(6.0),..b},&text,p(12.0),t.ink,400,DT_LEFT|DT_END_ELLIPSIS);}
        return;}
    let cur=d.at();let hint=s.valid.iter().find(|v|v.areas.iter().any(|a|a.has(cur))).cloned();if let Some(v)=&hint&&v.kind==3&&v.arrow&&d.drag.is_none()&&let Some(r)=f.rect(&s.merged(cur).unwrap_or(Rect::one(cur))){let n=p(18.0);let q=RECT{left:r.right+1,top:r.bottom-n,right:r.right+1+n,bottom:r.bottom};block(dc,q.left,q.top,q.right,q.bottom,0xf4f5f7);frame_box(dc,&q,0xb4bac4,1,false);glyph(dc,q,0xe70d,n/2,0x444a55);d.hits.push((q,Hit::Arrow));}
    let mut say=|at:At,head:&str,text:&str|{let Some(r)=f.rect(&s.merged(at).unwrap_or(Rect::one(at))) else{return};let w=p(230.0);let v=wide(text);let old=SelectObject(dc,cached_font(p(12.0),400));let mut z=RECT{left:0,top:0,right:w-p(20.0),bottom:0};DrawTextW(dc,v.as_ptr(),-1,&mut z,DT_CALCRECT|DT_WORDBREAK|DT_NOPREFIX);let top=if head.is_empty(){p(8.0)}else{p(28.0)};let h=(z.bottom+top+p(8.0)).min(p(300.0));let x=if r.right+p(8.0)+w<f.w{r.right+p(8.0)}else{(r.left-w-p(8.0)).max(2)};let y=(r.top).min(f.y1-h).max(f.bar+2);let b=RECT{left:x,top:y,right:x+w,bottom:y+h};panel(&b,0xfff9dc);
        SelectObject(dc,old);words(dc,RECT{left:x+p(10.0),top:y+p(4.0),right:b.right-p(8.0),bottom:y+p(26.0)},head,p(12.0),0x22262e,600,DT_LEFT|DT_END_ELLIPSIS);let old=SelectObject(dc,cached_font(p(12.0),400));SetTextColor(dc,rgb(0x22262e));SetBkMode(dc,TRANSPARENT as i32);let mut q=RECT{left:x+p(10.0),top:y+top,right:b.right-p(10.0),bottom:b.bottom-p(4.0)};DrawTextW(dc,v.as_ptr(),-1,&mut q,DT_WORDBREAK|DT_NOPREFIX);SelectObject(dc,old);};
    if let Some((a,..))=d.over&&let Some(n)=s.notes.get(&a){say(a,&n.author,&n.text);}else if let Some((a,..))=d.over&&let Some(l)=s.links.iter().find(|l|l.area.has(a)){let to=if l.target.is_empty(){&l.place}else{&l.target};say(a,"",&format!("{}\nCtrl+click to follow",if l.tip.is_empty(){to}else{&l.tip}));}else if let Some((a,b))=hint.and_then(|v|v.hint).filter(|_|d.drag.is_none()&&d.over.is_none()){say(cur,&a,&b);}
}}
unsafe fn paint_pages(dc:HDC,s:&mut State,f:&Frame){unsafe{
    let t=theme(s.dark);let name=s.path.as_ref().and_then(|p|p.file_name()).map_or(s.name.clone(),|n|n.to_string_lossy().into_owned());let d=desk(s);let sheet=d.b.now().clone();let plan=view::plan(&d.b,&sheet);let n=plan.pages.len();let at=d.preview.unwrap_or(0).min(n.saturating_sub(1));d.preview=Some(at);block(dc,0,0,f.w,f.y1,t.canvas);
    if n==0{words(dc,RECT{left:0,top:0,right:f.w,bottom:f.y1},"There is nothing on this sheet to print.",f.px(14.0),t.muted,400,DT_CENTER);}else{let (pw,ph)=(plan.size.0 as f32,plan.size.1 as f32);let room=(f.w as f32-60.0*f.u,f.y1 as f32-64.0*f.u);let u=(room.0/pw).min(room.1/ph).max(0.01);let (w,h)=((pw*u) as i32,(ph*u) as i32);let (x,y)=((f.w-w)/2,f.px(16.0));block(dc,x-1,y-1,x+w+1,y+h+1,t.edge);block(dc,x,y,x+w,y+h,0xffffff);
        let keep=SaveDC(dc);IntersectClipRect(dc,x,y,x+w,y+h);SetViewportOrgEx(dc,x,y,null_mut());view::page(dc,&d.b,&sheet,&plan,at,&view::About{page:at+1,total:n,file:&name,folder:""},u,false);RestoreDC(dc,keep);words(dc,RECT{left:0,top:y+h+4,right:f.w,bottom:f.y1},&format!("Page {} of {n}  \u{b7}  {}%  \u{b7}  Page Up and Page Down turn pages, Esc goes back",at+1,(plan.scale*100.0).round()),f.px(12.0),t.muted,400,DT_CENTER);}
    let d=desk(s);sheet_tabs(dc,d,f,&t);
}}
#[path="editor_sheets_input.rs"]mod input;use input::{accept,begin,caret,choose_all,choose_area,commit,edit_proc,grid_proc,menu,moved_on,refs,scroll,select,show_sheet,signature,turn_sheet};pub(super) use input::settle;
#[cfg(test)]#[path="editor_sheets_tests.rs"]mod tests;
