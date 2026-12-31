#[path="editor.rs"] mod editor;
#[path="install.rs"] mod install;
use crate::model::{History, Module};
use std::{path::{Path,PathBuf}, ptr::{null, null_mut}, collections::HashMap};
use windows_sys::Win32::{Foundation::*, Graphics::{Gdi::*,GdiPlus::*,Dwm::*}, System::{LibraryLoader::GetModuleHandleW,Com::*}, UI::{WindowsAndMessaging::*, Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*}};

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
fn rgb(h: u32) -> u32 { ((h & 0xff) << 16) | (h & 0xff00) | ((h >> 16) & 0xff) }
const WHITE: u32 = 0xffffff;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action { Strip(editor::Part), Home, Module(Module), Open, Theme, Shelf(bool), Search, Grid, List, New, Deck(usize), Sheet(usize), Pdf(usize), Template(usize), Document(usize), Recent(usize), Remove(usize), Clear, Up, Down }
#[derive(Clone)]
enum Page { Home, Module(Module, Option<PathBuf>) }
struct App {
    page: Page, history: History, file: PathBuf, writable: bool, status: String,
    start: usize, visible: usize, hits: Vec<(RECT, Action)>, focus: Option<Action>, hover: Option<Action>, dark: bool, grid: bool, query:String, searching:bool, edit:HWND, edit_font:HFONT, thumbnails:HashMap<PathBuf,HBITMAP>, maximized:bool, open:Vec<(HWND,String,bool)>,/// Which part of the ready-made files is shown.
    shelf:usize,
}
impl App {
    fn new() -> Self {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let file = base.as_ref().map(|p| p.join("RustOfficeSuite").join("recent.json")).unwrap_or_default();
        let dark=base.as_ref().and_then(|_|std::fs::read_to_string(file.with_file_name("appearance.txt")).ok()).map(|v|v.trim()!="light").unwrap_or(false);
        let (history, writable, status) = if base.is_none() {
            (History::default(), false, "Recent history cannot be saved: LOCALAPPDATA is unavailable.".into())
        } else { match History::load(&file) {
            std::result::Result::Ok(h) => (h, true, String::new()),
            Err(e) => (History::default(), false, format!("History could not be read; existing data is protected. {e}")),
        }};
        Self { page: Page::Home, history, file, writable, status, start: 0, visible: 1, hits: vec![], focus: None, hover: None, dark, grid:false, query:String::new(), searching:false, edit:null_mut(), edit_font:null_mut(), thumbnails:HashMap::new(), maximized:false, open:vec![],shelf:0 }
    }
    fn persist(&mut self) {
        if self.writable { self.status = match self.history.save(&self.file) {
            std::result::Result::Ok(()) => String::new(), Err(e) => format!("History could not be saved: {e}"),
        }; }
    }
    fn select(&mut self, p: PathBuf) {
        if !p.is_file() { self.status = "This file is no longer available. Remove it from recent history or locate it again.".into(); return; }
        if let Some(m) = Module::from_path(&p) {
            self.history.record(p.clone()); self.persist(); self.start = 0;
            self.page = Page::Module(m, Some(p)); self.focus = None;
        }
    }
    fn max_start(&self) -> usize { self.history.files.len().saturating_sub(self.visible) }
}
fn aa_ready()->bool{
    static READY:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *READY.get_or_init(||unsafe{
        let mut input:GdiplusStartupInput=std::mem::zeroed();input.GdiplusVersion=1;
        let mut token=0usize;GdiplusStartup(&mut token,&input,null_mut())==0
    })
}
fn aa_graphics(dc:HDC)->*mut GpGraphics{
    if !aa_ready(){return null_mut();}
    unsafe{
        let mut g=null_mut();if GdipCreateFromHDC(dc,&mut g)!=0{return null_mut();}
        GdipSetSmoothingMode(g,SmoothingModeAntiAlias8x8);
        GdipSetPixelOffsetMode(g,PixelOffsetModeHalf);
        g
    }
}
fn aa_path(x:f32,y:f32,w:f32,h:f32,r:f32)->*mut GpPath{
    if w<=0.0||h<=0.0{return null_mut();}
    unsafe{
        let mut p=null_mut();if GdipCreatePath(FillModeWinding,&mut p)!=0{return null_mut();}
        let d=(r*2.0).min(w).min(h);
        if d<=0.0{GdipAddPathRectangle(p,x,y,w,h);}else{
            GdipAddPathArc(p,x,y,d,d,180.0,90.0);
            GdipAddPathArc(p,x+w-d,y,d,d,270.0,90.0);
            GdipAddPathArc(p,x+w-d,y+h-d,d,d,0.0,90.0);
            GdipAddPathArc(p,x,y+h-d,d,d,90.0,90.0);
            GdipClosePathFigure(p);
        }
        p
    }
}
struct FontCache(std::cell::RefCell<HashMap<(i32,i32,bool),HFONT>>);
impl Drop for FontCache{fn drop(&mut self){for f in self.0.get_mut().values(){unsafe{DeleteObject(*f);}}}}
thread_local!{static UI_FONTS:FontCache=FontCache(std::cell::RefCell::new(HashMap::new()));}
/// A cached interface font. Weight 0 selects the system icon font.
fn cached_font(pixels:i32,weight:i32)->HFONT{
    UI_FONTS.with(|c|*c.0.borrow_mut().entry((pixels,weight,false)).or_insert_with(||unsafe{CreateFontW(-pixels,0,0,0,if weight==0{400}else{weight},0,0,0,1,0,0,if weight==0{4}else{5},0,wide(if weight==0{icon_family()}else{font_family()}).as_ptr())}))
}
fn installed(face:&str)->bool{unsafe{let dc=CreateCompatibleDC(null_mut());let f=CreateFontW(-16,0,0,0,400,0,0,0,1,0,0,5,0,wide(face).as_ptr());let old=SelectObject(dc,f);let mut b=[0u16;128];let n=GetTextFaceW(dc,128,b.as_mut_ptr());SelectObject(dc,old);DeleteObject(f);DeleteDC(dc);n>1&&String::from_utf16_lossy(&b[..n as usize-1]).eq_ignore_ascii_case(face)}}
/// Icons come from the font Windows draws its own interface with.
fn icon_family()->&'static str{static F:std::sync::OnceLock<&'static str>=std::sync::OnceLock::new();F.get_or_init(||if installed("Segoe Fluent Icons"){"Segoe Fluent Icons"}else{"Segoe MDL2 Assets"})}
struct Canvas { dc: HDC, dpi: i32 }
impl Canvas {
    fn s(&self, n: i32) -> i32 { n * self.dpi / 96 }
    fn rect(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT { left: self.s(x), top: self.s(y), right: self.s(x+w), bottom: self.s(y+h) }
    }
    fn box_fill(&self,x:i32,y:i32,w:i32,h:i32,col:u32,radius:i32){
        if w<=0||h<=0{return;}
        let r=self.rect(x,y,w,h);
        unsafe{
            if radius>0{
                let g=aa_graphics(self.dc);if !g.is_null(){
                    let p=aa_path(r.left as f32,r.top as f32,(r.right-r.left) as f32,(r.bottom-r.top) as f32,self.s(radius) as f32);
                    let mut b=null_mut();let ok=!p.is_null()&&GdipCreateSolidFill(0xff000000|col,&mut b)==0;
                    if ok{GdipFillPath(g,b as *mut GpBrush,p);}
                    if !b.is_null(){GdipDeleteBrush(b as *mut GpBrush);}if !p.is_null(){GdipDeletePath(p);}GdipDeleteGraphics(g);
                    if ok{return;}
                }
            }
            let b=CreateSolidBrush(rgb(col));FillRect(self.dc,&r,b);DeleteObject(b);
        }
    }
    fn label(&self, x:i32,y:i32,w:i32,h:i32,t:&str,size:i32,col:u32,bold:bool,center:bool){
        if w<=0||h<=0||t.is_empty(){return;}
        self.text(x,y,w,h,t,size,col,if bold{600}else{400},if center{DT_CENTER}else{DT_LEFT});
    }
    fn text(&self,x:i32,y:i32,w:i32,h:i32,t:&str,size:i32,col:u32,weight:i32,align:u32){
        if w<=0||h<=0||t.is_empty(){return;}let mut r=self.rect(x,y,w,h);let v=wide(t);
        unsafe{let old=SelectObject(self.dc,cached_font(self.s(size),weight));SetBkMode(self.dc,TRANSPARENT as i32);SetTextColor(self.dc,rgb(col));DrawTextW(self.dc,v.as_ptr(),(v.len()-1) as i32,&mut r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX|align);SelectObject(self.dc,old);}
    }
    fn icon(&self,x:i32,y:i32,w:i32,h:i32,code:u16,size:i32,col:u32){let t=String::from_utf16_lossy(&[code]);let mut r=self.rect(x,y,w,h);let v=wide(&t);unsafe{let old=SelectObject(self.dc,cached_font(self.s(size),0));SetBkMode(self.dc,TRANSPARENT as i32);SetTextColor(self.dc,rgb(col));DrawTextW(self.dc,v.as_ptr(),1,&mut r,DT_SINGLELINE|DT_VCENTER|DT_CENTER|DT_NOPREFIX|DT_NOCLIP);SelectObject(self.dc,old);}}
    fn width(&self,t:&str,size:i32,weight:i32)->i32{let v=wide(t);unsafe{let old=SelectObject(self.dc,cached_font(self.s(size),weight));let mut z:SIZE=std::mem::zeroed();GetTextExtentPoint32W(self.dc,v.as_ptr(),(v.len()-1) as i32,&mut z);SelectObject(self.dc,old);z.cx*96/self.dpi+1}}
    fn hit(&self, a: &mut App,x:i32,y:i32,w:i32,h:i32,action:Action) {
        a.hits.push((self.rect(x,y,w,h),action));
        if a.focus == Some(action) { unsafe { let r=self.rect(x+3,y+3,w-6,h-6); DrawFocusRect(self.dc,&r); } }
    }
}
fn blend(a:u32,b:u32,t:i32)->u32 {
    let channel=|n:u32| -> u32 { let aa=((a>>n)&255) as i32; let bb=((b>>n)&255) as i32; (aa+(bb-aa)*t.clamp(0,100)/100) as u32 };
    channel(16)<<16|channel(8)<<8|channel(0)
}
impl Canvas {
}
const SIDE:i32=200;
const TOP:i32=48;
fn font_family()->&'static str{static F:std::sync::OnceLock<&'static str>=std::sync::OnceLock::new();F.get_or_init(||if installed("Segoe UI Variable Text"){"Segoe UI Variable Text"}else{"Segoe UI"})}
fn search_dims(w:i32)->(i32,i32){let width=(w-SIDE-80).clamp(220,440);(SIDE+(w-SIDE-width)/2,width)}
fn search_results(a:&App)->Vec<(Action,String,String)> {
    let q=a.query.trim().to_lowercase();let mut out=Vec::new();
    for (act,name,desc) in [(Action::Open,"Open file","Choose a file from your computer"),(Action::New,"New document","Start with a blank page"),(Action::Deck(0),"New presentation","Start with a blank slide"),(Action::Sheet(0),"New spreadsheet","Start with an empty sheet"),(Action::Pdf(0),"New PDF","Start with an empty page"),(Action::Pdf(1),"Join PDF files","Several files and pictures as one PDF"),(Action::Theme,"Change appearance","Switch between light and dark"),(Action::Home,"Home","Show the start page"),(Action::Grid,"Grid view","Show recent file thumbnails"),(Action::List,"List view","Show recent file details")] {
        if q.is_empty()||name.to_lowercase().contains(&q)||desc.to_lowercase().contains(&q){out.push((act,name.into(),desc.into()));}
    }
    for m in Module::ALL {if q.is_empty()||m.title().to_lowercase().contains(&q){out.push((Action::Module(m),m.title().into(),if m==Module::Documents{"Write and edit documents".into()}else if m==Module::Presentations{"Make and show slides".into()}else if m==Module::Pdf{"Edit, comment and sign PDF files".into()}else{"Calculate, sort and make charts".into()}));}}
    for (i,p) in a.history.files.iter().enumerate(){
        if q.is_empty()||p.to_string_lossy().to_lowercase().contains(&q){out.push((Action::Recent(i),p.file_name().unwrap_or_default().to_string_lossy().into_owned(),p.to_string_lossy().into_owned()));}
    }
    if !q.is_empty(){for m in Module::ALL{for (name,act) in shelf_of(m).into_iter().skip(1){if name.to_lowercase().contains(&q){out.push((act,name,match m{Module::Documents=>"Ready-made document",Module::Presentations=>"Ready-made presentation",Module::Pdf=>"PDF",_=>"Ready-made spreadsheet"}.into()));}}}}
    if !q.is_empty(){out.sort_by_key(|(action,_,_)|if matches!(action,Action::Recent(_)){0}else{1});}
    out.truncate(6);out
}
/// Everything new of one kind; the blank one comes first.
fn shelf_of(m:Module)->Vec<(String,Action)>{match m{
    Module::Documents=>std::iter::once(("Blank document".into(),Action::New)).chain(PICKS.iter().filter_map(|n|template(n)).chain((0..crate::templates::TEMPLATES.len()).filter(|i|!PICKS.iter().any(|n|template(n)==Some(*i)))).map(|i|(crate::templates::TEMPLATES[i].name.to_owned(),Action::Template(i)))).collect(),
    Module::Presentations=>{let first=editor::DESIGNS.len();std::iter::once(0).chain(first..editor::DECKS).chain(1..first).map(|i|(if i==0{"Blank presentation".to_owned()}else{editor::deck_name(i).to_owned()},Action::Deck(i))).collect()},
    Module::Spreadsheets=>(0..editor::BOOKS.len()).map(|i|(if i==0{"Blank spreadsheet".to_owned()}else{editor::BOOKS[i].to_owned()},Action::Sheet(i))).collect(),
    Module::Pdf=>editor::PDFS.iter().enumerate().map(|(i,n)|((*n).to_owned(),Action::Pdf(i))).collect(),
}}
fn template(n:&str)->Option<usize>{crate::templates::TEMPLATES.iter().position(|t|t.name.to_lowercase().contains(&n.to_lowercase()))}
/// The picture of something new.
fn face(c:&Canvas,act:Action,x:i32,y:i32,w:i32,h:i32,edge:u32,hot:Option<u32>){
    let edge=hot.unwrap_or(edge);match act{Action::Template(n)=>editor::sheet(c,x,y,w,h,Some(n),edge),Action::New=>{editor::sheet(c,x,y,w,h,None,edge);c.icon(x,y,w,h,0xE710,20,if hot.is_some(){0x1f5fbf}else{0x8a8c94});},
        _=>{c.box_fill(x-1,y-1,w+2,h+2,edge,0);unsafe{match act{Action::Deck(n)=>editor::cover(c,n,x,y,w,h),Action::Sheet(n)=>editor::book_cover(c,n,x,y,w,h),Action::Pdf(n)=>editor::pdf_cover(c,n,x,y,w,h),_=>{}}}}}
    if let Some(k)=hot{c.outline(x-2,y-2,w+4,h+4,1,k);}
}
/// Light or dark for the start screen and every open file.
unsafe fn appearance(dark:bool){unsafe{
    if let Some(h)=editor::frame::home(){let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut App;if !p.is_null(){(*p).look(dark);InvalidateRect(h,null(),0);InvalidateRect((*p).edit,null(),1);}}editor::frame::recolour(dark);
}}
/// Show everything ready-made of one kind the next time the start screen comes up.
unsafe fn shelf(m:Module)->bool{unsafe{let Some(h)=editor::frame::home() else{return false};let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut App;if p.is_null(){return false;}(*p).page=Page::Module(m,None);(*p).shelf=0;(*p).focus=None;true}}
impl App{
    /// Remember light or dark, also for the next start.
    fn look(&mut self,dark:bool){self.dark=dark;if !self.file.as_os_str().is_empty(){let pref=self.file.with_file_name("appearance.txt");if let Some(parent)=pref.parent()&&let Err(e)=std::fs::create_dir_all(parent).and_then(|_|std::fs::write(&pref,if dark{"dark"}else{"light"})){self.status=format!("Appearance could not be saved: {e}");}}}
}
impl Drop for App {fn drop(&mut self){unsafe{for b in self.thumbnails.values(){if !b.is_null(){DeleteObject(*b);}}if !self.edit_font.is_null(){DeleteObject(self.edit_font);}}}}
fn cached_thumb(a:&mut App,p:&Path)->HBITMAP {
    if let Some(b)=a.thumbnails.get(p){return *b;}
    let mut bmp=null_mut();
    if p.is_file() {unsafe {
        use std::os::windows::ffi::OsStrExt;
        #[repr(C)]struct Vtbl {query:usize,add:usize,release:unsafe extern "system" fn(*mut std::ffi::c_void)->u32,get:unsafe extern "system" fn(*mut std::ffi::c_void,SIZE,i32,*mut HBITMAP)->i32}
        let iid=windows_sys::core::GUID{data1:0xbcc18b79,data2:0xba16,data3:0x442f,data4:[0x80,0xc4,0x8a,0x59,0xc3,0x0c,0x46,0x3b]};
        let path:Vec<u16>=p.as_os_str().encode_wide().chain(Some(0)).collect();let mut ptr:*mut std::ffi::c_void=null_mut();
        if SHCreateItemFromParsingName(path.as_ptr(),null_mut(),&iid,&mut ptr)>=0&&!ptr.is_null(){
            let vt=&**(ptr as *const *const Vtbl);
            let hr=(vt.get)(ptr,SIZE{cx:180,cy:120},16|8,&mut bmp);(vt.release)(ptr);
            if hr<0&&!bmp.is_null(){DeleteObject(bmp);bmp=null_mut();}
        }
    }}
    a.thumbnails.insert(p.to_path_buf(),bmp);bmp
}
impl Canvas {
    fn line(&self,x:i32,y:i32,x2:i32,y2:i32,col:u32,weight:i32){
        unsafe{
            let g=aa_graphics(self.dc);if g.is_null(){return;}let mut p=null_mut();
            if GdipCreatePen1(0xff000000|col,self.s(weight).max(1) as f32,UnitPixel,&mut p)==0{
                GdipSetPenStartCap(p,LineCapRound);GdipSetPenEndCap(p,LineCapRound);
                GdipDrawLine(g,p,self.s(x) as f32,self.s(y) as f32,self.s(x2) as f32,self.s(y2) as f32);GdipDeletePen(p);
            }GdipDeleteGraphics(g);
        }
    }
    fn stroke_box(&self,x:i32,y:i32,w:i32,h:i32,r:i32,col:u32,dashed:bool){
        let rc=self.rect(x,y,w,h);unsafe{
            let g=aa_graphics(self.dc);if g.is_null(){return;}
            let path=aa_path(rc.left as f32+0.5,rc.top as f32+0.5,(rc.right-rc.left-1) as f32,(rc.bottom-rc.top-1) as f32,self.s(r) as f32);
            let mut p=null_mut();
            if !path.is_null()&&GdipCreatePen1(0xff000000|col,self.s(1).max(1) as f32,UnitPixel,&mut p)==0{
                if dashed{GdipSetPenDashStyle(p,DashStyleDash);}
                GdipDrawPath(g,p,path);GdipDeletePen(p);
            }if !path.is_null(){GdipDeletePath(path);}GdipDeleteGraphics(g);
        }
    }
    fn outline(&self,x:i32,y:i32,w:i32,h:i32,r:i32,col:u32){self.stroke_box(x,y,w,h,r,col,false);}
    fn circle(&self,x:i32,y:i32,d:i32,col:u32){self.box_fill(x,y,d,d,col,d/2);}
    /// The sign of a kind of file, or of the whole suite.
    fn logo(&self,x:i32,y:i32,n:i32,m:Option<Module>){
        const FILES:[&[u8];5]=[include_bytes!("../assets/icons/office.png"),include_bytes!("../assets/icons/documents.png"),include_bytes!("../assets/icons/presentations.png"),include_bytes!("../assets/icons/spreadsheets.png"),include_bytes!("../assets/icons/pdf.png")];
        thread_local!{static READY:std::cell::RefCell<std::collections::HashMap<(usize,i32),(*mut GpBitmap,Vec<u8>)>>=std::cell::RefCell::new(std::collections::HashMap::new());}
        let k=m.map_or(0,|m|Module::ALL.iter().position(|q|*q==m).unwrap()+1);let px=self.s(n).max(1);
        unsafe{let img=READY.with(|r|{let mut r=r.borrow_mut();if let Some(b)=r.get(&(k,px)){return b.0;}
            // Halved until it is near, so that small signs stay clear.
            let Some((mut w,mut h,mut v))=crate::pdf_draw::pixels(FILES[k]) else{return null_mut()};while w>=px*2{let (a,b)=(w/2,h/2);let mut o=Vec::with_capacity((a*b*4) as usize);for y in 0..b{for x in 0..a{let at=|x:i32,y:i32|{let i=((y*w+x)*4) as usize;[v[i] as u32,v[i+1] as u32,v[i+2] as u32,v[i+3] as u32]};let p=[at(2*x,2*y),at(2*x+1,2*y),at(2*x,2*y+1),at(2*x+1,2*y+1)];let sum:u32=p.iter().map(|c|c[3]).sum();for i in 0..3{o.push(if sum==0{0}else{(p.iter().map(|c|c[i]*c[3]).sum::<u32>()/sum) as u8});}o.push((sum/4) as u8);}}(w,h,v)=(a,b,o);}
            let mut b=null_mut();GdipCreateBitmapFromScan0(w,h,w*4,0x26200A,v.as_ptr(),&mut b);r.insert((k,px),(b,v));b});if img.is_null(){return;}
            let mut g=null_mut();if GdipCreateFromHDC(self.dc,&mut g)!=0{return;}GdipSetInterpolationMode(g,InterpolationModeHighQualityBicubic);GdipSetPixelOffsetMode(g,PixelOffsetModeHighQuality);GdipDrawImageRectI(g,img as _,self.s(x),self.s(y),px,px);GdipDeleteGraphics(g);}
    }
    fn thumbnail(&self,a:&mut App,p:&Path,x:i32,y:i32,w:i32,h:i32,m:Module,background:u32) {
        let b=cached_thumb(a,p);
        if !b.is_null(){unsafe{
            let mut bm:BITMAP=std::mem::zeroed();
            if GetObjectW(b,std::mem::size_of::<BITMAP>() as i32,&mut bm as *mut _ as *mut _)!=0&&bm.bmWidth>0&&bm.bmHeight>0 {
                let ratio=(w as f64/bm.bmWidth as f64).min(h as f64/bm.bmHeight as f64);
                let tw=(bm.bmWidth as f64*ratio) as i32;let th=(bm.bmHeight as f64*ratio) as i32;
                let dc=CreateCompatibleDC(self.dc);let old=SelectObject(dc,b);SetStretchBltMode(self.dc,HALFTONE);
                StretchBlt(self.dc,self.s(x+(w-tw)/2),self.s(y+(h-th)/2),self.s(tw),self.s(th),dc,0,0,bm.bmWidth,bm.bmHeight,SRCCOPY);
                SelectObject(dc,old);DeleteDC(dc);return;
            }
        }}
        let n=h.min(w).min(54);self.logo(x+(w-n)/2,y+(h-n)/2,n,Some(m));
    }
}
/// When a file was last changed, in local time. Network paths are not queried.
fn modified(path:&Path)->String{
    if path.to_string_lossy().starts_with("\\\\"){return String::new();}use std::os::windows::fs::MetadataExt;
    #[link(name="kernel32")]unsafe extern "system"{fn FileTimeToSystemTime(a:*const FILETIME,b:*mut SYSTEMTIME)->i32;fn GetLocalTime(b:*mut SYSTEMTIME);fn FileTimeToLocalFileTime(a:*const FILETIME,b:*mut FILETIME)->i32;}
    let Some(v)=std::fs::metadata(path).ok().map(|m|m.last_write_time()) else{return String::new()};
    unsafe{let f=FILETIME{dwLowDateTime:v as u32,dwHighDateTime:(v>>32) as u32};let mut l:FILETIME=std::mem::zeroed();let (mut t,mut n):(SYSTEMTIME,SYSTEMTIME)=std::mem::zeroed();if FileTimeToLocalFileTime(&f,&mut l)==0||FileTimeToSystemTime(&l,&mut t)==0{return String::new();}GetLocalTime(&mut n);
        if (t.wYear,t.wMonth,t.wDay)==(n.wYear,n.wMonth,n.wDay){return format!("Today {:02}:{:02}",t.wHour,t.wMinute);}
        format!("{} {} {}",t.wDay,["Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"][(t.wMonth as usize).clamp(1,12)-1],t.wYear)}
}
const PICKS:[&str;5]=["Resume","Letter","Report","Essay","Invoice"];
fn draw(c:&Canvas,a:&mut App,w:i32,h:i32){
    a.hits.clear();let dark=a.dark;
    let (bg,nav,ink,muted,line,hover,accent,edge)=if dark{(0x1b1c1f,0x17181a,0xe9e9eb,0x9d9ea6,0x34353a,0x2a2b2f,0x86b4f7,0x000000)}else{(0xfcfcfd,0xeff0f3,0x1c1d21,0x63656e,0xe2e3e8,0xf0f1f4,0x1f5fbf,0xcfd1d8)};
    c.box_fill(0,0,w,h,bg,0);c.box_fill(0,0,SIDE,h,nav,0);
    // Side list
    c.text(20,0,SIDE-24,TOP,"Rust Office",14,ink,600,DT_LEFT);
    let item=|c:&Canvas,a:&mut App,y:i32,code:u16,name:&str,act:Action,on:bool,dim:bool|{if on||a.hover==Some(act){c.box_fill(8,y,SIDE-16,34,if on{blend(nav,ink,8)}else{blend(nav,ink,4)},4);}let k=if dim{muted}else{ink};c.icon(16,y,22,34,code,15,k);c.text(48,y,SIDE-60,34,name,13,k,if on{600}else{400},DT_LEFT);c.hit(a,8,y,SIDE-16,34,act);};
    let home=matches!(a.page,Page::Home);
    item(c,a,56,0xE80F,"Home",Action::Home,home,false);item(c,a,92,0xE8E5,"Open file…",Action::Open,false,false);
    c.box_fill(20,138,SIDE-40,1,line,0);
    for (i,m) in Module::ALL.into_iter().enumerate(){let on=matches!(&a.page,Page::Module(q,_) if *q==m);let y=150+i as i32*36;item(c,a,y,0,m.title(),Action::Module(m),on,false);c.logo(17,y+7,20,Some(m));}
    item(c,a,h-46,if dark{0xE706}else{0xE708},if dark{"Light appearance"}else{"Dark appearance"},Action::Theme,false,false);
    // Search and window buttons
    let (sx,sw)=search_dims(w);let field=if dark{0x26272b}else{0xf1f2f5};c.box_fill(sx,9,sw,30,field,4);c.icon(sx+6,9,24,30,0xE721,12,muted);
    if !a.searching||a.edit.is_null(){let t=if a.query.is_empty(){"Search files and actions"}else{&a.query};c.text(sx+36,9,sw-90,30,t,12,muted,400,DT_LEFT);}c.text(sx+sw-54,9,46,30,"Ctrl+K",11,muted,400,DT_RIGHT);c.hit(a,sx,9,sw,30,Action::Search);
    let x=SIDE+40;let right=(w-40).min(x+1080);let cw=right-x;
    match a.page.clone(){
        Page::Home=>{
            // The four kinds side by side, then something ready-made of each.
            c.text(x,68,300,28,"New",18,ink,600,DT_LEFT);let gap=22;let bw=(cw-gap*3)/4;
            for (i,(m,name,desc,act)) in [(Module::Documents,"Document","Write letters, reports and more",Action::New),(Module::Presentations,"Presentation","Make and show slides",Action::Deck(0)),(Module::Spreadsheets,"Spreadsheet","Calculate, sort and make charts",Action::Sheet(0)),(Module::Pdf,"PDF","Edit, comment and sign",Action::Pdf(0))].into_iter().enumerate(){
                let bx=x+i as i32*(bw+gap);let hot=a.hover==Some(act);c.box_fill(bx,106,bw,72,if hot{blend(field,ink,6)}else{field},6);if hot{c.outline(bx,106,bw,72,6,accent);}c.logo(bx+14,119,46,Some(m));let full=bw>=270;c.text(bx+70,if full{118}else{129},bw-80,26,name,14,ink,600,DT_LEFT);if full{c.text(bx+70,142,bw-80,22,desc,12,muted,400,DT_LEFT);}c.hit(a,bx,106,bw,72,act);}
            let mut y=204;if h>=640{
                let first=editor::DESIGNS.len();let all=[Action::Template(template("Resume").unwrap_or(0)),Action::Deck(first),Action::Sheet(1),Action::Template(template("Report").unwrap_or(0)),Action::Deck(first+1),Action::Sheet(2)];let picks=&all[..if cw<800{3}else{6}];let docs=(picks.len()/3) as i32;
                c.text(x,y,300,26,"Ready-made",15,ink,600,DT_LEFT);let ph=((cw-gap*(docs*3-1))*100/(docs*433)).min(124);let mut bx=x;
                for act in picks{let pw=if matches!(act,Action::Template(_)){ph*77/100}else{ph*16/9};face(c,*act,bx,y+36,pw,ph,edge,(a.hover==Some(*act)).then_some(accent));let name=match act{Action::Template(n) if template("Resume")==Some(*n)=>"Resume",Action::Template(n)=>crate::templates::TEMPLATES[*n].name,Action::Deck(n)=>editor::deck_name(*n),Action::Sheet(n)=>editor::BOOKS[*n],Action::Pdf(n)=>editor::PDFS[*n],_=>""};c.text(bx,y+40+ph,pw+gap-4,22,name,12,ink,400,DT_LEFT);c.hit(a,bx,y+36,pw,ph+26,*act);bx+=pw+gap;}y+=36+ph+44;}
            if !a.open.is_empty(){c.text(x,y,200,26,"Open now",15,ink,600,DT_LEFT);y+=30;let mut bx=x;let open=a.open.clone();for (i,(own,name,dirty)) in open.iter().enumerate(){let m=unsafe{editor::kind_of(*own)};let act=Action::Document(i);let bw=(c.width(name,12,400)+if *dirty{52}else{40}).min(230);if bx+bw>right{break;}c.box_fill(bx,y,bw,30,if a.hover==Some(act){blend(field,ink,8)}else{field},4);c.logo(bx+8,y+6,18,Some(m));c.text(bx+30,y,bw-36,30,name,12,ink,400,DT_LEFT);if *dirty{c.circle(bx+bw-14,y+12,6,muted);}c.hit(a,bx,y,bw,30,act);bx+=bw+8;}y+=48;}
            c.text(x,y,200,28,"Recent",15,ink,600,DT_LEFT);let list_y=y+36;let bottom=h-34;
            if !a.history.files.is_empty(){
                let tools:[(Action,u16,bool);3]=[(Action::List,0xE8FD,!a.grid),(Action::Grid,0xF0E2,a.grid),(Action::Clear,0xE74D,false)];for (i,(act,code,on)) in tools.into_iter().enumerate(){let bx=right-96+i as i32*32;if on||a.hover==Some(act){c.box_fill(bx,y,30,28,hover,4);}if act==Action::Grid{for (dx,dy) in [(0,0),(8,0),(0,8),(8,8)]{c.box_fill(bx+8+dx,y+7+dy,6,6,if on{accent}else{muted},1);}}else{c.icon(bx,y,30,28,code,13,if on{accent}else{muted});}c.hit(a,bx,y,30,28,act);}
            }
            if a.history.files.is_empty(){
                c.box_fill(x,list_y,cw,1,line,0);c.text(x,list_y+14,cw,26,"Files you open or save appear here.",13,ink,400,DT_LEFT);c.text(x,list_y+38,cw,24,"You can also drop a file on this window.",12,muted,400,DT_LEFT);a.visible=1;
            }else if a.grid{
                let gap=18;let cols=((cw+gap)/160).clamp(3,7);let tw=(cw-gap*(cols-1))/cols;let th=136;let rows=((bottom-list_y+10)/(th+10)).max(1);a.visible=(cols*rows) as usize;a.start=a.start.min(a.max_start());
                for i in a.start..(a.start+a.visible).min(a.history.files.len()){
                    let p=a.history.files[i].clone();let m=Module::from_path(&p).unwrap();let k=(i-a.start) as i32;let tx=x+(k%cols)*(tw+gap);let ty=list_y+(k/cols)*(th+10);let act=Action::Recent(i);let hot=a.hover==Some(act)||a.hover==Some(Action::Remove(i));
                    c.box_fill(tx,ty,tw,96,if hot{blend(field,ink,5)}else{field},4);c.thumbnail(a,&p,tx+8,ty+8,tw-16,80,m,bg);c.text(tx,ty+99,tw,20,&p.file_name().unwrap_or_default().to_string_lossy(),12,ink,400,DT_LEFT);let when=stamp(a,&p);c.text(tx,ty+117,tw,17,&when,11,muted,400,DT_LEFT);c.hit(a,tx,ty,tw,th,act);
                    if hot{c.box_fill(tx+tw-28,ty+4,24,24,bg,4);c.icon(tx+tw-28,ty+4,24,24,0xE711,9,muted);}c.hit(a,tx+tw-28,ty+4,24,24,Action::Remove(i));
                }
            }else{
                let rh=36;let (folder,date)=(x+cw*46/100,right-150);c.text(x+34,list_y-4,200,20,"Name",11,muted,400,DT_LEFT);c.text(folder,list_y-4,200,20,"Folder",11,muted,400,DT_LEFT);c.text(date,list_y-4,110,20,"Changed",11,muted,400,DT_LEFT);c.box_fill(x,list_y+18,cw,1,line,0);let top=list_y+21;
                a.visible=((bottom-top)/rh).max(1) as usize;a.start=a.start.min(a.max_start());
                for i in a.start..(a.start+a.visible).min(a.history.files.len()){
                    let p=a.history.files[i].clone();let m=Module::from_path(&p).unwrap();let ry=top+(i-a.start) as i32*rh;let act=Action::Recent(i);let hot=a.hover==Some(act)||a.hover==Some(Action::Remove(i));if hot{c.box_fill(x,ry,cw,rh-1,hover,4);}
                    c.logo(x+7,ry+(rh-19)/2,19,Some(m));
                    c.text(x+34,ry,folder-x-46,rh,&p.file_name().unwrap_or_default().to_string_lossy(),13,ink,400,DT_LEFT);let parts:Vec<String>=p.parent().map(|q|q.components().map(|v|v.as_os_str().to_string_lossy().into_owned()).filter(|v|v!="\\").collect()).unwrap_or_default();let from=parts.len().saturating_sub(2);
                    c.text(folder,ry,date-folder-14,rh,&parts[from..].join(" › "),12,muted,400,DT_LEFT);let when=stamp(a,&p);c.text(date,ry,112,rh,&when,12,muted,400,DT_LEFT);c.hit(a,x,ry,cw,rh-1,act);if hot{c.icon(right-32,ry,26,rh,0xE711,9,muted);}c.hit(a,right-32,ry+4,26,rh-8,Action::Remove(i));
                }
            }
            if a.history.files.len()>a.visible{c.text(x,h-32,200,26,&format!("{}–{} of {}",a.start+1,(a.start+a.visible).min(a.history.files.len()),a.history.files.len()),11,muted,400,DT_LEFT);for (i,(act,code)) in [(Action::Up,0xE70E),(Action::Down,0xE70D)].into_iter().enumerate(){let bx=right-60+i as i32*30;if a.hover==Some(act){c.box_fill(bx,h-32,28,26,hover,4);}c.icon(bx,h-32,28,26,code,10,ink);c.hit(a,bx,h-32,28,26,act);}}
        },
        Page::Module(m,None)=>{
            let docs=m==Module::Documents;c.text(x,68,cw-140,28,match m{Module::Documents=>"New document",Module::Presentations=>"New presentation",Module::Pdf=>"New PDF",_=>"New spreadsheet"},18,ink,600,DT_LEFT);
            let gap=22;let cols=if docs{6}else{4};let pw=((cw-gap*(cols-1))/cols).min(if docs{142}else{236});let ph=match m{Module::Documents=>pw*13/10,Module::Presentations=>pw*9/16,_=>pw*11/16};let rows=if h>=108+2*(ph+44)+120{2}else{1};
            let list=shelf_of(m);let per=(cols*rows) as usize;let pages=list.len().div_ceil(per);a.shelf=a.shelf.min(pages-1);
            if pages>1{c.text(right-150,68,80,28,&format!("{} of {pages}",a.shelf+1),12,muted,400,DT_RIGHT);for (i,(on,code)) in [(a.shelf>0,0xE76B),(a.shelf+1<pages,0xE76C)].into_iter().enumerate(){let bx=right-62+i as i32*32;let act=Action::Shelf(i==1);if on&&a.hover==Some(act){c.box_fill(bx,68,30,28,hover,4);}c.icon(bx,68,30,28,code,11,if on{ink}else{line});if on{c.hit(a,bx,68,30,28,act);}}}
            for (i,(name,act)) in list.into_iter().skip(a.shelf*per).take(per).enumerate(){let bx=x+(i as i32%cols)*(pw+gap);let by=108+(i as i32/cols)*(ph+44);face(c,act,bx,by,pw,ph,edge,(a.hover==Some(act)).then_some(accent));c.text(bx,by+ph+6,pw,22,&name,12,ink,400,DT_LEFT);c.hit(a,bx,by,pw,ph+28,act);}
            let y=108+rows*(ph+44)+12;c.text(x,y,200,28,"Recent",15,ink,600,DT_LEFT);let top=y+34;c.box_fill(x,top,cw,1,line,0);let list:Vec<(usize,PathBuf)>=a.history.files.iter().cloned().enumerate().filter(|p|Module::from_path(&p.1)==Some(m)).collect();
            if list.is_empty(){c.text(x,top+12,cw,26,match m{Module::Documents=>"Documents you open or save appear here. Open a .docx file with Open file.",Module::Presentations=>"Presentations you open or save appear here. Open a .pptx file with Open file.",Module::Pdf=>"PDF files you open or save appear here. Open one to edit, comment, fill in or sign it.",_=>"Spreadsheets you open or save appear here. Open an .xlsx or .csv file with Open file."},13,muted,400,DT_LEFT);}
            for (k,(i,p)) in list.into_iter().enumerate(){let ry=top+4+k as i32*36;if ry+36>h-34{break;}let act=Action::Recent(i);if a.hover==Some(act){c.box_fill(x,ry,cw,35,hover,4);}c.logo(x+7,ry+8,20,Some(m));c.text(x+34,ry,cw*6/10,36,&p.file_name().unwrap_or_default().to_string_lossy(),13,ink,400,DT_LEFT);let when=stamp(a,&p);c.text(right-150,ry,140,36,&when,12,muted,400,DT_LEFT);c.hit(a,x,ry,cw,35,act);}
        },
        Page::Module(m,selected)=>{
            c.text(x,72,cw,34,m.title(),22,ink,600,DT_LEFT);c.text(x,112,cw,26,&format!("{} open in the editor.",m.title()),13,muted,400,DT_LEFT);
            if let Some(p)=selected{c.text(x,146,cw,26,&format!("Not opened: {}",p.to_string_lossy()),13,ink,400,DT_LEFT);}
            c.box_fill(x,188,120,32,if a.hover==Some(Action::Home){blend(field,ink,8)}else{field},4);c.text(x,188,120,32,"Back to home",12,ink,400,DT_CENTER);c.hit(a,x,188,120,32,Action::Home);
        }
    }
    if !a.status.is_empty(){c.text(x,h-30,cw-80,24,&a.status,12,if dark{0xffb295}else{0xa04027},400,DT_LEFT);}
    if a.searching{
        let results=search_results(a);let ph=if results.is_empty(){48}else{results.len() as i32*44+10};let panel=if dark{0x26272b}else{WHITE};c.box_fill(sx-1,43,sw+2,ph+2,line,6);c.box_fill(sx,44,sw,ph,panel,5);
        if results.is_empty(){c.text(sx+16,44,sw-30,48,"Nothing found",13,muted,400,DT_LEFT);}
        for(i,(act,title,desc))in results.into_iter().enumerate(){let ry=49+i as i32*44;if a.hover==Some(act)||i==0&&a.hover.is_none(){c.box_fill(sx+5,ry,sw-10,42,hover,4);}c.text(sx+16,ry+2,sw-32,21,&title,13,ink,400,DT_LEFT);c.text(sx+16,ry+21,sw-32,18,&desc,11,muted,400,DT_LEFT);c.hit(a,sx+5,ry,sw-10,42,act);}
    }
}
/// The whole window: the row of tabs, and the page below it.
fn compose(dc:HDC,dpi:i32,a:&mut App,pw:i32,ph:i32){unsafe{
    let top=editor::STRIP*dpi/96;let body=(ph-top).max(1);let layer=|h:i32,f:&mut dyn FnMut(&Canvas),y:i32|{let mem=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,pw,h);let old=SelectObject(mem,bmp);f(&Canvas{dc:mem,dpi});BitBlt(dc,0,y,pw,h,mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);};
    layer(body,&mut |c|draw(c,a,(pw*96+dpi-1)/dpi,(body*96+dpi-1)/dpi),top);for (r,_) in &mut a.hits{r.top+=top;r.bottom+=top;}
    let hover=match a.hover{Some(Action::Strip(p))=>Some(p),_=>None};layer(top,&mut |c|{let v=editor::home_row(c,hover,pw*96/dpi,a.dark,if a.dark{0x17181a}else{0xeff0f3},a.maximized);a.hits.extend(v.into_iter().map(|(r,p)|(r,Action::Strip(p))));},0);
}}
thread_local!{static STAMPS:std::cell::RefCell<HashMap<PathBuf,String>>=std::cell::RefCell::new(HashMap::new());}
fn stamp(_:&App,p:&Path)->String{STAMPS.with(|s|s.borrow_mut().entry(p.to_path_buf()).or_insert_with(||modified(p)).clone())}
unsafe fn pick(hwnd:HWND)->Option<PathBuf> {
    let mut buf=vec![0u16;32768];
    let filter:Vec<u16>="Office files\0*.docx;*.doc;*.odt;*.rtf;*.txt;*.rosx;*.pdf;*.pptx;*.potx;*.ppsx;*.ppt;*.odp;*.xlsx;*.xlsm;*.xltx;*.csv;*.tsv\0Documents\0*.docx;*.doc;*.odt;*.rtf;*.txt;*.rosx\0Presentations\0*.pptx;*.potx;*.ppsx;*.ppt;*.odp\0Spreadsheets\0*.xlsx;*.xlsm;*.xltx;*.xltm;*.csv;*.tsv\0PDF\0*.pdf\0\0".encode_utf16().collect();
    let mut ofn:OPENFILENAMEW=unsafe { std::mem::zeroed() };
    ofn.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32; ofn.hwndOwner=hwnd; ofn.lpstrFilter=filter.as_ptr(); ofn.nFilterIndex=1;
    ofn.lpstrFile=buf.as_mut_ptr(); ofn.nMaxFile=buf.len() as u32; ofn.Flags=OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER;
    if unsafe {GetOpenFileNameW(&mut ofn)} != 0 {
        use std::os::windows::ffi::OsStringExt;
        Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|&v|v==0).unwrap_or(buf.len())])))
    } else { None }
}
unsafe fn style_window(hwnd:HWND,dark:bool)->bool{
    unsafe{
        let hwnd=GetAncestor(hwnd,GA_ROOT);let mode=dark as i32; DwmSetWindowAttribute(hwnd,DWMWA_USE_IMMERSIVE_DARK_MODE as u32,&mode as *const _ as *const _,4);
        let corner=DWMWCP_ROUND;DwmSetWindowAttribute(hwnd,DWMWA_WINDOW_CORNER_PREFERENCE as u32,&corner as *const _ as *const _,4);
        // No see-through backdrop: it would show for a moment before the first page is painted.
        let plain=1i32;DwmSetWindowAttribute(hwnd,DWMWA_SYSTEMBACKDROP_TYPE as u32,&plain as *const _ as *const _,4)>=0
    }
}
unsafe fn place_edit(hwnd:HWND,a:&mut App){
    unsafe{
        if a.edit.is_null(){return;}let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);let dpi=GetDpiForWindow(hwnd).max(96) as i32;
        let (sx,sw)=search_dims(r.right*96/dpi);
        MoveWindow(a.edit,(sx+34)*dpi/96,(15+editor::STRIP)*dpi/96,(sw-92).max(20)*dpi/96,20*dpi/96,1);
        let previous=a.edit_font;
        a.edit_font=CreateFontW(-13*dpi/96,0,0,0,400,0,0,0,1,0,0,5,0,wide(font_family()).as_ptr());
        SendMessageW(a.edit,WM_SETFONT,a.edit_font as usize,1);if !previous.is_null(){DeleteObject(previous);}
    }
}
unsafe fn close_search(hwnd:HWND,ptr:*mut App){
    unsafe{
        let a=&mut *ptr;if a.searching{a.searching=false;a.query.clear();a.hover=None;ShowWindow(a.edit,SW_HIDE);SetFocus(hwnd);InvalidateRect(hwnd,null(),0);}
    }
}
unsafe extern "system" fn edit_proc(edit:HWND,msg:u32,wp:WPARAM,lp:LPARAM,_:usize,parent:usize)->LRESULT{
    unsafe{
        let hwnd=parent as HWND;let ptr=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut App;
        if !ptr.is_null()&&msg==WM_KEYDOWN{
            if wp as u16==VK_ESCAPE {close_search(hwnd,ptr);return 0;}
            if wp as u16==VK_RETURN {
                let first=search_results(&*ptr).first().map(|r|r.0);
                if let Some(act)=first{perform(hwnd,ptr,act);}return 0;
            }
        }
        DefSubclassProc(edit,msg,wp,lp)
    }
}
/// Whether the editor takes files of this kind.
fn editable(p:&Path)->bool{Module::from_path(p).is_some()}
unsafe fn start(hwnd:HWND,ptr:*mut App,what:editor::Start){unsafe{(*ptr).focus=None;(*ptr).status=match editor::launch(hwnd,(*ptr).dark,what){std::result::Result::Ok(())=>String::new(),Err(e)=>format!("Could not open: {e}")};InvalidateRect(hwnd,null(),0);}}
unsafe fn perform(hwnd: HWND, ptr:*mut App, action:Action) {
    unsafe {
        if action==Action::Search{
            let edit=(*ptr).edit;
            if !(*ptr).searching{(*ptr).searching=true;(*ptr).query.clear();SetWindowTextW(edit,wide("").as_ptr());place_edit(hwnd,&mut *ptr);ShowWindow(edit,SW_SHOW);}
            SetFocus(edit);InvalidateRect(hwnd,null(),0);return;
        }
        close_search(hwnd,ptr);
        if action==Action::Theme{let dark=!(*ptr).dark;(*ptr).look(dark);style_window(hwnd,dark);InvalidateRect((*ptr).edit,null(),1);InvalidateRect(hwnd,null(),0);appearance(dark);return;}
        if let Action::Strip(part)=action{use editor::Part::*;(*ptr).hover=None;match part{
            Min=>{ShowWindow(GetAncestor(hwnd,GA_ROOT),SW_MINIMIZE);},Max=>{let f=GetAncestor(hwnd,GA_ROOT);if editor::frame::is_full(f){editor::frame::full_screen(f);}else{ShowWindow(f,if IsZoomed(f)!=0{SW_RESTORE}else{SW_MAXIMIZE});}},Quit=>{PostMessageW(hwnd,WM_CLOSE,0,0);},
            Home=>perform(hwnd,ptr,Action::Home),New=>{let mut b=(*ptr).hits.iter().find(|(_,a)|*a==action).map_or(RECT{left:0,top:0,right:0,bottom:0},|(r,_)|*r);MapWindowPoints(hwnd,null_mut(),&mut b as *mut _ as *mut POINT,2);let dark=(*ptr).dark;if let Some(n)=editor::ask_fresh(hwnd,dark,b){perform(hwnd,ptr,[Action::New,Action::Deck(0),Action::Sheet(0),Action::Pdf(0),Action::Open][n.min(4)]);}},Tab(n)=>editor::home_tab(n),Close(n)=>editor::home_close(n)}InvalidateRect(hwnd,null(),0);return;}
    }
    let selected=if action==Action::Open {unsafe {pick(hwnd)}} else {None};
    let clear=if action==Action::Clear {unsafe { MessageBoxW(hwnd,wide("Clear all recent file entries? Your documents will not be deleted.").as_ptr(),wide("Clear recent history").as_ptr(),MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2)==IDYES }} else {false};
    // Route live document selections before borrowing launcher state across the 
    // native window creation (which can update the recent history synchronously).
    if unsafe{IsWindowVisible(hwnd)}!=0{
        let target=match action{
            Action::New=>Some(editor::Start::Blank),Action::Template(n)=>Some(editor::Start::Template(n)),Action::Deck(n)=>Some(editor::Start::Deck(n)),Action::Sheet(n)=>Some(editor::Start::Sheet(n)),Action::Pdf(n)=>Some(editor::Start::Pdf(n)),
            Action::Open=>selected.as_ref().filter(|p|editable(p)&&p.is_file()).map(|p|editor::Start::File(p.clone())),
            Action::Recent(i)=>unsafe{(&(*ptr).history.files).get(i).filter(|p|editable(p)&&p.is_file()).map(|p|editor::Start::File(p.clone()))},
            _=>None
        };
        if let Some(what)=target{unsafe{start(hwnd,ptr,what);}return;}
        if let Action::Document(i)=action{unsafe{if let Some(h)=(&(*ptr).open).get(i).map(|v|v.0){editor::bring(h);}}return;}
    }
    let a=unsafe {&mut *ptr};
    match action {
        Action::Home=>{a.page=Page::Home;a.focus=None;},
        Action::Search|Action::New|Action::Deck(_)|Action::Sheet(_)|Action::Pdf(_)|Action::Template(_)|Action::Document(_)=>{},
        Action::Grid=>{a.grid=true;a.start=0;a.page=Page::Home;},
        Action::List=>{a.grid=false;a.start=0;a.page=Page::Home;},
        Action::Strip(_)=>{},
        Action::Module(m)=>{a.page=Page::Module(m,None);a.shelf=0;a.focus=None;},
        Action::Open=>{if let Some(p)=selected {a.select(p);}},
        Action::Theme=>{},
        Action::Shelf(on)=>a.shelf=if on{a.shelf+1}else{a.shelf.saturating_sub(1)},
        Action::Recent(i)=>{if let Some(p)=a.history.files.get(i).cloned(){a.select(p);}},
        Action::Remove(i)=>{if i<a.history.files.len(){a.history.files.remove(i);a.persist();a.focus=None;}},
        Action::Clear=>{if clear {a.history.files.clear();a.start=0;a.persist();a.focus=None;}},
        Action::Up=>a.start=a.start.saturating_sub(1),
        Action::Down=>a.start=(a.start+1).min(a.max_start()),
    }
    unsafe {InvalidateRect(hwnd,null(),0);}
}
unsafe extern "system" fn wnd(hwnd:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT {
    unsafe {
        let ptr=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut App;
        match msg {
            WM_CREATE=>{
                let mut a=Box::new(App::new());style_window(hwnd,a.dark);
                a.edit=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|ES_AUTOHSCROLL as u32,0,0,100,24,hwnd,100usize as HMENU,GetModuleHandleW(null()),null());
                if !a.edit.is_null(){SetWindowSubclass(a.edit,Some(edit_proc),1,hwnd as usize);SendMessageW(a.edit,0x1501,1,wide("Search files and actions").as_ptr() as isize);}
                place_edit(hwnd,&mut a);DragAcceptFiles(hwnd,1);
                SetWindowLongPtrW(hwnd,GWLP_USERDATA,Box::into_raw(a) as isize);0
            },
            WM_NCCALCSIZE if wp!=0=>{
                if IsZoomed(hwnd)!=0{let params=&mut *(lp as *mut NCCALCSIZE_PARAMS);let monitor=MonitorFromWindow(hwnd,MONITOR_DEFAULTTONEAREST);let mut mi:MONITORINFO=std::mem::zeroed();mi.cbSize=std::mem::size_of::<MONITORINFO>() as u32;if GetMonitorInfoW(monitor,&mut mi)!=0{params.rgrc[0]=mi.rcWork;}}0
            },
            WM_NCHITTEST if !ptr.is_null()=>{if editor::frame::passes(hwnd,lp){return HTTRANSPARENT as isize;}let framed=editor::frame::framed(hwnd);
                let mut p=POINT{x:lp as i16 as i32,y:(lp>>16) as i16 as i32};ScreenToClient(hwnd,&mut p);
                let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);let dpi=GetDpiForWindow(hwnd).max(96) as i32;let edge=8*dpi/96;
                if !framed&&IsZoomed(hwnd)==0{
                    let left=p.x<edge;let right=p.x>=r.right-edge;let top=p.y<edge;let bottom=p.y>=r.bottom-edge;
                    if top&&left{return HTTOPLEFT as isize;}if top&&right{return HTTOPRIGHT as isize;}if bottom&&left{return HTBOTTOMLEFT as isize;}if bottom&&right{return HTBOTTOMRIGHT as isize;}
                    if left{return HTLEFT as isize;}if right{return HTRIGHT as isize;}if top{return HTTOP as isize;}if bottom{return HTBOTTOM as isize;}
                }
                if p.y<(TOP+editor::STRIP)*dpi/96&&!(*ptr).hits.iter().any(|(r,_)|p.x>=r.left&&p.x<r.right&&p.y>=r.top&&p.y<r.bottom){if framed{HTTRANSPARENT as isize}else{HTCAPTION as isize}}else{HTCLIENT as isize}
            },
            WM_COMMAND if !ptr.is_null()=>{
                if (wp&0xffff)==100&&(wp>>16)&0xffff==EN_CHANGE as usize{
                    let a=&mut *ptr;if a.searching{let n=GetWindowTextLengthW(a.edit).max(0);let mut v=vec![0u16;n as usize+1];let copied=GetWindowTextW(a.edit,v.as_mut_ptr(),n+1);a.query=String::from_utf16_lossy(&v[..copied.max(0) as usize]);InvalidateRect(hwnd,null(),0);}
                }0
            },
            WM_CTLCOLOREDIT if !ptr.is_null()=>{
                let dc=wp as HDC;let a=&*ptr;let col=if a.dark{0x26272b}else{0xf1f2f5};SetBkColor(dc,rgb(col));SetTextColor(dc,rgb(if a.dark{0xf5f5f7}else{0x1d1d1f}));SetDCBrushColor(dc,rgb(col));GetStockObject(DC_BRUSH) as isize
            },
            WM_DROPFILES if !ptr.is_null()=>{
                close_search(hwnd,ptr);let drop=wp as HDROP;let n=DragQueryFileW(drop,u32::MAX,null_mut(),0);
                let mut paths=Vec::new();for i in 0..n.min(99){let len=DragQueryFileW(drop,i,null_mut(),0);let mut v=vec![0u16;len as usize+1];if DragQueryFileW(drop,i,v.as_mut_ptr(),len+1)>0{use std::os::windows::ffi::OsStringExt;paths.push(PathBuf::from(std::ffi::OsString::from_wide(&v[..len as usize])));}}
                DragFinish(drop);if IsWindowVisible(hwnd)!=0&&!paths.is_empty()&&paths.iter().all(|p|editable(p)&&p.is_file()){for p in paths{start(hwnd,ptr,editor::Start::File(p));}}else{let a=&mut *ptr;for p in paths.into_iter().rev(){a.select(p);}if IsWindowVisible(hwnd)!=0{a.page=Page::Home;}}InvalidateRect(hwnd,null(),0);0
            },
            WM_CLOSE=>{let f=GetAncestor(hwnd,GA_ROOT);if f==hwnd{DestroyWindow(hwnd);}else{SendMessageW(f,WM_CLOSE,0,0);}0},
            WM_SHOWWINDOW=>{if wp!=0{STAMPS.with(|s|s.borrow_mut().clear());}DefWindowProcW(hwnd,msg,wp,lp)},
            WM_COPYDATA if !ptr.is_null()=>{let d=&*(lp as *const CopyData);if d.dwData!=FORWARD||d.cbData as usize>65536||d.cbData%2!=0||d.lpData.is_null()&&d.cbData>0{return 0;}
                let v:Vec<u16>=(0..d.cbData as usize/2).map(|i|std::ptr::read_unaligned((d.lpData as *const u16).add(i))).collect();use std::os::windows::ffi::OsStringExt;let path=PathBuf::from(std::ffi::OsString::from_wide(&v));
                if IsWindowEnabled(GetAncestor(hwnd,GA_ROOT))==0{return 0;}if !v.is_empty()&&path.is_file()&&editable(&path){start(hwnd,ptr,editor::Start::File(path));}else{if let Some(m)=path.to_string_lossy().strip_prefix('?').and_then(part_of){(*ptr).page=Page::Module(m,None);(*ptr).start=0;InvalidateRect(hwnd,null(),0);}editor::front(hwnd);}FORWARD as isize},
            WM_DESTROY=>{if !ptr.is_null(){SetWindowLongPtrW(hwnd,GWLP_USERDATA,0);drop(Box::from_raw(ptr));}PostQuitMessage(0);0},
            WM_ERASEBKGND=>1,
            WM_GETMINMAXINFO=>{let p=lp as *mut MINMAXINFO; let dpi=GetDpiForWindow(hwnd).max(96) as i32;(*p).ptMinTrackSize.x=860*dpi/96;(*p).ptMinTrackSize.y=600*dpi/96;0},
            WM_PAINT=>{
                let mut ps:PAINTSTRUCT=std::mem::zeroed(); let dc=BeginPaint(hwnd,&mut ps);
                if !ptr.is_null(){(*ptr).open=editor::open_documents();
                    let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);
                    let (pw,ph)=(r.right.max(1),r.bottom.max(1));let dpi=GetDpiForWindow(hwnd).max(96) as i32;
                    compose(dc,dpi,&mut *ptr,pw,ph);
                }
                EndPaint(hwnd,&ps);0
            },
            WM_SIZE=>{if !ptr.is_null(){(*ptr).maximized=IsZoomed(GetAncestor(hwnd,GA_ROOT))!=0;place_edit(hwnd,&mut *ptr);}InvalidateRect(hwnd,null(),0);0},
            WM_DPICHANGED=>{let r=&*(lp as *const RECT);SetWindowPos(hwnd,null_mut(),r.left,r.top,r.right-r.left,r.bottom-r.top,SWP_NOZORDER|SWP_NOACTIVATE);InvalidateRect(hwnd,null(),0);0},
            WM_MOUSEMOVE if !ptr.is_null()=>{
                let x=lp as i16 as i32; let y=(lp>>16) as i16 as i32;
                let a=&mut *ptr;
                let hit=a.hits.iter().rev().find(|(r,_)|x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom).map(|(_,act)|*act);
                if a.hover!=hit {a.hover=hit; InvalidateRect(hwnd,null(),0);}
                SetCursor(LoadCursorW(null_mut(),if hit.is_some(){IDC_HAND}else{IDC_ARROW}));
                let mut t: TRACKMOUSEEVENT=std::mem::zeroed(); t.cbSize=std::mem::size_of::<TRACKMOUSEEVENT>() as u32; t.dwFlags=TME_LEAVE; t.hwndTrack=hwnd; TrackMouseEvent(&mut t);0
            },
            0x02A3 if !ptr.is_null()=>{(*ptr).hover=None;InvalidateRect(hwnd,null(),0);0},
            WM_LBUTTONUP if !ptr.is_null()=>{
                let x=(lp as i16) as i32;let y=((lp>>16) as i16) as i32;
                let hit=(*ptr).hits.iter().rev().find(|(r,_)|x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom).map(|(_,a)|*a);
                if let Some(a)=hit{(*ptr).focus=None;perform(hwnd,ptr,a);}else{close_search(hwnd,ptr);}0
            },
            WM_MOUSEWHEEL if !ptr.is_null()=>{
                if matches!((*ptr).page,Page::Home) {let z=((wp>>16) as i16) as i32;let a=&mut *ptr;if z>0 {a.start=a.start.saturating_sub(3)}else if z<0{a.start=(a.start+3).min(a.max_start())}InvalidateRect(hwnd,null(),0);}0
            },
            WM_KEYDOWN if !ptr.is_null()=>{
                let key=wp as u16;
                if key==VK_ESCAPE {if (*ptr).searching{close_search(hwnd,ptr);}else if !matches!((*ptr).page,Page::Home)||!editor::home_back(){perform(hwnd,ptr,Action::Home);}}
                else if GetKeyState(VK_CONTROL as i32)<0&&key==VK_TAB{let n=editor::home_count();if n>0{editor::home_tab(if GetKeyState(VK_SHIFT as i32)<0{n-1}else{0});}}
                else if GetKeyState(VK_CONTROL as i32)<0&&(b'1' as u16..=b'9' as u16).contains(&key){editor::home_tab((key-b'1' as u16) as usize);}
                else if GetKeyState(VK_CONTROL as i32)<0&&(key==b'N' as u16||key==b'T' as u16){let act=match (*ptr).page{Page::Module(Module::Presentations,_)=>Action::Deck(0),Page::Module(Module::Spreadsheets,_)=>Action::Sheet(0),Page::Module(Module::Pdf,_)=>Action::Pdf(0),_=>Action::New};perform(hwnd,ptr,act);}
                else if key==b'K' as u16 && GetKeyState(VK_CONTROL as i32)<0 {perform(hwnd,ptr,Action::Search);}
                else if key==b'O' as u16 && GetKeyState(VK_CONTROL as i32)<0 {perform(hwnd,ptr,Action::Open);}
                else if key==VK_TAB {
                    let a=&mut *ptr;let mut actions=Vec::new();for (_,act) in &a.hits{if !actions.contains(act){actions.push(*act);}}let n=actions.len();
                    if n>0 {let old=a.focus.and_then(|f|actions.iter().position(|v|*v==f));
                        let i=if GetKeyState(VK_SHIFT as i32)<0 {old.map(|i|(i+n-1)%n).unwrap_or(n-1)}else{old.map(|i|(i+1)%n).unwrap_or(0)};
                        a.focus=Some(actions[i]);InvalidateRect(hwnd,null(),0);}
                } else if key==VK_RETURN||key==VK_SPACE {if let Some(a)=(*ptr).focus{perform(hwnd,ptr,a);}}
                else if matches!((*ptr).page,Page::Home) {if key==VK_UP{perform(hwnd,ptr,Action::Up);}else if key==VK_DOWN{perform(hwnd,ptr,Action::Down);}}
                0
            },
            _=>DefWindowProcW(hwnd,msg,wp,lp)
        }
    }
}
#[repr(C)]#[allow(non_snake_case)]struct CopyData{dwData:usize,cbData:u32,lpData:*mut std::ffi::c_void}
const FORWARD:usize=0x524f_4631;
/// Hand a request to a window that is already running. An empty path only brings it forward.
unsafe fn forward(path:Option<&Path>)->bool{unsafe{
    use std::os::windows::ffi::OsStrExt;let h=FindWindowW(wide("RustOfficeSuiteWindow").as_ptr(),null());if h.is_null(){return false;}let mut pid=0;GetWindowThreadProcessId(h,&mut pid);AllowSetForegroundWindow(pid);
    let v:Vec<u16>=path.map(|p|p.as_os_str().encode_wide().collect()).unwrap_or_default();let d=CopyData{dwData:FORWARD,cbData:v.len() as u32*2,lpData:v.as_ptr() as *mut _};let mut r=0;
    SendMessageTimeoutW(h,WM_COPYDATA,0,&d as *const _ as isize,SMTO_ABORTIFHUNG,15000,&mut r)!=0&&r==FORWARD
}}
/// The start screen in its own frame, not shown yet.
unsafe fn home_window(name:&str,f:WNDPROC)->HWND{unsafe{
    let h=GetModuleHandleW(null());let class=wide(name);let wc=WNDCLASSW{style:CS_HREDRAW|CS_VREDRAW,lpfnWndProc:f,hInstance:h,hCursor:LoadCursorW(null_mut(),IDC_ARROW),lpszClassName:class.as_ptr(),..std::mem::zeroed()};
    RegisterClassW(&wc);let frame=editor::frame::new(None,false);if frame.is_null(){return null_mut();}let mut r:RECT=std::mem::zeroed();GetClientRect(frame,&mut r);
    let hwnd=CreateWindowExW(0,class.as_ptr(),wide("Start").as_ptr(),WS_CHILD|WS_CLIPCHILDREN|WS_CLIPSIBLINGS,0,0,r.right,r.bottom,frame,null_mut(),h,null());editor::frame::set_home(hwnd);hwnd
}}
/// The part of the suite a shortcut stands for.
fn part_of(n:&str)->Option<Module>{Module::ALL.into_iter().find(|m|m.title().eq_ignore_ascii_case(n))}
pub fn run() {
    if let Some(code)=install::started(){std::process::exit(code);}
    let part=std::env::args().find_map(|a|a.strip_prefix("--home=").and_then(part_of));
    let files:Vec<PathBuf>=std::env::args_os().skip(1).filter(|a|!a.to_string_lossy().starts_with("--")).filter_map(|a|std::path::absolute(PathBuf::from(a)).ok()).filter(|p|p.is_file()).take(20).collect();
    unsafe {let new=std::env::args().any(|a|a=="--documents"||a=="--separate");if !new{if files.is_empty(){if forward(part.map(|m|format!("?{}",m.title())).as_ref().map(|t|Path::new(t.as_str()))){return;}}else if forward(Some(&files[0])){for f in &files[1..]{forward(Some(f));}return;}}
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);let com=CoInitializeEx(null(),COINIT_APARTMENTTHREADED as u32);
        let hwnd=home_window("RustOfficeStart",Some(wnd));if hwnd.is_null(){if com>=0{CoUninitialize();}return;}let show=!std::env::args().any(|a|a=="--documents")&&files.is_empty();if show{editor::frame::open_home_first(hwnd);if let Some(m)=part{let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut App;if !p.is_null(){(*p).page=Page::Module(m,None);InvalidateRect(hwnd,null(),0);}}}
        if std::env::args().any(|x|x=="--documents"){let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut App;if !p.is_null(){start(hwnd,p,editor::Start::Blank);}}
        let opened=!files.is_empty();for f in files{let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut App;if !p.is_null(){start(hwnd,p,editor::Start::File(f));}}
        // When none of the files could be opened, the start screen says why.
        if opened&&editor::shown_count()==0{editor::frame::open_home_first(hwnd);}
        let mut m:MSG=std::mem::zeroed();
        while GetMessageW(&mut m,null_mut(),0,0)>0{TranslateMessage(&m);DispatchMessageW(&m);}if com>=0{CoUninitialize();}
    }
}




#[cfg(test)]
mod rendering_tests {
    use super::*;
    #[test]
    fn native_window_search_view_and_drop(){
        use windows_sys::Win32::System::Memory::*;
        use std::os::windows::ffi::OsStrExt;
        unsafe{
            let instance=GetModuleHandleW(null());let class=wide("RustOfficeSuiteTestWindow");
            let wc=WNDCLASSW{lpfnWndProc:Some(wnd),hInstance:instance,lpszClassName:class.as_ptr(),..std::mem::zeroed()};
            assert_ne!(RegisterClassW(&wc),0);
            let hwnd=CreateWindowExW(0,class.as_ptr(),wide("Office test").as_ptr(),WS_OVERLAPPEDWINDOW,0,0,1000,740,null_mut(),null_mut(),instance,null());
            assert!(!hwnd.is_null());
            let ptr=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut App;
            assert!(!ptr.is_null());(*ptr).writable=false;(*ptr).file=PathBuf::new();(*ptr).history=History::default();(*ptr).status.clear();
            perform(hwnd,ptr,Action::Search);
            assert!((*ptr).searching);
            SetWindowTextW((*ptr).edit,wide("grid").as_ptr());
            assert_eq!((*ptr).query,"grid");
            assert_eq!(std::mem::discriminant(&search_results(&*ptr)[0].0),std::mem::discriminant(&Action::Grid));
            // Enter invokes the first matching action via the actual edit subclass.
            SendMessageW((*ptr).edit,WM_KEYDOWN,VK_RETURN as usize,0);
            assert!(!(*ptr).searching&&(*ptr).grid);
            perform(hwnd,ptr,Action::List);assert!(!(*ptr).grid);
            let fixture=std::env::temp_dir().join(format!("office-drop-test-{}.txt",std::process::id()));
            std::fs::write(&fixture,"test fixture").unwrap();
            let names:Vec<u16>=fixture.as_os_str().encode_wide().chain([0,0]).collect();
            let offset=std::mem::size_of::<DROPFILES>();let size=offset+names.len()*2;
            let handle=GlobalAlloc(GHND,size);assert!(!handle.is_null());
            let bytes=GlobalLock(handle) as *mut u8;assert!(!bytes.is_null());
            let header=DROPFILES{pFiles:offset as u32,pt:POINT{x:0,y:0},fNC:0,fWide:1};
            std::ptr::write_unaligned(bytes as *mut DROPFILES,header);
            std::ptr::copy_nonoverlapping(names.as_ptr() as *const u8,bytes.add(offset),names.len()*2);
            GlobalUnlock(handle);
            SendMessageW(hwnd,WM_DROPFILES,handle as usize,0);
            assert_eq!((*ptr).history.files.first(),Some(&fixture));
            assert!(matches!((*ptr).page,Page::Module(Module::Documents,Some(_))));
            std::fs::remove_file(fixture).unwrap();
            DestroyWindow(hwnd);
            UnregisterClassW(class.as_ptr(),instance);
        }
    }
    /// Home is a tab: same place on screen, same row of documents, and a way back.
    #[test]
    fn home_is_a_tab(){unsafe{
        let home=home_window("RustOfficeHomeTest",Some(wnd));let window=GetParent(home);let ptr=GetWindowLongPtrW(home,GWLP_USERDATA) as *mut App;(*ptr).writable=false;(*ptr).file=PathBuf::new();(*ptr).history=History::default();editor::frame::open_home_first(home);
        let press=|part:editor::Part|{let dc=GetDC(home);let mut r:RECT=std::mem::zeroed();GetClientRect(home,&mut r);compose(dc,GetDpiForWindow(home) as i32,&mut *ptr,r.right,r.bottom);ReleaseDC(home,dc);let q=(*ptr).hits.iter().find(|h|h.1==Action::Strip(part)).unwrap_or_else(||panic!("no {part:?}")).0;assert!(q.right<=r.right&&q.bottom<=r.bottom);
            let at=((q.top+q.bottom)/2)<<16|((q.left+q.right)/2);SendMessageW(home,WM_LBUTTONUP,0,at as isize);};
        let seen=|h:HWND|IsWindowVisible(h)!=0;let place=|h:HWND|{let mut r:RECT=std::mem::zeroed();GetWindowRect(h,&mut r);(r.left,r.top,r.right,r.bottom)};
        // Windows in the frame that still wait to be painted.
        unsafe extern "system" fn waits(h:HWND,n:LPARAM)->windows_sys::core::BOOL{unsafe{let covered=editor::frame::home().is_some_and(|s|IsWindowVisible(s)!=0&&s!=h&&IsChild(s,h)==0);if IsWindowVisible(h)!=0&&!covered&&GetUpdateRect(h,null_mut(),0)!=0{*(n as *mut u32)+=1;}1}}
        let unpainted=||{let mut n=0u32;EnumChildWindows(window,Some(waits),&mut n as *mut _ as isize);n};
        assert!(seen(home)&&seen(window));editor::answer(&[0]);press(editor::Part::New);let (a,_)=editor::shown().unwrap();assert!(seen(a)&&!seen(home)&&place(a)==place(window)&&seen(window));
        editor::go_home(a);assert!(seen(home));editor::answer(&[2]);press(editor::Part::New);editor::answer(&[]);let (b,n)=editor::shown().unwrap();assert!(editor::kind_of(b)==Module::Spreadsheets);assert_eq!(n,2,"a second document joins the same row");assert!(b!=a&&seen(b)&&!seen(home)&&!seen(a));
        SetWindowPos(window,null_mut(),-5900,90,1100,760,SWP_NOZORDER|SWP_NOACTIVATE);editor::go_home(b);assert_eq!(place(home),place(b),"home opens exactly where the document was");
        // The window itself never goes away, and the next page is complete the moment a tab was chosen.
        press(editor::Part::Tab(0));assert_eq!(unpainted(),0);assert!(seen(window)&&seen(a)&&!seen(home)&&!seen(b));editor::go_home(a);assert_eq!(unpainted(),0);assert!(seen(home)&&seen(window));
        SendMessageW(home,WM_KEYDOWN,VK_ESCAPE as usize,0);assert!(seen(a)&&!seen(home),"Esc goes back to the document");
        editor::go_home(a);press(editor::Part::Close(0));assert!(seen(home)&&IsWindow(a)==0);press(editor::Part::Tab(0));assert!(seen(b)&&!seen(home));
        editor::go_home(b);press(editor::Part::Close(0));assert!(seen(home)&&seen(window));assert_eq!(editor::home_count(),0);
        editor::answer(&[0]);press(editor::Part::New);editor::answer(&[]);SendMessageW(window,WM_CLOSE,0,0);assert!(IsWindow(home)==0&&IsWindow(window)==0,"closing the window ends the program");let mut m:MSG=std::mem::zeroed();while PeekMessageW(&mut m,null_mut(),0,0,PM_REMOVE)!=0{}
    }}
    #[test]
    fn high_dpi_geometry_and_antialias() {
        assert!(aa_ready());
        unsafe{
            let dpi=144;let w=900;let h=680;let pw=w*dpi/96;let ph=h*dpi/96;
            let mut bi:BITMAPINFO=std::mem::zeroed();
            bi.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;bi.bmiHeader.biWidth=pw;bi.bmiHeader.biHeight=-ph;bi.bmiHeader.biPlanes=1;bi.bmiHeader.biBitCount=32;bi.bmiHeader.biCompression=BI_RGB;
            let dc=CreateCompatibleDC(null_mut());let mut pixels:*mut std::ffi::c_void=null_mut();let bmp=CreateDIBSection(dc,&bi,DIB_RGB_COLORS,&mut pixels,null_mut(),0);
            assert!(!bmp.is_null()&&!dc.is_null());let old=SelectObject(dc,bmp);
            let mut a=App::new();a.history=History::default();a.writable=false;a.status.clear();a.dark=false;
            draw(&Canvas{dc,dpi},&mut a,w,h);GdiFlush();
            for (r,_) in &a.hits{assert!(r.left>=0&&r.top>=0&&r.right<=pw&&r.bottom<=ph,"hit outside viewport");}
            // Check a vector rounded rectangle has intermediate edge colours.
            let c=Canvas{dc,dpi};c.box_fill(10,400,80,80,WHITE,0);c.box_fill(10,400,80,80,0x000000,20);GdiFlush();
            let raw=std::slice::from_raw_parts(pixels as *const u8,(pw*ph*4) as usize);
            let mut coverage=false;
            for y in 600..630{for x in 15..45{let i=((y*pw+x)*4) as usize;let v=raw[i];if v>0&&v<255{coverage=true;}}}
            assert!(coverage,"rounded edge should include antialiasing coverage");
            SelectObject(dc,old);DeleteObject(bmp);DeleteDC(dc);
        }
    }
    #[test]
    fn render_themes() { assert!(font_family().starts_with("Segoe UI"));
        unsafe {
            for dark in [true,false] {
                let w=1184; let h=781;
                let mut bi:BITMAPINFO=std::mem::zeroed();
                bi.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                bi.bmiHeader.biWidth=w;bi.bmiHeader.biHeight=-h;
                bi.bmiHeader.biPlanes=1;bi.bmiHeader.biBitCount=32;bi.bmiHeader.biCompression=BI_RGB;
                let dc=CreateCompatibleDC(null_mut());
                let mut pixels:*mut std::ffi::c_void=null_mut();
                let bitmap=CreateDIBSection(dc,&bi,DIB_RGB_COLORS,&mut pixels,null_mut(),0);
                assert!(!dc.is_null()&&!bitmap.is_null()&&!pixels.is_null());
                let old=SelectObject(dc,bitmap);
                let mut a=App{page:Page::Home,history:History::default(),file:PathBuf::new(),writable:false,status:String::new(),start:0,visible:1,hits:vec![],focus:None,hover:None,dark,grid:true,query:String::new(),searching:false,edit:null_mut(),edit_font:null_mut(),thumbnails:HashMap::new(),maximized:false,open:vec![],shelf:0};
                if !dark {
                    a.history.record("C:\\Example\\Budget.xlsx".into());
                    a.history.record("C:\\Example\\Strategy.pptx".into());
                    a.history.record("C:\\Example\\Project plan.docx".into());
                }
                draw(&Canvas{dc,dpi:96},&mut a,w,h);
                if !dark {a.query="project".into();assert!(matches!(search_results(&a).first().unwrap().0,Action::Recent(_)));a.query="open file".into();assert_eq!(search_results(&a).first().unwrap().1,"Open file");a.query.clear();}
                GdiFlush();
                assert!(a.hits.iter().any(|(_,act)|*act==Action::Open));
                assert!(a.hits.iter().any(|(_,act)|*act==Action::Theme));
                if !dark {assert_eq!(a.hits.iter().filter(|(_,act)|matches!(act,Action::Recent(_))).count(),3);}
                if let Some(path)=std::env::var_os("OFFICE_RENDER_PREVIEW") {
                    let raw=std::slice::from_raw_parts(pixels as *const u8,(w*h*4) as usize);
                    let mut bmp=Vec::new();
                    bmp.extend_from_slice(b"BM");
                    bmp.extend_from_slice(&(54u32+raw.len() as u32).to_le_bytes());bmp.extend_from_slice(&0u32.to_le_bytes());bmp.extend_from_slice(&54u32.to_le_bytes());
                    bmp.extend_from_slice(&40u32.to_le_bytes());bmp.extend_from_slice(&w.to_le_bytes());bmp.extend_from_slice(&(-h).to_le_bytes());
                    bmp.extend_from_slice(&1u16.to_le_bytes());bmp.extend_from_slice(&32u16.to_le_bytes());
                    bmp.extend_from_slice(&[0;24]);bmp.extend_from_slice(raw);
                    std::fs::write(PathBuf::from(path).join(if dark{"dark.bmp"}else{"light.bmp"}),bmp).unwrap();
                }
                SelectObject(dc,old);DeleteObject(bitmap);DeleteDC(dc);
            }
        }
    }
}


















